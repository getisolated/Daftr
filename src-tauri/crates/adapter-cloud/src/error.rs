//! Erreurs du cloud. Tout ce qui vient du serveur est non fiable : une réponse inattendue
//! donne une erreur, jamais une panique ni une suppression.

use std::time::Duration;

use cloud_protocol::ErrorCode;

use crate::crypto::PairingUriError;

/// Échec d'un échange avec le serveur, ou du chiffrement.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Serveur injoignable, ou connexion coupée.
    #[error("cloud server unreachable: {0}")]
    Unreachable(String),
    /// Vérification des certificats impossible à préparer.
    #[error("tls unavailable: {0}")]
    Tls(String),
    /// Refus prévu par le contrat.
    #[error("refused by the cloud server: {code:?}")]
    Refused {
        /// Cause.
        code: ErrorCode,
        /// Attente demandée par le serveur.
        retry_after: Option<Duration>,
    },
    /// Réponse qui ne vient pas d'un serveur compatible (page d'un hébergeur, portail Wi-Fi).
    #[error("unexpected answer from the cloud server (status {0})")]
    Unexpected(u16),
    /// Échec du chiffrement.
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    /// Base du profil illisible.
    #[error(transparent)]
    Storage(app::AppError),
    /// Le profil n'est pas branché sur un coffre.
    #[error("profile without cloud")]
    NotJoined,
    /// Le profil est déjà branché sur un coffre.
    #[error("profile already in the cloud")]
    AlreadyJoined,
    /// Jeton ou clé de récupération absents du coffre à secrets de cet appareil.
    #[error("cloud secrets missing on this device")]
    MissingSecret,
    /// Aucun coffre de ce compte ne s'ouvre avec cette clé de récupération.
    #[error("no vault for this recovery key")]
    UnknownRecoveryKey,
    /// QR code ou lien de liaison refusé.
    #[error(transparent)]
    Link(#[from] PairingUriError),
    /// Liaison terminée sans succès.
    #[error("device link ended: {0:?}")]
    LinkEnded(LinkEnd),
}

impl Error {
    /// La même demande peut réussir plus tard, sans rien changer.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Unreachable(_) | Self::Unexpected(_) => true,
            Self::Refused { code, .. } => {
                matches!(code, ErrorCode::RateLimited | ErrorCode::Internal)
            }
            _ => false,
        }
    }

    /// Clé stable de la cause, traduite par l'interface.
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Unreachable(_) => "unreachable",
            Self::Tls(_) => "tls",
            Self::Refused { code, .. } => refusal(*code),
            Self::Unexpected(_) => "incompatible_server",
            Self::Crypto(_) => "wrong_recovery_key",
            Self::Storage(_) => "storage_failed",
            Self::NotJoined => "not_joined",
            Self::AlreadyJoined => "already_joined",
            Self::MissingSecret => "missing_secret",
            Self::UnknownRecoveryKey => "unknown_recovery_key",
            Self::Link(PairingUriError::Newer) => "newer_link",
            Self::Link(_) => "invalid_link",
            Self::LinkEnded(end) => end.reason(),
        }
    }

    /// L'accès a été révoqué par l'hôte : seul cas qui efface le cache d'une note reçue.
    pub fn is_revoked(&self) -> bool {
        matches!(self, Self::Refused { code, .. } if *code == ErrorCode::Revoked)
    }
}

/// Fin d'une liaison sans succès.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkEnd {
    /// Le propriétaire a refusé.
    Refused,
    /// Un autre appareil a fait une demande avec le même QR code.
    Contested,
    /// Délai dépassé, ou lien déjà utilisé.
    Expired,
}

impl LinkEnd {
    fn reason(self) -> &'static str {
        match self {
            Self::Refused => "link_refused",
            Self::Contested => "link_contested",
            Self::Expired => "link_expired",
        }
    }
}

fn refusal(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::Unauthorized | ErrorCode::Revoked => "unauthorized",
        ErrorCode::Forbidden => "forbidden",
        ErrorCode::NotFound => "not_found",
        ErrorCode::RateLimited => "rate_limited",
        ErrorCode::QuotaExceeded => "quota_exceeded",
        ErrorCode::Internal => "server_failed",
        _ => "refused",
    }
}

/// Échec du chiffrement ou donnée chiffrée refusée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CryptoError {
    /// Le système ne fournit pas d'aléa.
    #[error("system randomness unavailable")]
    Random,
    /// Donnée altérée, d'un autre coffre, ou chiffrée avec une autre clé.
    #[error("cannot decrypt")]
    Decrypt,
    /// Donnée trop courte ou incohérente.
    #[error("malformed encrypted data")]
    Malformed,
    /// Format d'une version plus récente.
    #[error("unsupported encryption format {0}")]
    Version(u8),
    /// Clé absente du trousseau : le relire.
    #[error("unknown key generation {0}")]
    UnknownGeneration(u32),
}

/// Résultat du cloud.
pub type Result<T> = std::result::Result<T, Error>;
