//! Contrat HTTP entre l'application et un serveur cloud (`docs/sync/contrat-cloud.md`) :
//! identifiants, messages JSON, codes d'erreur et cadrage des objets. Sans réseau ni
//! chiffrement : partagé par le client, le serveur de test et la suite de conformité.

mod address;
mod codec;
mod error;
mod frame;
mod ids;
pub mod messages;
mod token;

pub use address::{AddressError, ServerAddress};
pub use codec::Opaque;
pub use error::{ErrorBody, ErrorCode, ErrorDetail};
pub use frame::{Frame, FrameError, slice};
pub use ids::{DeviceId, LinkId, MemberId, ObjectId, PairingId, VaultId};
pub use token::{AccessToken, TokenHash};

/// Version du contrat, annoncée par `GET /info` et présente dans le chemin des routes.
pub const PROTOCOL_VERSION: u32 = 1;

/// Valeur de `service` dans `GET /info` : distingue un serveur compatible d'un autre site.
pub const SERVICE_NAME: &str = "daftr-cloud";

/// Champ de formulaire qui porte le JSON de chaque `POST`.
pub const MANIFEST_FIELD: &str = "manifest";

/// Champ de formulaire (fichier) qui porte les octets des objets.
pub const DATA_FIELD: &str = "data";

/// Plus grand compteur de version admis : au-delà, un entier JSON perd sa précision.
pub const MAX_REV: u64 = (1 << 53) - 1;
