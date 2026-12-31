//! Synchronisation cloud de l'application : le moteur `adapter-cloud`, branché sur les bases des
//! profils, le coffre du système et la synchronisation LAN, qui donne le cloud d'un profil aux
//! appareils déjà liés.

mod dto;
mod gate;
mod lifecycle;
mod notifier;
#[cfg(test)]
mod tests;

pub use dto::{device_dto, join_dto, link_dto, status_dto};
pub use lifecycle::{
    forward_join, forward_link, on_profile_deleted, on_settings_changed, shutdown, start,
};
pub use notifier::WindowCloudNotifier;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use adapter_cloud::engine::{
    CloudDeps, CloudEngine, CloudEvents, CloudProfiles, CloudStatus, CloudTiming,
};
use adapter_secrets::{FallbackSecrets, FileSecrets, SystemSecrets};
use adapter_sync::Engine;
use app::AppResult;
use app::ports::cloud::{CloudApplied, CloudStore};
use app::ports::secrets::SecretStore;
use domain::profile::ProfileId;
use domain::sync::{DeviceKey, DeviceName};
use platform::sync::lock;
use presentation::{IpcError, IpcResult};
use tokio::runtime::Handle;

use self::gate::LanGate;
use crate::sync::{DesktopSyncProfiles, SyncState};

/// Nom de l'application dans le coffre du système.
const SECRETS_SERVICE: &str = "Daftr";
/// Dossier des secrets quand le coffre du système est indisponible.
const SECRETS_FOLDER: &str = "secrets";
/// L'appareil du réseau local s'est déconnecté avant de recevoir son accès.
const DEVICE_GONE: &str = "device_gone";

/// Ce que le cloud annonce à l'interface.
pub trait CloudNotifier: Send + Sync {
    /// L'état, le serveur ou les demandes d'un profil ont changé.
    fn changed(&self, profile: &ProfileId);
    /// Des notes ou des dossiers d'un profil ont changé.
    fn applied(&self, profile: &ProfileId, applied: &CloudApplied);
    /// `from` a donné accès au cloud du profil ; `reason` : cause d'un échec.
    fn adopted(&self, profile: &ProfileId, from: &DeviceName, reason: Option<&'static str>);
}

/// Un appareil du réseau local qui attend la réponse de l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanRequest {
    /// Le profil partagé.
    pub profile: ProfileId,
    /// L'appareil.
    pub device: DeviceKey,
    /// Son nom.
    pub name: DeviceName,
}

/// Le coffre du système, ou des fichiers réservés à l'utilisateur s'il est indisponible.
pub fn system_secrets(root: &Path) -> Arc<dyn SecretStore> {
    Arc::new(FallbackSecrets::new(
        SystemSecrets::new(SECRETS_SERVICE),
        FileSecrets::new(root.join(SECRETS_FOLDER)),
    ))
}

/// Ce qu'il faut pour assembler le cloud d'une installation.
pub struct CloudSetup {
    /// Jetons et clés.
    pub secrets: Arc<dyn SecretStore>,
    /// Interface.
    pub notifier: Arc<dyn CloudNotifier>,
    /// Runtime de l'application.
    pub runtime: Handle,
    /// Rythme des échanges.
    pub timing: CloudTiming,
}

/// Le cloud de l'installation.
pub struct CloudState {
    /// Le moteur.
    pub engine: CloudEngine,
    lan: Engine<ProfileId>,
    notifier: Arc<dyn CloudNotifier>,
    requests: Arc<Mutex<Vec<LanRequest>>>,
    /// Numéro de la dernière liaison suivie : une ancienne n'envoie plus rien à l'interface.
    watched: AtomicU64,
}

impl CloudState {
    /// Assemble le moteur, arrêté, et le branche sur la synchronisation LAN `sync`.
    pub fn new(setup: CloudSetup, sync: &SyncState) -> Self {
        let engine = CloudEngine::new(CloudDeps {
            profiles: Arc::clone(&sync.profiles) as _,
            secrets: setup.secrets,
            events: Arc::new(Relay {
                notifier: Arc::clone(&setup.notifier),
                lan: sync.engine.clone(),
            }),
            runtime: setup.runtime.clone(),
            timing: setup.timing,
        });
        let requests = Arc::default();
        sync.engine.set_cloud_gate(Arc::new(LanGate {
            engine: engine.clone(),
            profiles: Arc::clone(&sync.profiles),
            notifier: Arc::clone(&setup.notifier),
            requests: Arc::clone(&requests),
            runtime: setup.runtime,
        }));
        let sending = engine.clone();
        sync.profiles
            .add_change_hook(Arc::new(move |profile| sending.local_change(profile)));
        Self {
            engine,
            lan: sync.engine.clone(),
            notifier: setup.notifier,
            requests,
            watched: AtomicU64::new(0),
        }
    }

