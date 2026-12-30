//! Codes d'erreur du contrat et leur statut HTTP.

use serde::{Deserialize, Serialize};

/// Cause d'un refus. Le client se fie au code, jamais au statut seul : un `410` venu d'un
/// autre logiciel (proxy, hébergeur) ne doit rien effacer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Requête mal formée.
    Invalid,
    /// Jeton refusé.
    Unauthorized,
    /// Droit insuffisant.
    Forbidden,
    /// Inconnu, ou invisible pour ce jeton.
    NotFound,
    /// Identifiant déjà pris avec d'autres données.
    Exists,
    /// Le coffre a été recréé ou restauré : tout est à relire.
    EpochChanged,
    /// La clé du coffre a changé : relire le trousseau.
    StaleKey,
    /// Les trousseaux envoyés ne couvrent pas exactement les liens restants.
    LinksChanged,
    /// Étape de liaison impossible dans cet état.
    InvalidState,
    /// Accès révoqué.
    Revoked,
    /// Requête trop grosse.
    TooLarge,
    /// Trop de requêtes.
    RateLimited,
    /// Espace plein.
    QuotaExceeded,
    /// Panne du serveur.
    Internal,
    /// Code d'une version plus récente du contrat.
    #[serde(other)]
    Unknown,
}

impl ErrorCode {
    /// Le statut HTTP qui accompagne le code.
    pub const fn status(self) -> u16 {
        match self {
            Self::Invalid => 400,
            Self::Unauthorized => 401,
            Self::Forbidden => 403,
            Self::NotFound => 404,
            Self::Exists
            | Self::EpochChanged
            | Self::StaleKey
            | Self::LinksChanged
            | Self::InvalidState => 409,
            Self::Revoked => 410,
            Self::TooLarge => 413,
            Self::RateLimited => 429,
            Self::Internal | Self::Unknown => 500,
            Self::QuotaExceeded => 507,
        }
    }
}

/// Corps d'une réponse d'erreur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// Le détail.
    pub error: ErrorDetail,
}

/// Détail d'une erreur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorDetail {
    /// Cause, lue par le client.
    pub code: ErrorCode,
    /// Texte libre, pour le diagnostic seulement.
    #[serde(default)]
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_written_in_snake_case() {
        let body = ErrorBody {
            error: ErrorDetail {
                code: ErrorCode::StaleKey,
                message: "x".to_owned(),
            },
        };
        let json = serde_json::to_string(&body).unwrap();
        assert_eq!(json, r#"{"error":{"code":"stale_key","message":"x"}}"#);
    }

    #[test]
    fn a_newer_code_is_read_as_unknown() {
        let body: ErrorBody = serde_json::from_str(r#"{"error":{"code":"brand_new"}}"#).unwrap();
        assert_eq!(body.error.code, ErrorCode::Unknown);
    }
}
