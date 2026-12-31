//! Projection des documents vers les lignes SQLite : même état CRDT, mêmes lignes sur tous
//! les appareils (hors identifiants locaux). Toujours appelée dans une transaction.

use app::notes::tags;
use app::sync::{ProjectedFolder, ProjectedNote, ProjectedSpace, Update};
use domain::cloud::cloud_folder_uuid;
use domain::uuid::Uuid;
use rusqlite::{Connection, OptionalExtension, params};

use super::blobs;

/// Dossier où ranger une note d'après l'uuid `$uuid` : le dossier s'il est vivant ; le dossier
/// Cloud s'il a été supprimé dans l'arborescence Cloud (la note reste cloud) ; sinon la racine.
macro_rules! home {
    ($uuid:literal, $root:literal) => {
        concat!(
            "(SELECT h.id FROM folders h WHERE h.deleted_at IS NULL AND h.uuid = ",
            "(SELECT CASE WHEN f.deleted_at IS NOT NULL AND f.cloud = 1 THEN ",
            $root,
            " ELSE f.uuid END FROM folders f WHERE f.uuid = ",
            $uuid,
            "))"
        )
    };
}

/// Écrit la ligne de la note (créée si l'uuid est inconnu) et son blob, avec un nouveau
/// `seq`. Son dossier est résolu sur les dossiers vivants : inconnu ou supprimé, la note est
/// à la racine et garde son `folder_uuid`.
pub(crate) fn note(
    connection: &Connection,
    note: &ProjectedNote,
    blob: &Update,
) -> rusqlite::Result<()> {
    let id = match blobs::note(connection, note.uuid)? {
        Some(stored) => stored.id,
        None => insert_note(connection, note.uuid)?,
    };
    let folder = note.folder_uuid.map(|uuid| uuid.to_string());
    let sql = concat!(
        "UPDATE notes SET title = ?1, content = ?2, tags = ?3, folder_uuid = ?4, folder_id = ",
        home!("?4", "?5"),
        ", sort_order = ?6, color = ?7, created_at = ?8, updated_at = ?9, deleted_at = ?10 ",
        "WHERE id = ?11"
    );
    connection.prepare_cached(sql)?.execute(params![
        note.title,
        note.content,
        tags::encode(&note.tags),
        folder,
        cloud_folder_uuid().to_string(),
        note.sort_order,
        note.color,
        note.created_at,
        note.updated_at,
        note.deleted_at,
        id
    ])?;
    blobs::write_note(connection, id, blob)?;
    Ok(())
}

/// Ligne vide d'une note reçue (supprimée le temps de la remplir : invisible de la
/// recherche).
fn insert_note(connection: &Connection, uuid: Uuid) -> rusqlite::Result<i64> {
    connection
        .prepare_cached("INSERT INTO notes (uuid, deleted_at) VALUES (?, datetime('now'))")?
        .execute([uuid.to_string()])?;
    Ok(connection.last_insert_rowid())
}

/// Écrit les lignes des dossiers de l'espace (vivants et tombstones), parents compris, puis
/// range chaque note dans son dossier s'il est (devenu) vivant.
pub(crate) fn space(connection: &Connection, space: &ProjectedSpace) -> rusqlite::Result<()> {
    folders(connection, &space.folders, false)
}

/// Comme [`space`], pour l'arborescence Cloud (`cloud`). Un dossier ne change jamais
/// d'arborescence : celui de l'autre est laissé tel quel.
pub(crate) fn folders(
    connection: &Connection,
    folders: &[ProjectedFolder],
    cloud: bool,
) -> rusqlite::Result<()> {
    for folder in folders {
        write_folder(connection, folder, cloud)?;
    }
    for folder in folders {
        let parent = folder.parent.map(|uuid| uuid.to_string());
        connection
            .prepare_cached(
                "UPDATE folders SET parent_id = (SELECT id FROM folders WHERE uuid = ?) \
                 WHERE uuid = ? AND cloud = ?",
            )?
            .execute(params![parent, folder.uuid.to_string(), cloud])?;
    }
    refile_notes(connection)
}

fn write_folder(
    connection: &Connection,
    folder: &ProjectedFolder,
    cloud: bool,
) -> rusqlite::Result<()> {
    let uuid = folder.uuid.to_string();
    let exists: Option<i64> = connection
        .prepare_cached("SELECT id FROM folders WHERE uuid = ?")?
        .query_row([&uuid], |row| row.get(0))
        .optional()?;
    if exists.is_none() {
        connection
            .prepare_cached("INSERT INTO folders (uuid, name, cloud) VALUES (?, ?, ?)")?
            .execute(params![uuid, folder.name, cloud])?;
    }
    connection
        .prepare_cached(
            "UPDATE folders SET name = ?, sort_order = ?, color = ?, is_default = ?, \
             created_at = ?, deleted_at = ? WHERE uuid = ? AND cloud = ?",
        )?
        .execute(params![
            folder.name,
            folder.sort_order,
            folder.color,
            folder.is_default,
            folder.created_at,
            folder.deleted_at,
            uuid,
            cloud
        ])?;
    Ok(())
}

/// Range chaque note d'après son `folder_uuid` (notes dont le dossier vient d'arriver, d'être
/// supprimé ou est encore inconnu).
pub(crate) fn refile_notes(connection: &Connection) -> rusqlite::Result<()> {
    let sql = concat!(
        "UPDATE notes SET folder_id = ",
        home!("notes.folder_uuid", "?1"),
        " WHERE folder_id IS NOT ",
        home!("notes.folder_uuid", "?1")
    );
    connection.execute(sql, [cloud_folder_uuid().to_string()])?;
    Ok(())
}
