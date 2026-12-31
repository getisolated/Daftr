//! Secret d'un lien de partage : il donne le jeton envoyé au serveur et la clé qui ouvre le
//! trousseau, mais n'est jamais envoyé lui-même.

use std::fmt;

use cloud_protocol::{AccessToken, LinkId};

use super::{Key, WrappingKey, derive, random, random_key};
use crate::error::CryptoError;

/// Un lien de partage, vu de ceux qui le connaissent.
#[derive(Clone)]
pub struct LinkSecret {
    id: LinkId,
    secret: Key,
}

impl LinkSecret {
    /// Un nouveau lien.
    pub fn generate() -> Result<Self, CryptoError> {
        Ok(Self {
            id: LinkId::from_bytes(random()?),
            secret: random_key()?,
        })
    }

    /// Un lien reçu ou enregistré.
    pub fn from_parts(id: LinkId, secret: [u8; 32]) -> Self {
        Self {
            id,
            secret: Key::new(secret),
        }
    }

    /// Identifiant du lien, connu du serveur.
    pub fn id(&self) -> LinkId {
        self.id
    }

    /// Le secret `k`, à écrire après `#` dans l'adresse partagée.
    pub fn secret(&self) -> &[u8; 32] {
        &self.secret
    }

    /// Jeton d'accès. Le serveur ne peut pas en déduire le secret.
    pub fn token(&self) -> Result<AccessToken, CryptoError> {
        let bytes = derive(
            self.secret.as_slice(),
            self.id.as_bytes(),
            "daftr-cloud/v1/link/token",
        )?;
        Ok(AccessToken::from_bytes(&bytes))
    }

    /// Clé du trousseau déposé pour ce lien.
    pub fn wrapping_key(&self) -> Result<WrappingKey, CryptoError> {
        derive(
            self.secret.as_slice(),
            self.id.as_bytes(),
            "daftr-cloud/v1/link/keyring",
        )
        .map(WrappingKey)
    }
}

/// Le secret n'apparaît jamais dans les traces.
impl fmt::Debug for LinkSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "LinkSecret({}, ******)", self.id)
    }
}
