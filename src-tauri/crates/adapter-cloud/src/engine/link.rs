//! « Lier un téléphone » : cet appareil montre un QR code (renouvelé) ou un lien à copier,
//! attend une demande, puis la réponse de l'utilisateur.

use std::collections::VecDeque;
use std::time::Duration;

use cloud_protocol::messages::{NewPairing, PairingAnswer, PairingState};
use cloud_protocol::{ErrorCode, PairingId};
use domain::profile::ProfileId;
use platform::sync::lock;
use qrcode::QrCode;
use qrcode::render::svg;
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;

use super::CloudEngine;
use super::account::{ProfileAccess, register};
use super::flow::Flow;
use crate::crypto::{PairingCandidate, PairingConfig, PairingSecret};
use crate::error::{Error, LinkEnd, Result};

/// Taille minimale du QR code, en pixels.
const SVG_MIN_SIZE: u32 = 240;

/// Comment l'autre appareil reçoit l'invitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMode {
    /// QR code renouvelé, à scanner devant l'écran.
    Qr,
    /// Lien à coller sur un PC distant : unique, il ne change pas.
    Copy,
}

/// Étape d'une liaison, côté propriétaire.
#[derive(Clone, PartialEq, Eq)]
pub enum LinkState {
    /// Contact avec le serveur.
    Opening,
    /// Invitation affichée.
    Waiting {
        /// Le lien, secret.
        uri: String,
        /// Le même en QR code.
        qr_svg: String,
        /// Un autre appareil a brouillé l'invitation précédente : elle a été remplacée.
        replaced: bool,
    },
    /// Un appareil attend la réponse de l'utilisateur.
    Requested {
        /// Nom qu'il se donne.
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
        reason: &'static str,
    },
}

/// Invitations en cours : la plus récente est affichée, la précédente reste acceptée.
struct Invitations {
    mode: LinkMode,
    open: VecDeque<(PairingSecret, Instant)>,
}

impl CloudEngine {
    /// Ouvre une liaison pour le profil ; remplace la précédente.
    pub async fn start_link(
        &self,
        profile: &ProfileId,
        mode: LinkMode,
    ) -> Result<watch::Receiver<LinkState>> {
        let store = self.store(profile).await?;
        let access = self.access(profile, &store).await?;
        let (state, receiver) = watch::channel(LinkState::Opening);
        let (answers, decisions) = mpsc::channel(1);
        let host = LinkHost {
            engine: self.clone(),
            profile: profile.clone(),
            access,
            state,
            decisions,
        };
        let task = self.0.deps.runtime.spawn(host.run(mode)).abort_handle();
        *lock(&self.0.link) = Some(Flow {
            state: receiver.clone(),
            answers,
            task,
        });
        Ok(receiver)
    }

    /// Autorise ou refuse l'appareil affiché. Sans effet s'il n'y en a pas.
    pub fn answer_link(&self, accept: bool) {
        if let Some(flow) = lock(&self.0.link).as_ref()
            && matches!(*flow.state.borrow(), LinkState::Requested { .. })
        {
            // Plein : une réponse est déjà en route
            let _ = flow.answers.try_send(accept);
        }
    }

    /// Ferme la liaison.
    pub fn stop_link(&self) {
        lock(&self.0.link).take();
    }
}

struct LinkHost {
    engine: CloudEngine,
    profile: ProfileId,
    access: ProfileAccess,
    state: watch::Sender<LinkState>,
    decisions: mpsc::Receiver<bool>,
}

impl LinkHost {
    async fn run(mut self, mode: LinkMode) {
        let end = match self.host(mode).await {
            Ok(name) => LinkState::Linked { name },
            Err(error) => {
                tracing::warn!(%error, "liaison cloud terminée sans succès");
                LinkState::Failed {
                    reason: error.reason(),
                }
            }
        };
        self.state.send_replace(end);
    }

    async fn host(&mut self, mode: LinkMode) -> Result<String> {
        let timing = self.engine.0.deps.timing;
        let deadline = Instant::now() + timing.link_lifetime;
        let mut invitations = Invitations {
            mode,
            open: VecDeque::new(),
        };
        let mut replaced = false;
        while Instant::now() < deadline {
            if invitations.is_stale(timing.link_rotation) {
                self.invite(&mut invitations, replaced).await?;
            }
            match self.poll(&mut invitations).await? {
                Found::Nothing => {}
                Found::Contested => {
                    // Quelqu'un d'autre a vu l'invitation : elle ne sert plus
                    replaced = true;
                    invitations.open.clear();
                    continue;
                }
                Found::Request(id, candidate) => {
                    if let Some(name) = self.decide(id, &candidate).await? {
                        return Ok(name);
                    }
                    replaced = true;
                    invitations.open.clear();
                    continue;
                }
            }
            tokio::time::sleep(timing.link_poll).await;
        }
        Err(Error::LinkEnded(LinkEnd::Expired))
    }

