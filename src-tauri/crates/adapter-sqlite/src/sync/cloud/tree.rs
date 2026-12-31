//! Arborescence du dossier Cloud : un document au format de l'espace, projeté dans les mêmes
//! lignes `folders` que les dossiers locaux (`cloud = 1`). Le dossier d'une note dit si elle
//! est cloud.

use app::AppResult;
use app::sync::{SpaceDoc, SyncDoc, space_doc};
use domain::cloud::{CLOUD_FOLDER_NAME, cloud_folder_uuid, cloud_space};
use domain::sync::DeviceKey;
use domain::uuid::Uuid;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::sync::{FolderRemovalRequest, LocalWrites, blobs, projection};
use crate::{folders, random_uuid, storage};

/// De quel côté est rangée une note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    /// Dans l'arborescence Cloud, dossier supprimé compris.
    Cloud,
    /// À la racine ou dans un dossier local.
    Local,
    /// Dossier pas encore reçu : on ne sait pas.
    Unknown,
}

/// Le profil a (ou a eu) un dossier Cloud : ses notes cloud ont un document à tenir à jour.
pub(crate) fn exists(connection: &Connection) -> rusqlite::Result<bool> {
    Ok(blobs::cloud(connection)?.is_some())
}

/// Le document de l'arborescence, ouvert pour `client`.
pub(crate) fn load(connection: &Connection, client: &DeviceKey) -> AppResult<Option<SpaceDoc>> {
    blobs::cloud(connection)
        .map_err(storage)?
        .map(|(blob, _)| SpaceDoc::load(client, &blob).map_err(Into::into))
        .transpose()
}

/// Crée l'arborescence si le profil n'en a pas. Le document reste vide : le dossier Cloud est
/// implicite, deux appareils peuvent l'activer en même temps.
pub(crate) fn ensure(connection: &Connection, client: &DeviceKey) -> AppResult<()> {
    if exists(connection).map_err(storage)? {
        return Ok(());
    }
    let doc = SpaceDoc::empty(client);
    blobs::write_cloud(connection, &doc.encode()).map_err(storage)?;
    project(connection, &doc)
}

/// Écrit les lignes des dossiers, puis range les notes.
pub(crate) fn project(connection: &Connection, doc: &SpaceDoc) -> AppResult<()> {
    let mut tree = space_doc::project(doc, &cloud_space()).folders;
    for folder in tree.iter_mut().filter(|folder| folder.is_default) {
        // Le dossier Cloud n'est pas celui où arrivent les nouvelles notes
        folder.is_default = false;
        folder.name = CLOUD_FOLDER_NAME.to_owned();
    }
    projection::folders(connection, &tree, true).map_err(storage)
}

/// De quel côté est le dossier `folder` (`None` : la racine).
pub(crate) fn side(connection: &Connection, folder: Option<Uuid>) -> rusqlite::Result<Side> {
    let Some(folder) = folder else {
        return Ok(Side::Local);
    };
    let cloud: Option<bool> = connection
        .prepare_cached("SELECT cloud FROM folders WHERE uuid = ?")?
        .query_row([folder.to_string()], |row| row.get(0))
        .optional()?;
    Ok(match cloud {
        Some(true) => Side::Cloud,
        Some(false) => Side::Local,
        None => Side::Unknown,
    })
}

/// La racine où remontent les notes du dossier `id` : le dossier Cloud pour un dossier cloud,
/// `None` (la racine) sinon.
pub(crate) fn root_of(connection: &Connection, id: i64) -> rusqlite::Result<Option<i64>> {
    connection
        .prepare_cached(
            "SELECT r.id FROM folders r WHERE r.uuid = ?1 \
             AND EXISTS (SELECT 1 FROM folders WHERE id = ?2 AND cloud = 1)",
        )?
        .query_row(params![cloud_folder_uuid().to_string(), id], |row| {
            row.get(0)
        })
        .optional()
}

/// Le dossier, qui vient de changer de parent, change d'arborescence : rend la nouvelle.
pub(crate) fn crossing(connection: &Connection, id: i64) -> rusqlite::Result<Option<bool>> {
    let (current, target): (bool, bool) = connection.query_row(
        "SELECT f.cloud, COALESCE(p.cloud, 0) FROM folders f \
         LEFT JOIN folders p ON p.id = f.parent_id WHERE f.id = ?",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok((current != target).then_some(target))
}

/// Passe le dossier et son contenu dans l'arborescence `cloud`. Ils changent d'uuid : supprimés
/// d'un document et créés dans l'autre, les deux projections ne se disputent aucune ligne.
pub(crate) fn rehome(
    transaction: &Transaction<'_>,
    local: &LocalWrites,
    id: i64,
    cloud: bool,
) -> AppResult<()> {
    let moved = folders::subtree(transaction, id).map_err(storage)?;
    remove_from_former(transaction, local, id)?;
    for &folder in &moved {
        let uuid = random_uuid()?.to_string();
        transaction
            .execute(
                "UPDATE folders SET uuid = ?, cloud = ? WHERE id = ?",
                params![uuid, cloud, folder],
            )
            .map_err(storage)?;
        transaction
            .execute(
                "UPDATE notes SET folder_uuid = ? WHERE folder_id = ?",
                params![uuid, folder],
            )
            .map_err(storage)?;
    }
    local.folders_written(transaction, &moved)?;
    for folder in moved {
        local.notes_written(
            transaction,
            &notes_in(transaction, folder).map_err(storage)?,
        )?;
    }
    Ok(())
}

fn remove_from_former(
    transaction: &Transaction<'_>,
    local: &LocalWrites,
    id: i64,
) -> AppResult<()> {
    let (uuid, now): (crate::rows::StoredUuid, String) = transaction
        .query_row(
            "SELECT uuid, datetime('now') FROM folders WHERE id = ?",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(storage)?;
    let removal = FolderRemovalRequest {
        uuid: uuid.0,
        emptied: false,
        now: &now,
    };
    local.folder_removed(transaction, &removal)
}

fn notes_in(connection: &Connection, folder: i64) -> rusqlite::Result<Vec<i64>> {
    connection
        .prepare_cached("SELECT id FROM notes WHERE folder_id = ?")?
        .query_map([folder], |row| row.get(0))?
        .collect()
}
