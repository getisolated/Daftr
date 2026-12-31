//! Ce que la synchronisation LAN demande au cloud (port [`CloudGate`]).

use std::sync::{Arc, Mutex};

use adapter_cloud::engine::CloudEngine;
use app::AppResult;
use app::ports::cloud::{CloudAccess, CloudGate, CloudStore};
use domain::profile::ProfileId;
use domain::sync::{DeviceKey, DeviceName};
use platform::sync::lock;
use tokio::runtime::Handle;

use super::{CloudNotifier, LanRequest};
use crate::sync::DesktopSyncProfiles;

pub(super) struct LanGate {
    pub(super) engine: CloudEngine,
    pub(super) profiles: Arc<DesktopSyncProfiles>,
    pub(super) notifier: Arc<dyn CloudNotifier>,
    pub(super) requests: Arc<Mutex<Vec<LanRequest>>>,
    pub(super) runtime: Handle,
}

impl CloudGate for LanGate {
    type Profile = ProfileId;

    fn offers(&self, profile: &ProfileId, device: &DeviceKey) -> AppResult<bool> {
        let store = self.profiles.store_of(profile)?;
        Ok(store.cloud_vault()?.is_some() && !store.cloud_peer_answered(device)?)
    }

    fn wants(&self, profile: &ProfileId) -> AppResult<bool> {
        Ok(self.profiles.store_of(profile)?.cloud_vault()?.is_none())
    }

    fn requested(&self, profile: &ProfileId, device: &DeviceKey, name: &DeviceName) {
        let request = LanRequest {
            profile: profile.clone(),
            device: *device,
            name: name.clone(),
        };
        {
            let mut requests = lock(&self.requests);
            // Le même appareil redemande à chaque connexion
            requests.retain(|known| known.profile != *profile || known.device != *device);
            requests.push(request);
        }
        self.notifier.changed(profile);
    }

    fn received(&self, profile: &ProfileId, from: &DeviceName, access: CloudAccess) {
        let (engine, notifier) = (self.engine.clone(), Arc::clone(&self.notifier));
        let (profile, from) = (profile.clone(), from.clone());
        self.runtime.spawn(async move {
            let failure = engine.adopt(&profile, &access).await.err();
            if let Some(error) = &failure {
                tracing::warn!(%error, "cloud reçu par le réseau local non branché");
            }
            notifier.adopted(&profile, &from, failure.map(|error| error.reason()));
            notifier.changed(&profile);
        });
    }
}