    /// Les appareils du réseau local en attente d'une réponse pour ce profil.
    pub fn requests(&self, profile: &ProfileId) -> Vec<LanRequest> {
        lock(&self.requests)
            .iter()
            .filter(|request| request.profile == *profile)
            .cloned()
            .collect()
    }

    /// Un profil vient d'être branché : ses appareils du réseau local peuvent le suivre.
    pub fn joined(&self, profile: &ProfileId) {
        self.lan.cloud_changed();
        self.notifier.changed(profile);
    }

    /// Réponse de l'utilisateur à un appareil du réseau local. Elle n'est retenue que si elle a
    /// pu lui parvenir : sinon, il redemandera.
    pub async fn answer(
        &self,
        profile: &ProfileId,
        device: DeviceKey,
        accept: bool,
    ) -> IpcResult<()> {
        let Some(request) = self.take_request(profile, &device) else {
            return Err(IpcError::sync(DEVICE_GONE));
        };
        self.notifier.changed(profile);
        if accept {
            let access = self.engine.grant(profile, &request.name).await;
            let access = access.map_err(cloud_error)?;
            let sent = self
                .lan
                .send_cloud_access(profile.clone(), &device, access.clone());
            if !sent.await {
                self.engine.withdraw(&access).await.map_err(cloud_error)?;
                return Err(IpcError::sync(DEVICE_GONE));
            }
        }
        self.engine
            .remember_peer(profile, &device)
            .await
            .map_err(cloud_error)
    }

    /// Débranche le profil ; `erase` efface aussi le serveur.
    pub async fn disconnect(&self, profile: &ProfileId, erase: bool) -> IpcResult<()> {
        self.engine
            .disconnect(profile, erase)
            .await
            .map_err(cloud_error)?;
        self.forget_requests(profile);
        self.notifier.changed(profile);
        Ok(())
    }

    fn forget_requests(&self, profile: &ProfileId) {
        lock(&self.requests).retain(|request| request.profile != *profile);
    }

    fn take_request(&self, profile: &ProfileId, device: &DeviceKey) -> Option<LanRequest> {
        let mut requests = lock(&self.requests);
        let index = requests
            .iter()
            .position(|request| request.profile == *profile && request.device == *device)?;
        Some(requests.remove(index))
    }

    fn watch(&self) -> u64 {
        self.watched.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn is_watched(&self, number: u64) -> bool {
        self.watched.load(Ordering::Relaxed) == number
    }
}

/// L'erreur du moteur pour le renderer : une clé stable qu'il traduit.
pub fn cloud_error(error: adapter_cloud::Error) -> IpcError {
    tracing::warn!(%error, "cloud en échec");
    IpcError::sync(error.reason())
}

/// Événements du moteur : vers l'interface, et vers les appareils du réseau local, qui
/// reçoivent aussi ce qui arrive du cloud.
struct Relay {
    notifier: Arc<dyn CloudNotifier>,
    lan: Engine<ProfileId>,
}

impl CloudEvents for Relay {
    fn status(&self, profile: &ProfileId, _: Option<&CloudStatus>) {
        self.notifier.changed(profile);
    }

    fn applied(&self, profile: &ProfileId, applied: &CloudApplied) {
        self.lan.local_change(profile);
        self.notifier.applied(profile, applied);
    }
}

impl CloudProfiles for DesktopSyncProfiles {
    fn store(&self, profile: &ProfileId) -> AppResult<Arc<dyn CloudStore>> {
        Ok(self.store_of(profile)?)
    }

    fn joined(&self) -> AppResult<Vec<ProfileId>> {
        self.cloud_profiles()
    }

    fn name(&self, profile: &ProfileId) -> AppResult<Option<String>> {
        self.profile_name(profile)
    }
}
