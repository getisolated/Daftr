//! « Rejoindre un cloud existant » : cet appareil a scanné un QR code ou collé un lien.

use cloud_protocol::messages::{PairingRequest, PairingState};
use cloud_protocol::{ErrorCode, PairingId};
use domain::profile::ProfileId;
use domain::sync::DeviceName;
use platform::sync::lock;
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

use super::CloudEngine;
use super::flow::Flow;
use crate::client::CloudClient;
use crate::crypto::{PairingConfig, PairingRequester, PairingSecret};
use crate::error::{Error, LinkEnd, Result};

/// Demande de liaison de cet appareil.
pub struct JoinRequest {
    /// Le profil à brancher.
    pub profile: ProfileId,
    /// Texte scanné ou collé.
    pub uri: String,
    /// Nom de cet appareil, montré au propriétaire.
    pub device_name: DeviceName,
}

/// Étape d'une liaison, côté nouvel appareil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinState {
    /// Contact avec le serveur.
    Opening,
    /// « Confirmez sur votre PC », après avoir comparé ce code.
    Comparing {
        /// Code à comparer.
        code: String,
    },
    /// Le profil est branché.
    Joined,
    /// Terminé sans succès.
    Failed {
        /// Clé stable de la cause.
        reason: &'static str,
    },
}

impl CloudEngine {
    /// Demande la liaison ; remplace la précédente.
    pub async fn start_join(&self, request: JoinRequest) -> Result<watch::Receiver<JoinState>> {
        let (server, secret) = PairingSecret::parse_uri(&request.uri)?;
        self.ensure_not_joined(&request.profile).await?;
        let client = CloudClient::new(server, Some(secret.token()?))?;
        let (state, receiver) = watch::channel(JoinState::Opening);
        let guest = Guest {
            engine: self.clone(),
            client,
            id: secret.id(),
            requester: PairingRequester::new(secret)?,
        };
        let run = async move {
            let end = match guest.join(&request, &state).await {
                Ok(()) => JoinState::Joined,
                Err(error) => {
                    tracing::warn!(%error, "liaison cloud refusée ou interrompue");
                    JoinState::Failed {
                        reason: error.reason(),
                    }
                }
            };
            state.send_replace(end);
        };
        let task = self.0.deps.runtime.spawn(run).abort_handle();
        // L'appareil n'attend aucune réponse de son utilisateur
        let (answers, _) = mpsc::channel(1);
        *lock(&self.0.join) = Some(Flow {
            state: receiver.clone(),
            answers,
            task,
        });
        Ok(receiver)
    }

    /// Abandonne la demande.
    pub fn stop_join(&self) {
        lock(&self.0.join).take();
    }
}

struct Guest {
    engine: CloudEngine,
    client: CloudClient,
    id: PairingId,
    requester: PairingRequester,
}

impl Guest {
    async fn join(&self, request: &JoinRequest, state: &watch::Sender<JoinState>) -> Result<()> {
        let sent = PairingRequest {
            request: self.requester.request(&request.device_name)?,
        };
        self.client
            .request_pairing(self.id, &sent)
            .await
            .map_err(ended)?;
        state.send_replace(JoinState::Comparing {
            code: self.requester.code()?.to_string(),
        });

        let config = self.wait().await?;
        self.engine
            .install(
                &request.profile,
                &self.client,
                config.token,
                config.recovery,
            )
            .await?;
        // L'accès est enregistré : la liaison n'a plus de raison d'exister
        if let Err(error) = self.client.finish_pairing(self.id).await {
            tracing::debug!(%error, "liaison non effacée, elle expirera");
        }
        Ok(())
    }

    /// Attend la réponse du propriétaire.
    async fn wait(&self) -> Result<PairingConfig> {
        let timing = self.engine.0.deps.timing;
        let deadline = Instant::now() + timing.link_lifetime;
        while Instant::now() < deadline {
            tokio::time::sleep(timing.link_poll).await;
            let status = match self.client.pairing(self.id).await {
                Ok(status) => status,
                Err(error) if error.is_transient() => continue,
                Err(error) => return Err(ended(error)),
            };
            match (status.state, status.answer) {
                (PairingState::Accepted, Some(answer)) => {
                    return Ok(self.requester.open_answer(&answer)?);
                }
                (PairingState::Refused, _) => return Err(Error::LinkEnded(LinkEnd::Refused)),
                (PairingState::Contested, _) => return Err(Error::LinkEnded(LinkEnd::Contested)),
                _ => {}
            }
        }
        Err(Error::LinkEnded(LinkEnd::Expired))
    }
}

/// Une liaison inconnue a expiré ; déjà demandée, elle est contestée.
fn ended(error: Error) -> Error {
    match error {
        Error::Refused {
            code: ErrorCode::NotFound | ErrorCode::Unauthorized,
            ..
        } => Error::LinkEnded(LinkEnd::Expired),
        Error::Refused {
            code: ErrorCode::InvalidState,
            ..
        } => Error::LinkEnded(LinkEnd::Contested),
        error => error,
    }
}
