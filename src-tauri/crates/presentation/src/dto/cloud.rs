//! Synchronisation cloud du profil actif.

use serde::Serialize;
use ts_rs::TS;

/// Où en est la synchronisation cloud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CloudStatusKind {
    /// Échange en cours.
    Syncing,
    /// Tout est envoyé et reçu.
    UpToDate,
    /// En pause.
    Paused,
    /// Serveur injoignable.
    Offline,
    /// Serveur plein.
    QuotaFull,
    /// Une action de l'utilisateur est nécessaire.
    Error,
}

/// État de la synchronisation cloud.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudStatusDto {
    /// État.
    pub state: CloudStatusKind,
    /// Clé stable de la cause, que l'interface traduit.
    pub reason: Option<String>,
    /// Notes trop grosses pour ce serveur.
    pub too_large: u32,
    /// Des notes viennent d'une version plus récente de Daftr.
    pub unreadable: bool,
}

/// Un appareil lié en LAN attend l'accès au cloud du profil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudRequestDto {
    /// Clé publique de l'appareil.
    pub device_key: String,
    /// Son nom.
    pub device_name: String,
}

/// Le cloud du profil actif (commande `cloud_state`, relue à chaque `cloud:changed`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudOverviewDto {
    /// Adresse du serveur, `null` sans cloud.
    pub server: Option<String>,
    /// État, `null` sans cloud.
    pub status: Option<CloudStatusDto>,
    /// Le profil a un mot de passe, exigé avant de montrer ou de donner ses clés.
    pub password_required: bool,
    /// Appareils du réseau local en attente d'une réponse.
    pub requests: Vec<CloudRequestDto>,
}

/// Un appareil qui a accès au cloud.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudDeviceDto {
    /// Identifiant.
    pub id: String,
    /// Nom, `null` s'il est illisible (appareil d'un autre profil du même serveur).
    pub name: Option<String>,
    /// Date d'ajout, en millisecondes Unix.
    #[ts(type = "number")]
    pub created_at: u64,
    /// C'est cet appareil.
    pub current: bool,
}

/// Étape de « Lier un appareil » (événement `cloud:link`).
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "step",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum CloudLinkDto {
    /// Contact avec le serveur.
    Opening,
    /// Invitation affichée.
    Waiting {
        /// Lien à coller, secret.
        uri: String,
        /// Le même en QR code (SVG).
        qr_svg: String,
        /// L'invitation précédente a été vue par un autre appareil.
        replaced: bool,
    },
    /// Un appareil attend la réponse de l'utilisateur.
    Requested {
        /// Son nom.
        name: String,
        /// Code à comparer avec le sien.
        code: String,
    },
    /// Appareil autorisé.
    Linked {
        /// Son nom.
        name: String,
    },
    /// Terminé sans succès.
    Failed {
        /// Clé stable de la cause.
        reason: String,
    },
}

/// Étape de « Rejoindre un cloud existant » (événement `cloud:join`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "step",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum CloudJoinDto {
    /// Contact avec le serveur.
    Opening,
    /// À confirmer sur l'autre appareil, après avoir comparé ce code.
    Comparing {
        /// Code à comparer.
        code: String,
    },
    /// Le profil est branché.
    Joined,
    /// Terminé sans succès.
    Failed {
        /// Clé stable de la cause.
        reason: String,
    },
}

/// Un appareil du réseau local a donné accès à son cloud (événement `cloud:adopted`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudAdoptedDto {
    /// Nom du profil, `null` sans nom.
    pub profile_name: Option<String>,
    /// Nom de l'appareil qui a donné l'accès.
    pub device_name: String,
    /// Clé stable de la cause d'un échec, `null` si le profil est branché.
    pub reason: Option<String>,
}
