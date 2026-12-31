//! De bout en bout, sur de vraies bases et le serveur de test : un PC lié en LAN suit le profil
//! dans le cloud, une fois l'accès accordé.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use adapter_cloud::engine::{CloudTiming, ConnectRequest};
use app::AppResult;
use app::ports::cloud::{CloudApplied, CloudStore};
use app::ports::secrets::{Secret, SecretName, SecretStore};
use app::ports::{FolderStore, NoteStore};
use cloud_test_server::{Config, TestServer};
use domain::cloud::cloud_folder_uuid;
use domain::note::NewNote;
use domain::profile::ProfileId;
use domain::sync::DeviceName;
use platform::sync::lock;

use super::{CloudNotifier, CloudSetup, CloudState};
use crate::sync::tests::end_to_end::link_by_code;
use crate::sync::tests::installation::{Installation, eventually};

#[derive(Default)]
struct MemorySecrets(Mutex<HashMap<SecretName, Secret>>);

impl SecretStore for MemorySecrets {
    fn read(&self, name: &SecretName) -> AppResult<Option<Secret>> {
        Ok(lock(&self.0).get(name).cloned())
    }
    fn write(&self, name: &SecretName, secret: &Secret) -> AppResult<()> {
        lock(&self.0).insert(name.clone(), secret.clone());
        Ok(())
    }
    fn delete(&self, name: &SecretName) -> AppResult<()> {
        lock(&self.0).remove(name);
        Ok(())
    }
}

