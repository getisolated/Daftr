//! Notes cloud d'un profil (port [`CloudStore`]). Un profil cloud n'a pas besoin d'un espace :
//! seules ses notes cloud ont alors un document.

mod objects;
mod receive;
pub(crate) mod tree;

pub(crate) use objects::CLOUD_TABLES;

use app::AppResult;
use app::ports::cloud::{
    CloudApplied, CloudDoc, CloudIncoming, CloudObjectId, CloudOutgoing, CloudSent, CloudStore,
    CloudVault,
};
use domain::sync::DeviceKey;
use domain::uuid::Uuid;
use rusqlite::Connection;

use self::objects::{Known, signed, unsigned};
use self::receive::{Reception, note_seq};
use self::tree::Side;
use super::{blobs, remote};
use crate::{SqliteStore, storage};

impl CloudStore for SqliteStore {
    fn cloud_vault(&self) -> AppResult<Option<CloudVault>> {
        objects::vault(&self.connection()).map_err(storage)
    }

    fn join_cloud(&self, vault: &[u8; 16], server: &str, epoch: &str) -> AppResult<()> {
        let device = self.device()?;
        self.transaction(|transaction| {
            objects::join(transaction, vault, server, epoch).map_err(storage)?;
            tree::ensure(transaction, &remote::client(transaction, device)?)
        })
    }

    fn leave_cloud(&self) -> AppResult<()> {
        self.transaction(|transaction| objects::forget(transaction).map_err(storage))
    }

    fn restart_cloud(&self, epoch: &str) -> AppResult<()> {
        self.transaction(|transaction| objects::restart(transaction, epoch).map_err(storage))
    }

    fn has_unreadable(&self) -> AppResult<bool> {
        objects::has_unreadable(&self.connection()).map_err(storage)
    }

    fn cloud_pending(&self) -> AppResult<Vec<CloudDoc>> {
        objects::pending(&self.connection()).map_err(storage)
    }

    fn cloud_outgoing(
        &self,
        doc: CloudDoc,
        object: &CloudObjectId,
    ) -> AppResult<Option<CloudOutgoing>> {
        let connection = self.connection();
        let known = objects::get(&connection, object)
            .map_err(storage)?
            .unwrap_or_default();
        if known.unreadable {
            return Ok(None);
        }
        let outgoing = match doc {
            CloudDoc::Tree => blobs::cloud(&connection)
                .map_err(storage)?
                .map(|(blob, seq)| (Some(blob), seq)),
            CloudDoc::Note(uuid) => note_version(&connection, uuid, &known).map_err(storage)?,
        };
        Ok(outgoing.map(|(update, seq)| CloudOutgoing {
            base: unsigned(known.rev),
            counter: unsigned(known.counter) + 1,
            seq: unsigned(seq),
            update,
        }))
    }

    fn mark_cloud_sent(&self, sent: &[CloudSent]) -> AppResult<()> {
        self.transaction(|transaction| {
            for version in sent {
                let known = Known {
                    doc: Some(version.doc),
                    rev: signed(version.rev),
                    counter: signed(version.counter),
                    // Remise dans le cloud, une note sortie doit repartir en entier
                    sent_seq: if version.present {
                        signed(version.seq)
                    } else {
                        0
                    },
                    present: version.present,
                    unreadable: false,
                };
                objects::put(transaction, &version.object, &known).map_err(storage)?;
            }
            Ok(())
        })
    }

    fn apply_cloud(&self, objects: &[CloudIncoming], cursor: u64) -> AppResult<CloudApplied> {
        let device = self.device()?;
        self.transaction(|transaction| {
            let mut reception = Reception {
                connection: transaction,
                device,
                client: remote::client(transaction, device)?,
                applied: CloudApplied::default(),
            };
            for incoming in objects {
                reception.receive(incoming)?;
            }
            objects::set_cursor(transaction, cursor).map_err(storage)?;
            Ok(reception.applied)
        })
    }

    fn cloud_peer_answered(&self, device: &DeviceKey) -> AppResult<bool> {
        objects::has_peer(&self.connection(), device.as_bytes()).map_err(storage)
    }

    fn remember_cloud_peer(&self, device: &DeviceKey) -> AppResult<()> {
        objects::put_peer(&self.connection(), device.as_bytes()).map_err(storage)
    }
}

/// Le document de la note si elle est cloud, `None` dedans si elle vient d'en sortir ; rien
/// s'il n'y a rien à envoyer.
fn note_version(
    connection: &Connection,
    uuid: Uuid,
    known: &Known,
) -> rusqlite::Result<Option<(Option<app::sync::Update>, i64)>> {
    let Some(stored) = blobs::note(connection, uuid)? else {
        return Ok(known.present.then_some((None, 0)));
    };
    let folder = crate::sync::rows::note(connection, stored.id)?.and_then(|row| row.fields.folder);
    let seq = note_seq(connection, uuid)?;
    Ok(match tree::side(connection, folder)? {
        Side::Cloud => stored.blob.map(|blob| (Some(blob), seq)),
        Side::Local if known.present => Some((None, seq)),
        Side::Local | Side::Unknown => None,
    })
}
