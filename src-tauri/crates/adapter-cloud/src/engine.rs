//! Synchronisation cloud d'une installation : une tâche par profil branché, la connexion d'un
//! profil, la liaison d'un appareil. Sans profil branché, aucune tâche et aucune connexion.
//!
//! L'application hôte fournit les bases, les secrets et l'interface, et signale ce qui change
//! le rythme : fenêtre active, pause, modification locale.

mod account;
mod flow;
mod grant;
mod join;
mod link;
mod status;
mod timing;
mod worker;

pub use account::{CloudDevice, ConnectRequest};
pub use join::{JoinRequest, JoinState};
pub use link::{LinkMode, LinkState};
pub use status::{CloudState, CloudStatus};
pub use timing::CloudTiming;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use app::AppResult;
use app::ports::cloud::{CloudApplied, CloudStore};
use app::ports::secrets::SecretStore;
use domain::profile::ProfileId;
use platform::sync::lock;
use tokio::runtime::Handle;

use flow::Flow;
use worker::Worker;

/// Accès aux bases des profils.
pub trait CloudProfiles: Send + Sync {
    /// La base du profil : celle déjà ouverte si le profil est actif.
    fn store(&self, profile: &ProfileId) -> AppResult<Arc<dyn CloudStore>>;
    /// Les profils branchés sur un serveur, lus sans ouvrir les bases.
    fn joined(&self) -> AppResult<Vec<ProfileId>>;
    /// Nom du profil, `None` sans nom.
    fn name(&self, profile: &ProfileId) -> AppResult<Option<String>>;
}

/// Destinataire des événements du cloud.
pub trait CloudEvents: Send + Sync {
    /// L'état d'un profil a changé, `None` quand il n'a plus de cloud.
    fn status(&self, profile: &ProfileId, status: Option<&CloudStatus>);
    /// Des notes ou des dossiers ont changé dans un profil.
    fn applied(&self, profile: &ProfileId, applied: &CloudApplied);
}

/// Ce dont le moteur a besoin.
pub struct CloudDeps {
    /// Bases des profils.
    pub profiles: Arc<dyn CloudProfiles>,
    /// Jetons et clés de récupération.
    pub secrets: Arc<dyn SecretStore>,
    /// Interface.
    pub events: Arc<dyn CloudEvents>,
    /// Runtime de l'application.
    pub runtime: Handle,
    /// Rythme.
    pub timing: CloudTiming,
}

/// Le moteur cloud. Se clone sans rien dupliquer.
#[derive(Clone)]
pub struct CloudEngine(Arc<Inner>);

struct Inner {
    deps: CloudDeps,
    workers: Mutex<HashMap<ProfileId, Arc<Worker>>>,
    /// Liaison affichée sur cet appareil.
    link: Mutex<Option<Flow<LinkState>>>,
    /// Liaison demandée par cet appareil.
    join: Mutex<Option<Flow<JoinState>>>,
    focused: AtomicBool,
    paused: AtomicBool,
}

impl CloudEngine {
    /// Un moteur arrêté.
    pub fn new(deps: CloudDeps) -> Self {
        Self(Arc::new(Inner {
            deps,
            workers: Mutex::new(HashMap::new()),
            link: Mutex::new(None),
            join: Mutex::new(None),
            focused: AtomicBool::new(false),
            paused: AtomicBool::new(false),
        }))
    }

    /// Démarre la synchronisation des profils branchés.
    pub async fn start(&self) -> crate::Result<()> {
        let profiles = Arc::clone(&self.0.deps.profiles);
        let joined = tokio::task::spawn_blocking(move || profiles.joined())
            .await
            .map_err(|error| crate::Error::Storage(app::AppError::storage(error)))?
            .map_err(crate::Error::Storage)?;
        for profile in joined {
            self.start_worker(&profile);
        }
        Ok(())
    }

    /// Arrête tout. Ce qui n'est pas envoyé le sera au prochain démarrage.
    pub fn shutdown(&self) {
        self.stop_link();
        self.stop_join();
        for (_, worker) in lock(&self.0.workers).drain() {
            worker.stop();
        }
    }

    /// Une base du profil a été modifiée ici : envoi dans quelques secondes.
    pub fn local_change(&self, profile: &ProfileId) {
        if let Some(worker) = lock(&self.0.workers).get(profile) {
            worker.changed();
        }
    }

    /// La fenêtre devient active (réception aussitôt, puis rythme rapide) ou passe en
    /// arrière-plan (rythme lent).
    pub fn set_focused(&self, focused: bool) {
        let before = self.0.focused.swap(focused, Ordering::Relaxed);
        if focused && !before {
            self.wake_all();
        }
    }

    /// Suspend ou reprend tous les échanges.
    pub fn set_paused(&self, paused: bool) {
        let before = self.0.paused.swap(paused, Ordering::Relaxed);
        if paused != before {
            self.wake_all();
        }
    }

    /// « Synchroniser maintenant », même après une erreur.
    pub fn sync_now(&self) {
        self.wake_all();
    }

    /// État d'un profil, `None` sans cloud.
    pub fn status(&self, profile: &ProfileId) -> Option<CloudStatus> {
        lock(&self.0.workers).get(profile).map(|w| w.status())
    }

    fn wake_all(&self) {
        for worker in lock(&self.0.workers).values() {
            worker.wake();
        }
    }

    /// (Re)démarre la tâche du profil.
    fn start_worker(&self, profile: &ProfileId) {
        let worker = Worker::start(self, profile);
        let former = lock(&self.0.workers).insert(profile.clone(), worker);
        if let Some(former) = former {
            former.stop();
        }
    }

    fn stop_worker(&self, profile: &ProfileId) {
        let worker = lock(&self.0.workers).remove(profile);
        if let Some(worker) = worker {
            worker.stop();
            self.0.deps.events.status(profile, None);
        }
    }

    fn is_focused(&self) -> bool {
        self.0.focused.load(Ordering::Relaxed)
    }

    fn is_paused(&self) -> bool {
        self.0.paused.load(Ordering::Relaxed)
    }
}
