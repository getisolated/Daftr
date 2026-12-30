//! Clés d'un coffre, et leur dépôt chiffré sur le serveur pour chaque accès.
//!
//! Trousseau en clair : `clé des identifiants ‖ nombre ‖ (génération ‖ clé)…`. Il garde les
//! anciennes générations, car un objet n'est rechiffré qu'à sa prochaine modification.

use std::collections::BTreeMap;
use std::fmt;

use cloud_protocol::{LinkId, ObjectId, Opaque, VaultId};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use zeroize::Zeroizing;

use super::object::{self, Content, ObjectName, Opened, Place};
use super::{Key, WrappingKey, random_key};
use crate::error::CryptoError;

const LABEL: &[u8] = b"daftr-cloud/v1/keyring";
const FIRST_GENERATION: u32 = 1;
const COUNT_BYTES: usize = 4;
const ENTRY_BYTES: usize = 4 + 32;

/// Destinataire d'un trousseau : celui d'un lien ne s'ouvre pas à la place d'un autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    /// Le propriétaire, avec la clé de récupération.
    Owner,
    /// Les personnes entrées par un lien.
    Link(LinkId),
}

impl Holder {
    fn associated(self, vault: VaultId) -> Vec<u8> {
        let holder = match self {
            Self::Owner => b"owner".to_vec(),
            Self::Link(link) => [b"link:".as_slice(), link.as_bytes()].concat(),
        };
        [LABEL, vault.as_bytes().as_slice(), &holder].concat()
    }
}

/// Clés d'un coffre : une par génération, plus celle des identifiants, qui ne change jamais.
#[derive(Clone)]
pub struct VaultKeys {
    vault: VaultId,
    object_ids: Key,
    current: (u32, Key),
    older: BTreeMap<u32, Key>,
}

impl VaultKeys {
    /// Des clés neuves pour un nouveau coffre.
    pub fn generate(vault: VaultId) -> Result<Self, CryptoError> {
        Ok(Self {
            vault,
            object_ids: random_key()?,
            current: (FIRST_GENERATION, random_key()?),
            older: BTreeMap::new(),
        })
    }

    #[cfg(test)]
    pub(super) fn from_parts(vault: VaultId, object_ids: [u8; 32], key: [u8; 32]) -> Self {
        Self {
            vault,
            object_ids: Zeroizing::new(object_ids),
            current: (FIRST_GENERATION, Zeroizing::new(key)),
            older: BTreeMap::new(),
        }
    }

    /// Le coffre de ces clés.
    pub fn vault(&self) -> VaultId {
        self.vault
    }

    /// Génération qui chiffre les prochains objets.
    pub fn generation(&self) -> u32 {
        self.current.0
    }

    /// Les mêmes clés avec une génération de plus, après la révocation d'un lien.
    pub fn rotated(&self) -> Result<Self, CryptoError> {
        let (generation, key) = &self.current;
        let next = generation.checked_add(1).ok_or(CryptoError::Malformed)?;
        let mut older = self.older.clone();
        older.insert(*generation, key.clone());
        Ok(Self {
            vault: self.vault,
            object_ids: self.object_ids.clone(),
            current: (next, random_key()?),
            older,
        })
    }

    /// Identifiant d'un objet pour le serveur.
    pub fn object_id(&self, name: ObjectName<'_>) -> Result<ObjectId, CryptoError> {
        let mut mac = Hmac::<Sha256>::new_from_slice(self.object_ids.as_slice())
            .map_err(|_| CryptoError::Malformed)?;
        mac.update(name.to_text().as_bytes());
        Ok(ObjectId::from_bytes(mac.finalize().into_bytes().into()))
    }

    /// Chiffre une version d'un objet. `counter` : le dernier connu, plus un.
    pub fn seal(
        &self,
        id: ObjectId,
        counter: u64,
        content: &Content,
    ) -> Result<Vec<u8>, CryptoError> {
        let (generation, key) = &self.current;
        object::seal(key, *generation, self.place(id), counter, content)
    }

    /// Déchiffre un objet reçu. [`CryptoError::UnknownGeneration`] : la clé a changé, relire
    /// le trousseau.
    pub fn open(&self, id: ObjectId, bytes: &[u8]) -> Result<Opened, CryptoError> {
        let generation = object::generation(bytes)?;
        let key = if generation == self.current.0 {
            &self.current.1
        } else {
            self.older
                .get(&generation)
                .ok_or(CryptoError::UnknownGeneration(generation))?
        };
        object::open(key, self.place(id), bytes)
    }

    fn place(&self, object: ObjectId) -> Place {
        Place {
            vault: self.vault,
            object,
        }
    }

    /// Le trousseau à déposer pour un accès.
    pub fn seal_keyring(
        &self,
        holder: Holder,
        wrapping: &WrappingKey,
    ) -> Result<Opaque, CryptoError> {
        let count = u32::try_from(self.older.len() + 1).map_err(|_| CryptoError::Malformed)?;
        let mut plain = Zeroizing::new(Vec::with_capacity(
            32 + COUNT_BYTES + ENTRY_BYTES * (self.older.len() + 1),
        ));
        plain.extend_from_slice(self.object_ids.as_slice());
        plain.extend_from_slice(&count.to_be_bytes());
        let current = std::iter::once((&self.current.0, &self.current.1));
        for (generation, key) in self.older.iter().chain(current) {
            plain.extend_from_slice(&generation.to_be_bytes());
            plain.extend_from_slice(key.as_slice());
        }
        let sealed = wrapping.seal(&holder.associated(self.vault), &plain)?;
        Ok(Opaque::new(sealed))
    }

    /// Ouvre un trousseau reçu. `generation` : celle que le serveur annonce avec lui.
    pub fn open_keyring(
        vault: VaultId,
        holder: Holder,
        wrapping: &WrappingKey,
        generation: u32,
        keyring: &Opaque,
    ) -> Result<Self, CryptoError> {
        let plain = wrapping.open(&holder.associated(vault), keyring.as_bytes())?;
        let (object_ids, mut older) = parse(&plain).ok_or(CryptoError::Malformed)?;
        let current = older.pop_last().ok_or(CryptoError::Malformed)?;
        if current.0 != generation {
            return Err(CryptoError::UnknownGeneration(generation));
        }
        Ok(Self {
            vault,
            object_ids,
            current,
            older,
        })
    }
}

fn parse(plain: &[u8]) -> Option<(Key, BTreeMap<u32, Key>)> {
    let (object_ids, rest) = plain.split_first_chunk::<32>()?;
    let (count, entries) = rest.split_first_chunk::<COUNT_BYTES>()?;
    let (entries, left) = entries.as_chunks::<ENTRY_BYTES>();
    let keys: BTreeMap<u32, Key> = entries
        .iter()
        .filter_map(|entry| {
            let (generation, key) = entry.split_first_chunk::<4>()?;
            Some((
                u32::from_be_bytes(*generation),
                Zeroizing::new(key.try_into().ok()?),
            ))
        })
        .collect();
    let expected = usize::try_from(u32::from_be_bytes(*count)).ok()?;
    (left.is_empty() && keys.len() == expected).then(|| (Zeroizing::new(*object_ids), keys))
}

/// Les clés n'apparaissent jamais dans les traces.
impl fmt::Debug for VaultKeys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "VaultKeys({}, génération {})",
            self.vault, self.current.0
        )
    }
}
