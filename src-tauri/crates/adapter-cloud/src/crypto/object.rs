//! Objets d'un coffre : `version ‖ génération ‖ compteur ‖ nonce ‖ chiffré`.
//!
//! Le compteur d'écritures est authentifié : un serveur qui ressert une ancienne version sous
//! un nouveau `rev` est démasqué. Une suppression est un contenu chiffré comme un autre : le
//! serveur ne peut pas en inventer une.

use app::collection_sync::SyncPath;
use cloud_protocol::{ObjectId, VaultId};
use domain::uuid::Uuid;
use zeroize::Zeroizing;

use super::seal::{NONCE_BYTES, decrypt, encrypt};
use super::{Key, random};
use crate::error::CryptoError;

const VERSION: u8 = 1;
const HEADER_BYTES: usize = 1 + 4 + 8;
const LABEL: &[u8] = b"daftr-cloud/v1/object";

const DELETED: u8 = 0;
const PRESENT: u8 = 1;

/// Ce que désigne un objet. Le serveur n'en voit qu'un HMAC.
#[derive(Debug, Clone, Copy)]
pub enum ObjectName<'a> {
    /// Document d'une note.
    Note(&'a Uuid),
    /// Fichier d'une collection.
    File(&'a SyncPath),
    /// Arborescence du dossier Cloud.
    Cloud,
    /// Liste des coffres et des liens du profil.
    Index,
}

impl ObjectName<'_> {
    pub(super) fn to_text(self) -> String {
        match self {
            Self::Note(uuid) => format!("note:{uuid}"),
            Self::File(path) => format!("file:{}", path.as_str()),
            Self::Cloud => "cloud".to_owned(),
            Self::Index => "index".to_owned(),
        }
    }
}

/// Contenu d'un objet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Supprimé, ou sorti du cloud.
    Deleted,
    /// Ses octets.
    Present(Vec<u8>),
}

/// Objet déchiffré.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    /// Nombre d'écritures de l'objet, celle-ci comprise. Inférieur au dernier connu : le
    /// serveur a resservi une ancienne version.
    pub counter: u64,
    /// Son contenu.
    pub content: Content,
}

/// Place d'un objet : ce à quoi son chiffrement est lié.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) vault: VaultId,
    pub(super) object: ObjectId,
}

impl Place {
    fn associated(&self, header: &[u8]) -> Vec<u8> {
        [
            LABEL,
            self.vault.as_bytes(),
            self.object.as_bytes().as_slice(),
            header,
        ]
        .concat()
    }
}

pub(super) fn seal(
    key: &Key,
    generation: u32,
    place: Place,
    counter: u64,
    content: &Content,
) -> Result<Vec<u8>, CryptoError> {
    seal_with(&random()?, key, generation, place, counter, content)
}

pub(super) fn seal_with(
    nonce: &[u8; NONCE_BYTES],
    key: &Key,
    generation: u32,
    place: Place,
    counter: u64,
    content: &Content,
) -> Result<Vec<u8>, CryptoError> {
    let plain = Zeroizing::new(match content {
        Content::Deleted => vec![DELETED],
        Content::Present(bytes) => [&[PRESENT], bytes.as_slice()].concat(),
    });
    let header = [
        [VERSION].as_slice(),
        &generation.to_be_bytes(),
        &counter.to_be_bytes(),
    ]
    .concat();
    let sealed = encrypt(key, nonce, &place.associated(&header), &plain)?;
    Ok([header.as_slice(), nonce, &sealed].concat())
}

/// Génération de la clé qui a chiffré `bytes`, lue avant de choisir la clé.
pub(super) fn generation(bytes: &[u8]) -> Result<u32, CryptoError> {
    let (&version, rest) = bytes.split_first().ok_or(CryptoError::Malformed)?;
    if version != VERSION {
        return Err(CryptoError::Version(version));
    }
    let (generation, _) = rest
        .split_first_chunk::<4>()
        .ok_or(CryptoError::Malformed)?;
    Ok(u32::from_be_bytes(*generation))
}

pub(super) fn open(key: &Key, place: Place, bytes: &[u8]) -> Result<Opened, CryptoError> {
    let (header, rest) = bytes
        .split_first_chunk::<HEADER_BYTES>()
        .ok_or(CryptoError::Malformed)?;
    let (nonce, sealed) = rest
        .split_first_chunk::<NONCE_BYTES>()
        .ok_or(CryptoError::Malformed)?;
    let plain = decrypt(key, nonce, &place.associated(header), sealed)?;

    let counter = header.last_chunk::<8>().ok_or(CryptoError::Malformed)?;
    let content = match plain.split_first() {
        Some((&DELETED, [])) => Content::Deleted,
        Some((&PRESENT, bytes)) => Content::Present(bytes.to_vec()),
        _ => return Err(CryptoError::Malformed),
    };
    Ok(Opened {
        counter: u64::from_be_bytes(*counter),
        content,
    })
}
