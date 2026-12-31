//! Ce que l'on sait de chaque objet du serveur (`cloud_objects`) et du coffre
//! (`cloud_vaults`).

use app::ports::cloud::{CloudDoc, CloudObjectId, CloudVault};
use domain::uuid::Uuid;
use rusqlite::{Connection, OptionalExtension, params};

pub(crate) const CLOUD_TABLES: &str = "
    CREATE TABLE IF NOT EXISTS cloud_vaults (
      id BLOB PRIMARY KEY,
      server TEXT NOT NULL,
      epoch TEXT NOT NULL,
      cursor INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE IF NOT EXISTS cloud_objects (
      object BLOB PRIMARY KEY,
      doc TEXT UNIQUE,
      rev INTEGER NOT NULL,
      counter INTEGER NOT NULL,
      sent_seq INTEGER NOT NULL DEFAULT 0,
      present INTEGER NOT NULL,
      unreadable INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE IF NOT EXISTS cloud_peers (
      device BLOB PRIMARY KEY
    );
";

const TREE: &str = "cloud";

/// Un objet connu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Known {
    /// Le document, `None` si l'objet n'a jamais été lu ici.
    pub(super) doc: Option<CloudDoc>,
    /// Dernière version vue, `0` après un retour en arrière du serveur.
    pub(super) rev: i64,
    /// Dernier compteur d'écritures vu.
    pub(super) counter: i64,
    /// `seq` local de la version que le serveur a.
    pub(super) sent_seq: i64,
    /// Le serveur a un document, et non une note sortie du cloud.
    pub(super) present: bool,
    /// La dernière version reçue n'a pas pu être lue.
    pub(super) unreadable: bool,
}

pub(super) fn vault(connection: &Connection) -> rusqlite::Result<Option<CloudVault>> {
    connection
        .prepare_cached("SELECT id, server, epoch, cursor FROM cloud_vaults LIMIT 1")?
        .query_row([], |row| {
            Ok(CloudVault {
                id: row.get(0)?,
                server: row.get(1)?,
                epoch: row.get(2)?,
                cursor: unsigned(row.get(3)?),
            })
        })
        .optional()
}

/// Remplace le coffre du profil ; les objets d'un autre coffre sont oubliés.
pub(super) fn join(
    connection: &Connection,
    id: &[u8; 16],
    server: &str,
    epoch: &str,
) -> rusqlite::Result<()> {
    match vault(connection)? {
        Some(known) if known.id == *id => {
            connection.execute("UPDATE cloud_vaults SET server = ?", [server])?;
            if known.epoch != epoch {
                restart(connection, epoch)?;
            }
        }
        _ => {
            forget(connection)?;
            connection.execute(
                "INSERT INTO cloud_vaults (id, server, epoch) VALUES (?, ?, ?)",
                params![id, server, epoch],
            )?;
        }
    }
    Ok(())
}

pub(super) fn forget(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(
        "DELETE FROM cloud_vaults; DELETE FROM cloud_objects; DELETE FROM cloud_peers;",
    )
}

pub(super) fn has_peer(connection: &Connection, device: &[u8; 32]) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM cloud_peers WHERE device = ?)",
        [device],
        |row| row.get(0),
    )
}

pub(super) fn put_peer(connection: &Connection, device: &[u8; 32]) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT OR IGNORE INTO cloud_peers (device) VALUES (?)",
        [device],
    )?;
    Ok(())
}

pub(super) fn restart(connection: &Connection, epoch: &str) -> rusqlite::Result<()> {
    connection.execute("UPDATE cloud_vaults SET epoch = ?, cursor = 0", [epoch])?;
    connection.execute("UPDATE cloud_objects SET rev = 0, sent_seq = 0", [])?;
    Ok(())
}

pub(super) fn set_cursor(connection: &Connection, cursor: u64) -> rusqlite::Result<()> {
    connection.execute("UPDATE cloud_vaults SET cursor = ?", [signed(cursor)])?;
    Ok(())
}

