//! Un appareil : sa base, sa session cloud et les gestes de l'utilisateur.

use std::collections::BTreeSet;
use std::sync::Arc;

use adapter_cloud::crypto::RecoveryKey;
use adapter_cloud::{CloudClient, CloudReport, CloudSession};
use adapter_sqlite::SqliteStore;
use app::ports::cloud::CloudStore;
use app::ports::sync::{RemoteSnapshot, RemoteUpdate, SyncStore};
use app::ports::{FolderStore, NoteStore};
use app::sync::StateVector;
use cloud_test_server::{Config, TestServer};
use domain::cloud::cloud_folder_uuid;
use domain::note::{NewNote, Note, NoteChanges, extract_title};
use domain::sync::{DeviceKey, DeviceName, DocId};

pub struct Device {
    pub store: Arc<SqliteStore>,
    pub cloud: Arc<dyn CloudStore>,
    pub session: Option<CloudSession>,
}

pub async fn server(config: Config) -> TestServer {
    let config = Config {
        record: true,
        ..config
    };
    TestServer::start(0, config).await.unwrap()
}

pub fn client(server: &TestServer) -> CloudClient {
    let token = server.setup_tokens()[0].clone();
    CloudClient::new(server.address().unwrap(), Some(token)).unwrap()
}

/// `count` appareils liés au même profil cloud, sans réseau local.
pub async fn linked(server: &TestServer, count: u8) -> Vec<Device> {
    let recovery = RecoveryKey::generate().unwrap();
    let mut devices = Vec::new();
    for seed in 1..=count {
        let mut device = Device::new(seed);
        device.link(server, &recovery).await;
        devices.push(device);
    }
    devices
}

impl Device {
    pub fn new(seed: u8) -> Self {
        let store = SqliteStore::open_in_memory()
            .unwrap()
            .with_device(DeviceKey::from_bytes([seed; 32]));
        FolderStore::ensure_default(&store, "Inbox").unwrap();
        let store = Arc::new(store);
        Self {
            cloud: Arc::clone(&store) as Arc<dyn CloudStore>,
            store,
            session: None,
        }
    }

    pub async fn link(&mut self, server: &TestServer, recovery: &RecoveryKey) {
        let session = CloudSession::activate(client(server), recovery.clone(), &self.cloud).await;
        self.session = Some(session.unwrap());
    }

    pub async fn try_sync(&mut self) -> (adapter_cloud::Result<()>, CloudReport) {
        let mut report = CloudReport::default();
        let session = self.session.as_mut().unwrap();
        let result = session.sync(&self.cloud, &mut report).await;
        (result, report)
    }

    pub async fn sync(&mut self) -> CloudReport {
        let (result, report) = self.try_sync().await;
        result.unwrap();
        report
    }

    pub fn cloud_root(&self) -> i64 {
        let folders = FolderStore::all(self.store.as_ref()).unwrap();
        let root = folders.iter().find(|f| f.uuid == cloud_folder_uuid());
        root.unwrap().id
    }

    pub fn folder(&self, name: &str, parent: Option<i64>) -> i64 {
        FolderStore::insert(self.store.as_ref(), name, parent)
            .unwrap()
            .id
    }

    pub fn folder_named(&self, name: &str) -> Option<i64> {
        let folders = FolderStore::all(self.store.as_ref()).unwrap();
        folders.iter().find(|f| f.name == name).map(|f| f.id)
    }

    pub fn add(&self, content: &str, folder: Option<i64>) -> i64 {
        let note = NewNote {
            title: extract_title(content),
            content: content.to_owned(),
            tags: vec!["étiquette".to_owned()],
            folder_id: folder,
        };
        NoteStore::insert(self.store.as_ref(), &note).unwrap().id
    }

    pub fn edit(&self, id: i64, content: &str) {
        let changes = NoteChanges {
            content: Some(content.to_owned()),
            title: Some(extract_title(content)),
            ..NoteChanges::default()
        };
        NoteStore::update(self.store.as_ref(), id, &changes).unwrap();
    }

    pub fn move_to(&self, note: i64, folder: Option<i64>) {
        NoteStore::set_folder(self.store.as_ref(), note, folder).unwrap();
    }

    pub fn notes(&self) -> Vec<Note> {
        NoteStore::all(self.store.as_ref()).unwrap()
    }

    pub fn contents(&self) -> Vec<String> {
        let mut contents: Vec<String> = self.notes().into_iter().map(|n| n.content).collect();
        contents.sort();
        contents
    }

    /// La note visible qui contient `text`.
    pub fn find(&self, text: &str) -> Note {
        let notes = self.notes();
        let mut found = notes.into_iter().filter(|n| n.content.contains(text));
        let note = found.next().unwrap();
        assert!(found.next().is_none(), "« {text} » en double");
        note
    }

    /// Les notes cloud : contenu et nom du dossier.
    pub fn cloud_notes(&self) -> BTreeSet<(String, String)> {
        let folders = FolderStore::all(self.store.as_ref()).unwrap();
        self.notes()
            .into_iter()
            .filter_map(|note| {
                let folder = folders.iter().find(|f| Some(f.id) == note.folder_id)?;
                folder
                    .cloud
                    .then(|| (note.content.clone(), folder.name.clone()))
            })
            .collect()
    }

    pub fn create_space(&self) {
        let name = DeviceName::parse("Bureau").unwrap();
        self.store.create_space("Travail", &name).unwrap();
    }

    /// Rejoint l'espace de `host`, comme après un appairage sur le réseau local.
    pub fn join_space(&self, host: &Self) {
        let empty = StateVector::empty();
        let notes = host
            .store
            .changed_since(0)
            .unwrap()
            .into_iter()
            .filter_map(|changed| match changed.doc {
                DocId::Note(uuid) => Some((uuid, host.store.diff(&changed.doc, &empty).unwrap())),
                DocId::Space => None,
            })
            .collect();
        let snapshot = RemoteSnapshot {
            space: host.store.diff(&DocId::Space, &empty).unwrap(),
            notes,
        };
        let space = host.store.space_id().unwrap().unwrap();
        self.store.adopt_space(&space, &snapshot).unwrap();
    }

    /// Envoie tout à `other` par le réseau local.
    pub fn lan_to(&self, other: &Self) {
        let updates: Vec<RemoteUpdate> = self
            .store
            .changed_since(0)
            .unwrap()
            .into_iter()
            .map(|changed| {
                let known = other.store.state_vector(&changed.doc).unwrap();
                RemoteUpdate {
                    doc: changed.doc,
                    update: self.store.diff(&changed.doc, &known).unwrap(),
                }
            })
            .collect();
        other.store.apply_remote(&updates).unwrap();
    }
}

/// Synchronise chaque appareil jusqu'à ce que plus rien ne bouge.
pub async fn settle(devices: &mut [Device]) {
    for _ in 0..8 {
        let mut quiet = true;
        for device in devices.iter_mut() {
            let report = device.sync().await;
            quiet &= report.sent == 0 && report.applied.is_empty();
        }
        if quiet {
            return;
        }
    }
    panic!("les appareils s'échangent des versions sans fin");
}
