//! Passage du LAN au cloud : l'appareil qui a le cloud d'un profil le propose (`CloudOffer`),
//! l'autre répond qu'il n'en a pas (`CloudWanted`), l'utilisateur confirme, puis l'accès part
//! (`CloudAccess`). Seulement vers un appareil qui annonce [`FEATURE_CLOUD`].

use std::fmt;

use app::ports::cloud::CloudAccess;
use app::ports::secrets::Secret;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Bit de `Hello::features` : l'appareil comprend les messages du passage au cloud.
pub(crate) const FEATURE_CLOUD: u8 = 1 << 4;

/// Longueur maximale de l'adresse et de chaque secret reçus.
const MAX_FIELD_BYTES: usize = 2048;

/// Accès au cloud d'un profil.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CloudAccessEntry {
    /// Espace du profil.
    pub space: [u8; 32],
    /// Adresse du serveur.
    server: String,
    /// Jeton de l'appareil destinataire.
    token: Vec<u8>,
    /// Clé de récupération du profil.
    recovery: Vec<u8>,
}

/// Les secrets restent hors des traces.
impl fmt::Debug for CloudAccessEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CloudAccessEntry")
            .finish_non_exhaustive()
    }
}

impl CloudAccessEntry {
    /// L'accès à envoyer.
    pub(crate) fn new(space: [u8; 32], access: &CloudAccess) -> Self {
        Self {
            space,
            server: access.server.clone(),
            token: access.token.as_bytes().to_vec(),
            recovery: access.recovery.as_bytes().to_vec(),
        }
    }

    /// L'accès reçu.
    pub(crate) fn open(self) -> Result<CloudAccess> {
        let longest = self
            .server
            .len()
            .max(self.token.len())
            .max(self.recovery.len());
        if longest > MAX_FIELD_BYTES {
            return Err(Error::Malformed);
        }
        Ok(CloudAccess {
            server: self.server,
            token: Secret::new(self.token),
            recovery: Secret::new(self.recovery),
        })
    }
}
