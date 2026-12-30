use serde::{Deserialize, Serialize};

use crate::{Opaque, PairingId, TokenHash};

/// Durée de vie maximale d'une liaison sans demande, en secondes.
pub const MAX_PAIRING_TTL: u64 = 600;

/// Taille maximale d'une demande ou d'une réponse de liaison.
pub const MAX_PAIRING_BYTES: usize = 16 * 1024;

/// `POST /pairings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewPairing {
    /// Identifiant affiché dans le QR code.
    pub id: PairingId,
    /// Empreinte du jeton dérivé du secret du QR code.
    pub token_hash: TokenHash,
    /// Durée d'attente d'une demande, en secondes.
    pub ttl: u64,
}

/// `POST /pairings/{i}/request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingRequest {
    /// Clé publique et nom de l'appareil, chiffrés avec le secret du QR code.
    pub request: Opaque,
}

/// `POST /pairings/{i}/answer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingAnswer {
    /// L'utilisateur a autorisé l'appareil.
    pub accept: bool,
    /// Configuration chiffrée pour cet appareil, si `accept` est vrai.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Opaque>,
}

/// `GET /pairings/{i}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingStatus {
    /// Étape atteinte.
    pub state: PairingState,
    /// La demande, rendue au propriétaire seulement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<Opaque>,
    /// La réponse, rendue à l'appareil seulement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Opaque>,
}

/// Étape d'une liaison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PairingState {
    /// Aucune demande reçue.
    Waiting,
    /// Un appareil attend la confirmation.
    Requested,
    /// Autorisé.
    Accepted,
    /// Refusé.
    Refused,
    /// Deux appareils différents ont fait une demande : aucun n'est accepté.
    Contested,
}
