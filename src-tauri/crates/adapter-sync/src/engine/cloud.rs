//! Passage du LAN au cloud, côté moteur.

use std::sync::Arc;

use app::ports::cloud::{CloudAccess, CloudGate};
use domain::sync::DeviceKey;
use tokio::sync::oneshot;

use super::shared::Sent;
use super::{Command, Engine};
use crate::stores::ProfileKey;

impl<P: ProfileKey> Engine<P> {
    /// Branche le cloud de l'application, avant le démarrage. Sans lui, ce moteur n'annonce pas
    /// qu'il comprend le passage au cloud.
    pub fn set_cloud_gate(&self, gate: Arc<dyn CloudGate<Profile = P>>) {
        self.shared.set_cloud(gate);
    }

    /// Un profil vient d'être branché sur le cloud : les appareils connectés qui le partagent en
    /// sont prévenus, les autres le seront à leur connexion.
    pub fn cloud_changed(&self) {
        self.shared.command_all(&Command::OfferClouds);
    }

    /// Envoie à `device` l'accès au cloud du profil ; `false` s'il n'est plus connecté.
    pub async fn send_cloud_access(
        &self,
        profile: P,
        device: &DeviceKey,
        access: CloudAccess,
    ) -> bool {
        let (sender, sent) = oneshot::channel();
        let command = Command::CloudAccess {
            profile,
            access,
            sent: Sent::new(sender),
        };
        self.shared.command(device, command) && sent.await.unwrap_or(false)
    }
}