/// Les accès reçus : de qui, et la cause d'un échec.
#[derive(Default)]
struct Adoptions(Mutex<Vec<(String, Option<&'static str>)>>);

impl CloudNotifier for Adoptions {
    fn changed(&self, _: &ProfileId) {}
    fn applied(&self, _: &ProfileId, _: &CloudApplied) {}
    fn adopted(&self, _: &ProfileId, from: &DeviceName, reason: Option<&'static str>) {
        lock(&self.0).push((from.as_str().to_owned(), reason));
    }
}

struct Pc {
    install: Installation,
    cloud: CloudState,
    adoptions: Arc<Adoptions>,
}

impl Pc {
    fn new(name: &str) -> Self {
        let install = Installation::new(name);
        let adoptions = Arc::new(Adoptions::default());
        let tick = Duration::from_millis(40);
        let setup = CloudSetup {
            secrets: Arc::new(MemorySecrets::default()),
            notifier: Arc::clone(&adoptions) as _,
            runtime: tokio::runtime::Handle::current(),
            timing: CloudTiming {
                debounce: tick,
                active: tick * 3,
                idle: tick * 3,
                retry_min: tick,
                retry_max: tick * 4,
                ..CloudTiming::default()
            },
        };
        let cloud = CloudState::new(setup, &install.sync);
        Self {
            install,
            cloud,
            adoptions,
        }
    }

    async fn connect(&self, server: &TestServer, profile: &ProfileId) {
        let request = ConnectRequest {
            profile: profile.clone(),
            server: server.address().unwrap(),
            token: server.setup_tokens()[0].clone(),
            recovery: None,
            device_name: DeviceName::parse("PC-Bureau").unwrap(),
        };
        self.cloud.engine.connect(request).await.unwrap();
        self.cloud.joined(profile);
    }

    fn is_joined(&self, profile: &ProfileId) -> bool {
        let store = self.install.sync.profiles.store_of(profile).unwrap();
        store.cloud_vault().unwrap().is_some()
    }

    /// Écrit une note dans le dossier Cloud.
    fn write_cloud_note(&self, profile: &ProfileId, content: &str) {
        let store = self.install.sync.profiles.store_of(profile).unwrap();
        let folders = FolderStore::all(store.as_ref()).unwrap();
        let cloud = folders
            .iter()
            .find(|folder| folder.uuid == cloud_folder_uuid())
            .unwrap();
        let note = NewNote {
            content: content.to_owned(),
            folder_id: Some(cloud.id),
            title: String::new(),
            tags: Vec::new(),
        };
        NoteStore::insert(store.as_ref(), &note).unwrap();
    }

    /// Le dossier de la note est le dossier Cloud.
    fn has_cloud_note(&self, profile: &ProfileId, content: &str) -> bool {
        let store = self.install.sync.profiles.store_of(profile).unwrap();
        let folders = FolderStore::all(store.as_ref()).unwrap();
        let notes = NoteStore::all(store.as_ref()).unwrap();
        notes.iter().any(|note| {
            note.content == content
                && folders
                    .iter()
                    .any(|folder| Some(folder.id) == note.folder_id && folder.cloud)
        })
    }
}

/// Deux PC partagent le profil par défaut de A en LAN ; A le branche sur le cloud, B demande.
async fn requested(server: &TestServer) -> (Pc, Pc, ProfileId, ProfileId) {
    let (a, b) = (Pc::new("PC-Bureau"), Pc::new("PC-Portable"));
    let profile = ProfileId::default_profile();
    a.install.activate(&profile);
    // Comme dans l'application, B a un profil ouvert : il choisit où recevoir celui de A
    b.install.activate(&profile);
    let clone = link_by_code(&a.install, &profile, &b.install).await;
    a.connect(server, &profile).await;
    eventually("demande de B", || a.cloud.requests(&profile).len() == 1).await;
    assert_eq!(a.cloud.requests(&profile)[0].name.as_str(), "PC-Portable");
    assert!(!b.is_joined(&clone), "rien avant l'accord");
    (a, b, profile, clone)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_lan_device_follows_the_profile_into_the_cloud() {
    let server = TestServer::start(0, Config::default()).await.unwrap();
    let (a, b, profile, clone) = requested(&server).await;
    let device = b.install.sync.device_key();
    a.cloud.answer(&profile, device, true).await.unwrap();
    eventually("B branché", || b.is_joined(&clone)).await;
    eventually("B prévenu", || {
        *lock(&b.adoptions.0) == [("PC-Bureau".to_owned(), None)]
    })
    .await;

    // Le LAN coupé, les notes cloud passent par le serveur
    a.install.sync.shutdown().await;
    a.write_cloud_note(&profile, "par le cloud");
    eventually("note reçue", || b.has_cloud_note(&clone, "par le cloud")).await;
    assert_eq!(a.cloud.engine.devices(&profile).await.unwrap().len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refused_lan_device_keeps_the_notes_by_the_lan() {
    let server = TestServer::start(0, Config::default()).await.unwrap();
    let (a, b, profile, clone) = requested(&server).await;
    let device = b.install.sync.device_key();
    a.cloud.answer(&profile, device, false).await.unwrap();
    assert!(a.cloud.requests(&profile).is_empty());

    a.write_cloud_note(&profile, "par le LAN");
    eventually("note reçue", || {
        b.install
            .contents(&clone)
            .contains(&"par le LAN".to_owned())
    })
    .await;
    // Une nouvelle annonce ne repose pas la question
    a.cloud.joined(&profile);
    a.write_cloud_note(&profile, "encore");
    eventually("seconde note", || {
        b.install.contents(&clone).contains(&"encore".to_owned())
    })
    .await;
    assert!(a.cloud.requests(&profile).is_empty());
    assert!(!b.is_joined(&clone));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_access_that_cannot_be_delivered_is_withdrawn() {
    let server = TestServer::start(0, Config::default()).await.unwrap();
    let (a, b, profile, _) = requested(&server).await;
    let device = b.install.sync.device_key();
    b.install.sync.shutdown().await;
    eventually("B déconnecté", || {
        a.install.sync.engine.connected_devices().is_empty()
    })
    .await;

    let refused = a.cloud.answer(&profile, device, true).await.unwrap_err();
    assert_eq!(refused.message, super::DEVICE_GONE);
    assert_eq!(a.cloud.engine.devices(&profile).await.unwrap().len(), 1);
}
