//! Dossier Cloud : tout ce qu'il contient est synchronisé avec le serveur du profil.

use crate::sync::{SpaceId, default_folder_uuid};
use crate::uuid::Uuid;

/// Nom du dossier Cloud, le même dans toutes les langues.
pub const CLOUD_FOLDER_NAME: &str = "Cloud";

/// Espace fictif de l'arborescence Cloud : son document a le format d'un espace, et son
/// dossier par défaut est le dossier Cloud.
pub fn cloud_space() -> SpaceId {
    SpaceId::from_bytes(*b"daftr-cloud/v1/cloud-folder-tree")
}

/// Uuid du dossier Cloud, le même pour tous les profils.
///
/// ```
/// assert_eq!(domain::cloud::cloud_folder_uuid(), domain::cloud::cloud_folder_uuid());
/// ```
pub fn cloud_folder_uuid() -> Uuid {
    default_folder_uuid(&cloud_space())
}
