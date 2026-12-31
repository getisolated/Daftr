//! Application des objets reçus du serveur. Une erreur de contenu ne touche que son objet ;
//! une note n'est retirée que sur une sortie du cloud authentifiée et plus récente que ce que
//! l'on connaît.

use app::AppResult;
use app::ports::cloud::{CloudApplied, CloudContent, CloudDoc, CloudIncoming};
use app::sync::{NoteDoc, SpaceDoc, SyncDoc, Update};
use domain::sync::DeviceKey;
use domain::uuid::Uuid;
use rusqlite::{Connection, params};

use super::objects::{self, Known, signed};
use super::tree::{self, Side};
use crate::sync::rows::{self, NoteRow};
use crate::sync::{LocalWrites, blobs, remote};
use crate::{random_uuid, storage};

/// Réception d'une page, dans une transaction.
pub(super) struct Reception<'a> {
    pub(super) connection: &'a Connection,
    pub(super) device: &'a DeviceKey,
    pub(super) client: DeviceKey,
    pub(super) applied: CloudApplied,
}

impl Reception<'_> {
    pub(super) fn receive(&mut self, incoming: &CloudIncoming) -> AppResult<()> {
        let known = objects::get(self.connection, &incoming.object)
            .map_err(storage)?
            .unwrap_or_default();
        let rev = signed(incoming.rev);
        // Notre propre envoi, ou une page déjà reçue
        if known.rev == rev && !known.unreadable {
            return Ok(());
        }
        let counter = signed(incoming.counter);
        let seen = Known {
            rev,
            counter: counter.max(known.counter),
            unreadable: false,
            ..known.clone()
        };
        let next = match &incoming.content {
            CloudContent::Unreadable => self.unreadable(seen),
            // Version d'avant la sortie du cloud, resservie par le serveur : la sortie sera
            // renvoyée, sinon un nouvel appareil recevrait cette note
            CloudContent::Present(..) if counter < known.counter && !known.present => Known {
                present: true,
                ..seen
            },
            CloudContent::Present(doc, update) => self.present(seen, *doc, update)?,
            CloudContent::Left if !known.present => seen,
            // Une vraie sortie du cloud a toujours un compteur plus grand
            CloudContent::Left if counter <= known.counter => Known {
                sent_seq: 0,
                ..seen
            },
            CloudContent::Left => self.left(seen)?,
        };
        objects::put(self.connection, &incoming.object, &next).map_err(storage)
    }

    fn unreadable(&mut self, seen: Known) -> Known {
        self.applied.unreadable += 1;
        Known {
            unreadable: true,
            ..seen
        }
    }

    fn present(&mut self, seen: Known, doc: CloudDoc, update: &Update) -> AppResult<Known> {
        let sent_seq = match doc {
            CloudDoc::Tree => self.tree(update)?,
            CloudDoc::Note(uuid) => self.note(uuid, update)?,
        };
        Ok(match sent_seq {
            Some(sent_seq) => Known {
                doc: Some(doc),
                sent_seq,
                present: true,
                ..seen
            },
            None => self.unreadable(seen),
        })
    }

    /// Fusionne l'arborescence. Rend le `seq` que le serveur a désormais (`0` : il lui manque
    /// quelque chose), `None` pour un document refusé.
    fn tree(&mut self, update: &Update) -> AppResult<Option<i64>> {
        let Ok(received) = SpaceDoc::load(&self.client, update) else {
            return Ok(None);
        };
        let stored = blobs::cloud(self.connection).map_err(storage)?;
        let blob = stored.as_ref().map(|(blob, _)| blob);
        let doc = SpaceDoc::empty(&self.client);
        if self.merge(&doc, blob, update)?.is_none() {
            return Ok(None);
        }
        let merged = doc.encode();
        let seq = match &stored {
            Some((blob, seq)) if *blob == merged => *seq,
            _ => {
                let seq = blobs::write_cloud(self.connection, &merged).map_err(storage)?;
                tree::project(self.connection, &doc)?;
                self.applied.folders = true;
                seq
            }
        };
        Ok(Some(if doc.same_state(&received) { seq } else { 0 }))
    }

    /// Comme [`Self::tree`], pour une note.
    fn note(&mut self, uuid: Uuid, update: &Update) -> AppResult<Option<i64>> {
        let Ok(received) = NoteDoc::load(&self.client, update) else {
            return Ok(None);
        };
        let stored = blobs::note(self.connection, uuid)
            .map_err(storage)?
            .and_then(|note| note.blob);
        let doc = NoteDoc::empty(&self.client);
        if self.merge(&doc, stored.as_ref(), update)?.is_none() {
            return Ok(None);
        }
        let merged = doc.encode();
        if stored.as_ref() != Some(&merged) {
            remote::project_note(self.connection, &self.client, uuid, &merged)?;
            self.applied.notes.push(uuid);
        }
        let seq = note_seq(self.connection, uuid).map_err(storage)?;
        Ok(Some(if doc.same_state(&received) { seq } else { 0 }))
    }

    /// Applique le blob stocké puis la version reçue ; `None` si elle est refusée.
    fn merge(
        &mut self,
        doc: &dyn SyncDoc,
        stored: Option<&Update>,
        update: &Update,
    ) -> AppResult<Option<()>> {
        if let Some(blob) = stored {
            doc.apply_update(blob)?;
        }
        let clock = doc.own_clock();
        if doc.apply_update(update).is_err() || doc.has_missing_updates() {
            return Ok(None);
        }
        if doc.own_clock() > clock {
            self.client = remote::rebase(self.connection, self.device)?;
        }
        Ok(Some(()))
    }

    /// La note est sortie du cloud sur un autre appareil.
    fn left(&mut self, seen: Known) -> AppResult<Known> {
        let gone = Known {
            present: false,
            ..seen
        };
        let Some(CloudDoc::Note(uuid)) = gone.doc else {
            return Ok(gone);
        };
        let Some(note) = self.stored_note(uuid)? else {
            return Ok(gone);
        };
        // Déjà locale, ou rangée dans un dossier pas encore reçu : le réseau local l'a dit
        let cloud = tree::side(self.connection, note.fields.folder).map_err(storage)?;
        if cloud != Side::Cloud {
            return Ok(gone);
        }
        let seq = note_seq(self.connection, uuid).map_err(storage)?;
        if note.deleted_at.is_none() && seq > gone.sent_seq {
            self.keep_copy(&note)?;
        }
        self.connection
            .execute("DELETE FROM notes WHERE id = ?", [note.id])
            .map_err(storage)?;
        self.applied.removed.push(uuid);
        Ok(Known {
            sent_seq: 0,
            ..gone
        })
    }

    fn stored_note(&self, uuid: Uuid) -> AppResult<Option<NoteRow>> {
        let Some(stored) = blobs::note(self.connection, uuid).map_err(storage)? else {
            return Ok(None);
        };
        rows::note(self.connection, stored.id).map_err(storage)
    }

    /// Copie locale d'une note dont des modifications n'étaient pas envoyées. C'est une
    /// nouvelle note : remise dans le cloud ailleurs, l'originale reviendra à côté.
    fn keep_copy(&mut self, note: &NoteRow) -> AppResult<()> {
        let uuid = random_uuid()?;
        self.connection
            .execute(
                "INSERT INTO notes (uuid, title, content, tags, folder_id, folder_uuid, color, \
                 created_at, updated_at) \
                 SELECT ?1, n.title, n.content, n.tags, f.id, f.uuid, n.color, n.created_at, \
                 n.updated_at FROM notes n \
                 LEFT JOIN folders f ON f.is_default = 1 AND f.deleted_at IS NULL \
                 WHERE n.id = ?2 LIMIT 1",
                params![uuid.to_string(), note.id],
            )
            .map_err(storage)?;
        let id = self.connection.last_insert_rowid();
        LocalWrites::open(self.connection, Some(self.device), false)?
            .notes_written(self.connection, &[id])?;
        self.applied.notes.push(uuid);
        Ok(())
    }
}

pub(super) fn note_seq(connection: &Connection, uuid: Uuid) -> rusqlite::Result<i64> {
    connection
        .prepare_cached("SELECT seq FROM notes WHERE uuid = ?")?
        .query_row([uuid.to_string()], |row| row.get(0))
}
