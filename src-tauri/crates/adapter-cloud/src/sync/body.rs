//! Octets chiffrés d'un document. Une note porte son uuid : l'identifiant de son objet ne
//! permet pas de le retrouver.

use app::ports::cloud::{CloudContent, CloudDoc};
use app::sync::Update;
use cloud_protocol::ObjectId;
use domain::uuid::Uuid;

use crate::crypto::{Content, ObjectName, VaultKeys};
use crate::error::CryptoError;

/// L'objet d'un document.
pub(super) fn object_id(keys: &VaultKeys, doc: CloudDoc) -> Result<ObjectId, CryptoError> {
    match doc {
        CloudDoc::Tree => keys.object_id(ObjectName::Cloud),
        CloudDoc::Note(uuid) => keys.object_id(ObjectName::Note(&uuid)),
    }
}

/// Le contenu à chiffrer, `None` pour une note sortie du cloud.
pub(super) fn encode(doc: CloudDoc, update: Option<&Update>) -> Content {
    let Some(update) = update else {
        return Content::Deleted;
    };
    Content::Present(match doc {
        CloudDoc::Tree => update.as_bytes().to_vec(),
        CloudDoc::Note(uuid) => [uuid.as_bytes(), update.as_bytes()].concat(),
    })
}

/// Lit le contenu de l'objet `id` ; un contenu qui n'est pas celui de cet objet est illisible.
pub(super) fn decode(
    keys: &VaultKeys,
    id: ObjectId,
    content: Content,
) -> Result<CloudContent, CryptoError> {
    let Content::Present(bytes) = content else {
        return Ok(CloudContent::Left);
    };
    if id == object_id(keys, CloudDoc::Tree)? {
        let update = Update::from_bytes(bytes);
        return Ok(CloudContent::Present(CloudDoc::Tree, update));
    }
    let Some((uuid, update)) = bytes.split_first_chunk::<16>() else {
        return Ok(CloudContent::Unreadable);
    };
    let doc = CloudDoc::Note(Uuid::from_bytes(*uuid));
    if id != object_id(keys, doc)? {
        return Ok(CloudContent::Unreadable);
    }
    Ok(CloudContent::Present(
        doc,
        Update::from_bytes(update.to_vec()),
    ))
}
