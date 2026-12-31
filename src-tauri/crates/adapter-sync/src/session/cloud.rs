//! Passage du LAN au cloud dans la session (voir `wire::cloud`).

use std::sync::Arc;

use app::AppResult;
use app::ports::cloud::{CloudAccess, CloudGate};
use domain::sync::SpaceId;

use super::Session;
use crate::error::{Error, Result};
use crate::stores::ProfileKey;
use crate::wire::{CloudAccessEntry, FEATURE_CLOUD, Message};

impl<P: ProfileKey> Session<P> {
    /// Propose le cloud des profils communs qui en ont un, une fois par session.
    pub(super) async fn offer_clouds(&mut self) -> Result<()> {
        if self.remote_features & FEATURE_CLOUD == 0 {
            return Ok(());
        }
        for space in self.common() {
            let Some(profile) = self.common_profile(&space) else {
                continue;
            };
            let device = self.remote;
            if self.clouds_offered.contains(&space)
                || !self.ask(move |gate| gate.offers(&profile, &device)).await?
            {
                continue;
            }
            self.clouds_offered.insert(space);
            let offer = Message::CloudOffer {
                space: *space.as_bytes(),
            };
            self.send(&offer).await?;
        }
        Ok(())
    }

    /// L'appareil distant a un cloud pour ce profil : on dit si on n'en a pas.
    pub(super) async fn on_cloud_offer(&mut self, space: [u8; 32]) -> Result<()> {
        let space_id = SpaceId::from_bytes(space);
        let Some(profile) = self.common_profile(&space_id) else {
            return Ok(());
        };
        if self.ask(move |gate| gate.wants(&profile)).await? {
            self.clouds_wanted.insert(space_id);
            self.send(&Message::CloudWanted { space }).await?;
        }
        Ok(())
    }

    /// L'appareil distant voudrait le cloud qu'on lui a proposé : l'utilisateur décide.
    pub(super) fn on_cloud_wanted(&self, space: [u8; 32]) {
        let space = SpaceId::from_bytes(space);
        if !self.clouds_offered.contains(&space) {
            return;
        }
        if let (Some(gate), Some(profile), Some(name)) = (
            self.shared.cloud(),
            self.common_profile(&space),
            &self.remote_name,
        ) {
            gate.requested(&profile, &self.remote, name);
        }
    }

    /// Accès reçu : ignoré s'il n'a pas été demandé dans cette session.
    pub(super) fn on_cloud_access(&mut self, entry: CloudAccessEntry) -> Result<()> {
        let space = SpaceId::from_bytes(entry.space);
        if !self.clouds_wanted.remove(&space) {
            return Ok(());
        }
        let access = entry.open()?;
        if let (Some(gate), Some(profile), Some(name)) = (
            self.shared.cloud(),
            self.common_profile(&space),
            &self.remote_name,
        ) {
            gate.received(&profile, name, access);
        }
        Ok(())
    }

    /// L'utilisateur a accepté : l'accès part. `false` si le profil n'est plus commun.
    pub(super) async fn send_cloud_access(
        &mut self,
        profile: &P,
        access: &CloudAccess,
    ) -> Result<bool> {
        let Some(space) = self.common_space_of(profile) else {
            return Ok(false);
        };
        let entry = CloudAccessEntry::new(*space.as_bytes(), access);
        self.send(&Message::CloudAccess(entry)).await?;
        Ok(true)
    }

    /// Interroge le cloud hors du thread asynchrone ; `false` sans cloud.
    async fn ask(
        &self,
        question: impl FnOnce(&dyn CloudGate<Profile = P>) -> AppResult<bool> + Send + 'static,
    ) -> Result<bool> {
        let Some(gate) = self.shared.cloud() else {
            return Ok(false);
        };
        let gate = Arc::clone(gate);
        let joined = tokio::task::spawn_blocking(move || question(gate.as_ref())).await;
        Ok(joined.map_err(|_| Error::Stopped)??)
    }
}