pub(super) fn has_unreadable(connection: &Connection) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM cloud_objects WHERE unreadable = 1)",
        [],
        |row| row.get(0),
    )
}

/// L'objet, `None` s'il n'a jamais été vu.
pub(super) fn get(
    connection: &Connection,
    object: &CloudObjectId,
) -> rusqlite::Result<Option<Known>> {
    connection
        .prepare_cached(
            "SELECT doc, rev, counter, sent_seq, present, unreadable FROM cloud_objects \
             WHERE object = ?",
        )?
        .query_row([object], |row| {
            let doc: Option<String> = row.get(0)?;
            Ok(Known {
                doc: doc.as_deref().and_then(parse),
                rev: row.get(1)?,
                counter: row.get(2)?,
                sent_seq: row.get(3)?,
                present: row.get(4)?,
                unreadable: row.get(5)?,
            })
        })
        .optional()
}

pub(super) fn put(
    connection: &Connection,
    object: &CloudObjectId,
    known: &Known,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO cloud_objects \
             (object, doc, rev, counter, sent_seq, present, unreadable) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )?
        .execute(params![
            object,
            known.doc.map(text),
            known.rev,
            known.counter,
            known.sent_seq,
            known.present,
            known.unreadable
        ])?;
    Ok(())
}

/// Documents à envoyer : l'arborescence, les notes cloud modifiées depuis leur dernier envoi,
/// puis les notes que le serveur a encore et qui sont devenues locales ou ont disparu d'ici.
/// Une note dont le dossier est inconnu n'est dans aucun des deux cas.
pub(super) fn pending(connection: &Connection) -> rusqlite::Result<Vec<CloudDoc>> {
    let mut statement = connection.prepare_cached(
        "SELECT doc FROM ( \
           SELECT 0 AS rank, d.seq AS seq, 'cloud' AS doc FROM sync_docs d \
             LEFT JOIN cloud_objects o ON o.doc = 'cloud' \
             WHERE d.doc_id = 'cloud' AND COALESCE(o.unreadable, 0) = 0 \
             AND d.seq > COALESCE(o.sent_seq, 0) \
           UNION ALL \
           SELECT 1, n.seq, n.uuid FROM notes n \
             JOIN folders f ON f.uuid = n.folder_uuid AND f.cloud = 1 \
             LEFT JOIN cloud_objects o ON o.doc = n.uuid \
             WHERE n.crdt IS NOT NULL AND COALESCE(o.unreadable, 0) = 0 \
             AND n.seq > COALESCE(o.sent_seq, 0) \
           UNION ALL \
           SELECT 2, n.seq, n.uuid FROM cloud_objects o \
             LEFT JOIN notes n ON n.uuid = o.doc \
             LEFT JOIN folders f ON f.uuid = n.folder_uuid \
             WHERE o.present = 1 AND o.unreadable = 0 AND o.doc <> 'cloud' \
             AND (n.folder_uuid IS NULL OR f.cloud = 0) \
         ) ORDER BY rank, seq",
    )?;
    let docs = statement.query_map([], |row| row.get::<_, String>(0))?;
    docs.filter_map(|doc| doc.map(|doc| parse(&doc)).transpose())
        .collect()
}

fn text(doc: CloudDoc) -> String {
    match doc {
        CloudDoc::Tree => TREE.to_owned(),
        CloudDoc::Note(uuid) => uuid.to_string(),
    }
}

fn parse(text: &str) -> Option<CloudDoc> {
    match text {
        TREE => Some(CloudDoc::Tree),
        _ => Uuid::parse(text).map(CloudDoc::Note),
    }
}

/// Un nombre du serveur à stocker (borné à l'entier SQLite maximal).
pub(super) fn signed(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// Un nombre stocké (jamais négatif).
pub(super) fn unsigned(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}
