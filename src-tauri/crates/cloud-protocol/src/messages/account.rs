use serde::{Deserialize, Serialize};

use crate::{DeviceId, Opaque, TokenHash, VaultId};

/// `GET /info`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Info {
    /// Toujours [`SERVICE_NAME`](crate::SERVICE_NAME).
    pub service: String,
    /// Version du contrat.
    pub protocol: u32,
    /// Le serveur accepte un WebSocket pour le temps réel.
    #[serde(default)]
    pub websocket: bool,
    /// Tailles maximales.
    pub limits: Limits,
}

/// Tailles maximales annoncées par un serveur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Octets d'un objet chiffré.
    pub object: u64,
    /// Octets de `data` par envoi.
    pub request: u64,
    /// Objets par envoi.
    pub items: u64,
}

impl Limits {
    /// Plus petite taille d'objet qu'un serveur peut annoncer.
    pub const MIN_OBJECT: u64 = 1024 * 1024;

    /// Les limites respectent le minimum du contrat.
    pub fn is_valid(&self) -> bool {
        self.object >= Self::MIN_OBJECT && self.request >= self.object && self.items >= 1
    }
}

/// Droit d'un lien.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Right {
    /// Lecture seule.
    Read,
    /// Lecture et modification.
    Write,
}

/// `GET /access` : ce que permet le jeton utilisé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Access {
    /// Tout le compte.
    Owner {
        /// L'appareil du jeton ; absent pour le jeton d'installation.
        device: Option<DeviceId>,
    },
    /// Un seul coffre.
    Link {
        /// Le coffre partagé.
        vault: VaultId,
        /// Le droit du lien.
        right: Right,
    },
}

/// `POST /devices`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewDevice {
    /// Identifiant tiré au hasard.
    pub id: DeviceId,
    /// Empreinte du jeton de l'appareil.
    pub token_hash: TokenHash,
    /// Nom chiffré.
    pub label: Opaque,
}

/// `GET /devices`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Devices {
    /// Les appareils non révoqués.
    pub devices: Vec<Device>,
}

/// Un appareil du compte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// Son identifiant.
    pub id: DeviceId,
    /// Son nom chiffré.
    pub label: Opaque,
    /// Date d'ajout, en secondes Unix.
    pub created_at: u64,
}
