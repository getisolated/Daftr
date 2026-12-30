use serde::{Deserialize, Serialize};

use crate::{ObjectId, Opaque, VaultId};

/// `GET /vaults`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vaults {
    /// Les coffres du compte.
    pub vaults: Vec<Vault>,
}

/// Un coffre du compte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vault {
    /// Son identifiant.
    pub id: VaultId,
    /// Valeur aléatoire qui change quand le coffre est recréé ou restauré.
    pub epoch: String,
    /// Génération de sa clé.
    pub generation: u32,
}

/// `POST /vaults`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewVault {
    /// Identifiant choisi par le client.
    pub id: VaultId,
    /// Trousseau du propriétaire.
    pub keyring: Opaque,
}

/// Réponse à `POST /vaults`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultCreated {
    /// `epoch` du coffre.
    pub epoch: String,
    /// Génération de sa clé.
    pub generation: u32,
    /// `false` : le coffre existait, le trousseau envoyé est ignoré.
    pub created: bool,
}

/// `GET /vaults/{v}/keyring`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keyring {
    /// Génération actuelle du coffre.
    pub generation: u32,
    /// Trousseau chiffré pour l'accès utilisé.
    pub keyring: Opaque,
}

/// Manifeste de `POST /vaults/{v}/objects`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushManifest {
    /// `epoch` connu du client.
    pub epoch: String,
    /// Génération de la clé qui a chiffré les objets.
    pub generation: u32,
    /// Les objets envoyés.
    pub items: Vec<PushItem>,
}

/// Un objet envoyé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushItem {
    /// L'objet.
    pub id: ObjectId,
    /// Dernier `rev` connu, `0` pour un nouvel objet.
    pub base: u64,
    /// Début de ses octets dans `data`.
    pub offset: u64,
    /// Nombre d'octets.
    pub length: u64,
}

/// Réponse à `POST /vaults/{v}/objects`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushResults {
    /// Un résultat par objet, dans l'ordre reçu.
    pub results: Vec<PushResult>,
}

/// Résultat pour un objet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushResult {
    /// L'objet.
    pub id: ObjectId,
    /// Écrit ou refusé.
    pub status: PushStatus,
    /// `rev` actuel de l'objet, `0` s'il n'existe pas.
    pub rev: u64,
}

/// Issue de l'écriture d'un objet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PushStatus {
    /// Écrit.
    Ok,
    /// Quelqu'un a écrit depuis : recevoir, fusionner, renvoyer.
    Conflict,
    /// Objet au-delà de la limite du serveur.
    TooLarge,
    /// Plus de place pour cet objet.
    QuotaExceeded,
}

/// Manifeste d'une page de `GET /vaults/{v}/changes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changes {
    /// `epoch` du coffre.
    pub epoch: String,
    /// Curseur de la page suivante.
    pub next: u64,
    /// D'autres objets suivent.
    pub more: bool,
    /// Objets modifiés, par `rev` croissant.
    pub items: Vec<ChangedObject>,
}

/// Un objet reçu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedObject {
    /// L'objet.
    pub id: ObjectId,
    /// Sa version.
    pub rev: u64,
    /// Début de ses octets.
    pub offset: u64,
    /// Nombre d'octets.
    pub length: u64,
}
