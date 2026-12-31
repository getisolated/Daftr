//! Erreurs du cloud. Tout ce qui vient du serveur est non fiable : une réponse inattendue
//! donne une erreur, jamais une panique ni une suppression.

use std::time::Duration;

use cloud_protocol::ErrorCode;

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
}

impl Error {
    /// La même demande peut réussir plus tard, sans rien changer.
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Unreachable(_) | Self::Unexpected(_) => true,
            Self::Refused { code, .. } => {
                matches!(code, ErrorCode::RateLimited | ErrorCode::Internal)
            }
            Self::Tls(_) | Self::Crypto(_) | Self::Storage(_) | Self::NotJoined => false,
        }
    }

    /// L'accès a été révoqué par l'hôte : seul cas qui efface le cache d'une note reçue.
    pub fn is_revoked(&self) -> bool {
        matches!(self, Self::Refused { code, .. } if *code == ErrorCode::Revoked)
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