    async fn invite(&self, invitations: &mut Invitations, replaced: bool) -> Result<()> {
        let timing = &self.engine.0.deps.timing;
        let lifetime = match invitations.mode {
            LinkMode::Qr => timing.link_rotation * 2,
            LinkMode::Copy => timing.link_lifetime,
        };
        let secret = PairingSecret::generate()?;
        let pairing = NewPairing {
            id: secret.id(),
            token_hash: secret.token()?.hash(),
            ttl: lifetime.as_secs().max(1),
        };
        self.access.client.add_pairing(&pairing).await?;
        let uri = secret.to_uri(self.access.client.server());
        let shown = LinkState::Waiting {
            qr_svg: qr_svg(&uri)?,
            uri: uri.as_str().to_owned(),
            replaced,
        };
        invitations.open.push_back((secret, Instant::now()));
        if invitations.open.len() > 2 {
            invitations.open.pop_front();
        }
        self.state.send_replace(shown);
        Ok(())
    }

    /// Cherche une demande sur chaque invitation encore valable.
    async fn poll(&self, invitations: &mut Invitations) -> Result<Found> {
        let mut expired = Vec::new();
        for (secret, _) in &invitations.open {
            let status = match self.access.client.pairing(secret.id()).await {
                Ok(status) => status,
                Err(Error::Refused {
                    code: ErrorCode::NotFound,
                    ..
                }) => {
                    expired.push(secret.id());
                    continue;
                }
                // Une coupure ne ferme pas la fenêtre de liaison
                Err(error) if error.is_transient() => continue,
                Err(error) => return Err(error),
            };
            match (status.state, status.request) {
                (PairingState::Requested, Some(request)) => {
                    return Ok(match secret.open_request(&request) {
                        Ok(candidate) => Found::Request(secret.id(), candidate),
                        Err(_) => Found::Contested,
                    });
                }
                (PairingState::Contested, _) => return Ok(Found::Contested),
                _ => {}
            }
        }
        invitations
            .open
            .retain(|(secret, _)| !expired.contains(&secret.id()));
        Ok(Found::Nothing)
    }

    /// Montre l'appareil à l'utilisateur et applique sa réponse. Rend le nom de l'appareil
    /// autorisé, `None` si un autre s'est présenté entre-temps.
    async fn decide(
        &mut self,
        id: PairingId,
        candidate: &PairingCandidate,
    ) -> Result<Option<String>> {
        let name = candidate.name().as_str().to_owned();
        // Une réponse donnée à une demande précédente ne vaut pas pour celle-ci
        while self.decisions.try_recv().is_ok() {}
        self.state.send_replace(LinkState::Requested {
            name: name.clone(),
            code: candidate.code()?.to_string(),
        });
        let poll = self.engine.0.deps.timing.link_poll;
        loop {
            tokio::select! {
                decision = self.decisions.recv() => {
                    let accept = decision.unwrap_or(false);
                    return self.answer(id, candidate, accept).await.map(|()| Some(name));
                }
                () = tokio::time::sleep(poll) => {
                    if self.was_contested(id).await? {
                        return Ok(None);
                    }
                }
            }
        }
    }

    async fn was_contested(&self, id: PairingId) -> Result<bool> {
        match self.access.client.pairing(id).await {
            Ok(status) => Ok(status.state == PairingState::Contested),
            Err(Error::Refused {
                code: ErrorCode::NotFound,
                ..
            }) => Err(Error::LinkEnded(LinkEnd::Expired)),
            Err(error) if error.is_transient() => Ok(false),
            Err(error) => Err(error),
        }
    }

    async fn answer(
        &self,
        id: PairingId,
        candidate: &PairingCandidate,
        accept: bool,
    ) -> Result<()> {
        let client = &self.access.client;
        if !accept {
            let refusal = PairingAnswer {
                accept,
                answer: None,
            };
            client.answer_pairing(id, &refusal).await?;
            return Err(Error::LinkEnded(LinkEnd::Refused));
        }
        // L'accès n'est créé qu'une fois la demande toujours seule
        if self.was_contested(id).await? {
            return Err(Error::LinkEnded(LinkEnd::Contested));
        }
        let config = PairingConfig {
            token: register(client, &self.access.recovery, candidate.name()).await?,
            recovery: self.access.recovery.clone(),
            profile: self
                .engine
                .0
                .deps
                .profiles
                .name(&self.profile)
                .ok()
                .flatten(),
        };
        let answer = PairingAnswer {
            accept,
            answer: Some(candidate.seal_answer(&config)?),
        };
        let sent = client.answer_pairing(id, &answer).await;
        if sent.is_err() {
            // La configuration n'est pas partie : ce jeton ne servira à personne
            super::account::revoke_self(&client.with_token(config.token)).await;
        }
        sent
    }
}

/// Ce qu'a donné la lecture des invitations.
enum Found {
    Nothing,
    Contested,
    Request(PairingId, PairingCandidate),
}

impl Invitations {
    fn is_stale(&self, rotation: Duration) -> bool {
        match (self.open.back(), self.mode) {
            (None, _) => true,
            (Some((_, shown)), LinkMode::Qr) => shown.elapsed() >= rotation,
            (Some(_), LinkMode::Copy) => false,
        }
    }
}

fn qr_svg(text: &str) -> Result<String> {
    let code = QrCode::new(text.as_bytes()).map_err(|_| Error::LinkEnded(LinkEnd::Expired))?;
    Ok(code
        .render::<svg::Color<'_>>()
        .min_dimensions(SVG_MIN_SIZE, SVG_MIN_SIZE)
        .build())
}
