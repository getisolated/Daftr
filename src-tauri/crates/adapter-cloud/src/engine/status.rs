use crate::error::Error;

/// Où en est la synchronisation cloud d'un profil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudState {
    /// Échange en cours.
    Syncing,
    /// Tout est envoyé et reçu.
    UpToDate,
    /// En pause.
    Paused,
    /// Serveur injoignable : nouvelles tentatives espacées.
    Offline,
    /// Serveur plein : des notes attendent.
    QuotaFull,
    /// Une action de l'utilisateur est nécessaire.
    Error,
}

/// État montré par l'interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudStatus {
    /// État.
    pub state: CloudState,
    /// Clé stable de la cause d'une erreur ou d'une panne.
    pub reason: Option<&'static str>,
    /// Notes trop grosses pour ce serveur.
    pub too_large: usize,
    /// Des objets du serveur viennent d'une version plus récente de Daftr.
    pub unreadable: bool,
}

impl CloudStatus {
    pub(super) fn new(state: CloudState) -> Self {
        Self {
            state,
            reason: None,
            too_large: 0,
            unreadable: false,
        }
    }

    pub(super) fn failed(error: &Error) -> Self {
        let state = if error.is_transient() {
            CloudState::Offline
        } else {
            CloudState::Error
        };
        Self {
            reason: Some(error.reason()),
            ..Self::new(state)
        }
    }
}
