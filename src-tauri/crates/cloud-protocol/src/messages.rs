//! Corps JSON des requêtes et des réponses. Un champ inconnu est ignoré.

mod account;
mod pairing;
mod sharing;
mod vault;

pub use account::{Access, Device, Devices, Info, Limits, NewDevice, Right};
pub use pairing::{
    MAX_PAIRING_BYTES, MAX_PAIRING_TTL, NewPairing, PairingAnswer, PairingRequest, PairingState,
    PairingStatus,
};
pub use sharing::{Join, Leave, Link, LinkKeyring, Links, Member, Members, NewLink, RevokeLinks};
pub use vault::{
    ChangedObject, Changes, Keyring, NewVault, PushItem, PushManifest, PushResult, PushResults,
    PushStatus, Vault, VaultCreated, Vaults,
};

use serde::{Deserialize, Serialize};

/// Corps sans champ : `{}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Empty {}
