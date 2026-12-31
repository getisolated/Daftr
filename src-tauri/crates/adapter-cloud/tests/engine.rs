//! Le moteur entier : deux installations, chacune avec ses secrets, reliées par le serveur de
//! test. Rythme accéléré.

// `allow-unwrap-in-tests` ne couvre pas les fonctions d'aide d'un test d'intégration
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "sync/device.rs"]
#[allow(dead_code)]
mod device;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use adapter_cloud::Error;
use adapter_cloud::crypto::RecoveryKey;
use adapter_cloud::engine::{
    CloudDeps, CloudEngine, CloudEvents, CloudProfiles, CloudState, CloudStatus, CloudTiming,
    ConnectRequest, JoinRequest, JoinState, LinkMode, LinkState,
};
use app::AppResult;
use app::ports::cloud::{CloudApplied, CloudStore};
use app::ports::secrets::{Secret, SecretName, SecretStore};
use cloud_protocol::{AccessToken, ServerAddress};
use cloud_test_server::{Config, TestServer};
use device::Device;
use domain::profile::ProfileId;
use domain::sync::DeviceName;
use tokio::sync::watch;

#[derive(Default)]
struct Secrets(Mutex<HashMap<SecretName, Secret>>);

impl SecretStore for Secrets {
    fn read(&self, name: &SecretName) -> AppResult<Option<Secret>> {
        Ok(self.0.lock().unwrap().get(name).cloned())
    }
    fn write(&self, name: &SecretName, secret: &Secret) -> AppResult<()> {
        let mut secrets = self.0.lock().unwrap();
        secrets.insert(name.clone(), secret.clone());
        Ok(())
    }
    fn delete(&self, name: &SecretName) -> AppResult<()> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

struct Profiles(Arc<dyn CloudStore>);

impl CloudProfiles for Profiles {
    fn store(&self, _: &ProfileId) -> AppResult<Arc<dyn CloudStore>> {
        Ok(Arc::clone(&self.0))
    }
    fn joined(&self) -> AppResult<Vec<ProfileId>> {
        let joined = self.0.cloud_vault()?.is_some();
        Ok(joined.then(profile).into_iter().collect())
    }
    fn name(&self, _: &ProfileId) -> AppResult<Option<String>> {
        Ok(Some("Perso".to_owned()))
    }
}

struct Silent;

impl CloudEvents for Silent {
    fn status(&self, _: &ProfileId, _: Option<&CloudStatus>) {}
    fn applied(&self, _: &ProfileId, _: &CloudApplied) {}
}

struct Install {
    device: Device,
    engine: CloudEngine,
    secrets: Arc<Secrets>,
}

fn profile() -> ProfileId {
    ProfileId::parse("work").unwrap()
}

fn name(text: &str) -> DeviceName {
    DeviceName::parse(text).unwrap()
}

impl Install {
    fn new(seed: u8) -> Self {
        let device = Device::new(seed);
        let secrets = Arc::new(Secrets::default());
        let tick = Duration::from_millis(40);
        let engine = CloudEngine::new(CloudDeps {
            profiles: Arc::new(Profiles(Arc::clone(&device.cloud))),
            secrets: Arc::clone(&secrets) as _,
            events: Arc::new(Silent),
            runtime: tokio::runtime::Handle::current(),
            timing: CloudTiming {
                debounce: tick,
                active: tick * 3,
                idle: tick * 3,
                retry_min: tick,
                retry_max: tick * 4,
                link_poll: tick,
                link_rotation: Duration::from_secs(1),
                link_lifetime: Duration::from_secs(20),
            },
        });
        Self {
            device,
            engine,
            secrets,
        }
    }

    async fn connect(
        &self,
        server: &TestServer,
        recovery: Option<RecoveryKey>,
    ) -> adapter_cloud::Result<()> {
        let token = server.setup_tokens()[0].clone();
        self.connect_to(server.address().unwrap(), token, recovery)
            .await
    }

    async fn connect_to(
        &self,
        server: ServerAddress,
        token: AccessToken,
        recovery: Option<RecoveryKey>,
    ) -> adapter_cloud::Result<()> {
        let request = ConnectRequest {
            profile: profile(),
            server,
            token,
            recovery,
            device_name: name("PC-Bureau"),
        };
        self.engine.connect(request).await
    }

    fn state(&self) -> Option<CloudState> {
        self.engine.status(&profile()).map(|status| status.state)
    }

    fn secrets_count(&self) -> usize {
        self.secrets.0.lock().unwrap().len()
    }

    async fn join(&self, uri: String) -> watch::Receiver<JoinState> {
        let request = JoinRequest {
            profile: profile(),
            uri,
            device_name: name("Pixel 8"),
        };
        self.engine.start_join(request).await.unwrap()
    }
}

async fn until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..400 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("toujours pas : {what}");
}

/// Attend un état d'une liaison et en extrait une valeur.
async fn reach<S: Clone, T>(state: &mut watch::Receiver<S>, read: impl Fn(&S) -> Option<T>) -> T {
    let wait = async {
        loop {
            if let Some(value) = read(&state.borrow_and_update()) {
                return value;
            }
            state.changed().await.unwrap();
        }
    };
    let limit = Duration::from_secs(15);
    tokio::time::timeout(limit, wait)
        .await
        .expect("étape jamais atteinte")
}

fn uri(state: &LinkState) -> Option<String> {
    match state {
        LinkState::Waiting { uri, .. } => Some(uri.clone()),
        _ => None,
    }
}

fn shown_code(state: &LinkState) -> Option<(String, String)> {
    match state {
        LinkState::Requested { name, code } => Some((name.clone(), code.clone())),
        _ => None,
    }
}

fn own_code(state: &JoinState) -> Option<String> {
    match state {
        JoinState::Comparing { code } => Some(code.clone()),
        _ => None,
    }
}

fn failure(state: &JoinState) -> Option<&'static str> {
    match state {
        JoinState::Failed { reason } => Some(reason),
        _ => None,
    }
}

#[tokio::test]
async fn a_phone_linked_by_qr_code_follows_the_notes_of_the_pc() {
    let server = device::server(Config::default()).await;
    let (pc, phone) = (Install::new(1), Install::new(2));
    pc.connect(&server, None).await.unwrap();
    pc.device.add("# Bonjour", Some(pc.device.cloud_root()));
    pc.engine.local_change(&profile());

    let mut link = pc
        .engine
        .start_link(&profile(), LinkMode::Qr)
        .await
        .unwrap();
    let mut join = phone.join(reach(&mut link, uri).await).await;
    let (shown, code) = reach(&mut link, shown_code).await;
    assert_eq!(shown, "Pixel 8");
    assert_eq!(reach(&mut join, own_code).await, code);
    assert_eq!(phone.secrets_count(), 0);

    pc.engine.answer_link(true);
    reach(&mut join, |s| (*s == JoinState::Joined).then_some(())).await;
    until("note reçue", || phone.device.contents() == ["# Bonjour"]).await;

    let note = phone.device.find("Bonjour").id;
    phone.device.edit(note, "# Bonjour\ndu téléphone");
    phone.engine.local_change(&profile());
    until("réponse reçue", || {
        pc.device.contents() == ["# Bonjour\ndu téléphone"]
    })
    .await;

    let devices = pc.engine.devices(&profile()).await.unwrap();
    let mut names: Vec<_> = devices
        .iter()
        .map(|d| (d.name.clone(), d.current))
        .collect();
    names.sort();
    let expected = [("PC-Bureau", true), ("Pixel 8", false)];
    assert_eq!(names, expected.map(|(n, own)| (Some(n.to_owned()), own)));
    assert!(!server.received(b"Pixel 8") && !server.received(b"PC-Bureau"));

    // Révoqué, le téléphone garde ses notes et n'échange plus rien
    let phone_id = devices.iter().find(|d| !d.current).unwrap().id;
    pc.engine.revoke_device(&profile(), phone_id).await.unwrap();
    until("téléphone refusé", || {
        phone.state() == Some(CloudState::Error)
    })
    .await;
    let status = phone.engine.status(&profile()).unwrap();
    assert_eq!(status.reason, Some("unauthorized"));
    assert_eq!(phone.device.contents().len(), 1);
}

#[tokio::test]
async fn a_refused_device_gets_nothing() {
    let server = device::server(Config::default()).await;
    let (pc, other) = (Install::new(1), Install::new(2));
    pc.connect(&server, None).await.unwrap();
    let mut link = pc
        .engine
        .start_link(&profile(), LinkMode::Copy)
        .await
        .unwrap();
    let mut join = other.join(reach(&mut link, uri).await).await;
    reach(&mut link, shown_code).await;
    pc.engine.answer_link(false);
    assert_eq!(reach(&mut join, failure).await, "link_refused");
    assert_eq!((other.secrets_count(), other.state()), (0, None));
    assert_eq!(pc.engine.devices(&profile()).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_second_scan_cancels_the_invitation_and_shows_a_new_one() {
    let server = device::server(Config::default()).await;
    let (pc, phone, thief) = (Install::new(1), Install::new(2), Install::new(3));
    pc.connect(&server, None).await.unwrap();
    let mut link = pc
        .engine
        .start_link(&profile(), LinkMode::Copy)
        .await
        .unwrap();
    let first = reach(&mut link, uri).await;
    let mut thief_join = thief.join(first.clone()).await;
    reach(&mut link, shown_code).await;
    let mut phone_join = phone.join(first.clone()).await;
    assert_eq!(reach(&mut phone_join, failure).await, "link_contested");
    assert_eq!(reach(&mut thief_join, failure).await, "link_contested");

    let second = reach(&mut link, |state| match state {
        LinkState::Waiting { uri, replaced, .. } => replaced.then(|| uri.clone()),
        _ => None,
    })
    .await;
    assert_ne!(first, second);
    let mut retry = phone.join(second).await;
    reach(&mut link, shown_code).await;
    pc.engine.answer_link(true);
    reach(&mut retry, |s| (*s == JoinState::Joined).then_some(())).await;
    assert_eq!(pc.engine.devices(&profile()).await.unwrap().len(), 2);
}

#[tokio::test]
async fn a_shown_qr_code_changes_and_the_previous_one_expires() {
    let server = device::server(Config::default()).await;
    let (pc, late) = (Install::new(1), Install::new(2));
    pc.connect(&server, None).await.unwrap();
    let mut link = pc
        .engine
        .start_link(&profile(), LinkMode::Qr)
        .await
        .unwrap();
    let first = reach(&mut link, uri).await;
    let renewed = |state: &LinkState| uri(state).filter(|uri| *uri != first);
    reach(&mut link, renewed).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut join = late.join(first.clone()).await;
    assert_eq!(reach(&mut join, failure).await, "link_expired");
}

#[tokio::test]
async fn a_mistyped_recovery_key_never_creates_an_empty_cloud() {
    let server = device::server(Config::default()).await;
    let pc = Install::new(1);
    let other = RecoveryKey::generate().unwrap();
    let refused = pc.connect(&server, Some(other)).await;
    assert!(matches!(refused, Err(Error::UnknownRecoveryKey)));
    assert_eq!((pc.secrets_count(), pc.state()), (0, None));

    pc.connect(&server, None).await.unwrap();
    let again = pc.connect(&server, None).await;
    assert!(matches!(again, Err(Error::AlreadyJoined)));
    // La clé affichée ouvre le même cloud ailleurs, sans aucun appareil lié
    let key = pc.engine.recovery_key(&profile()).await.unwrap();
    pc.device.add("# Sauvée", Some(pc.device.cloud_root()));
    pc.engine.local_change(&profile());
    let new = Install::new(2);
    let typed = RecoveryKey::parse(&key).unwrap();
    new.connect(&server, Some(typed)).await.unwrap();
    until("note retrouvée", || new.device.contents() == ["# Sauvée"]).await;
}

#[tokio::test]
async fn disconnecting_keeps_the_notes_and_forgets_the_secrets() {
    let server = device::server(Config::default()).await;
    let pc = Install::new(1);
    pc.connect(&server, None).await.unwrap();
    pc.device.add("# T", Some(pc.device.cloud_root()));
    pc.engine.local_change(&profile());
    until("à jour", || pc.state() == Some(CloudState::UpToDate)).await;

    pc.engine.disconnect(&profile(), true).await.unwrap();
    assert_eq!((pc.secrets_count(), pc.state()), (0, None));
    assert_eq!(pc.device.contents(), ["# T"]);
    let left = device::client(&server);
    assert!(left.vaults().await.unwrap().vaults.is_empty());
    assert!(left.devices().await.unwrap().devices.is_empty());
}

#[tokio::test]
async fn an_unreachable_server_is_retried_and_pausing_stops_everything() {
    let server = device::server(Config::default()).await;
    let pc = Install::new(1);
    pc.connect(&server, None).await.unwrap();
    until("à jour", || pc.state() == Some(CloudState::UpToDate)).await;
    drop(server);
    until("hors ligne", || pc.state() == Some(CloudState::Offline)).await;
    pc.engine.set_paused(true);
    until("en pause", || pc.state() == Some(CloudState::Paused)).await;
    pc.engine.set_paused(false);
    until("reprise", || pc.state() == Some(CloudState::Offline)).await;

    // Au redémarrage, le profil branché repart tout seul
    pc.engine.shutdown();
    assert_eq!(pc.state(), None);
    pc.engine.start().await.unwrap();
    until("relancé", || pc.state() == Some(CloudState::Offline)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lan_device_adopts_the_access_it_was_granted() {
    let server = TestServer::start(0, Config::default()).await.unwrap();
    let (pc, laptop) = (Install::new(1), Install::new(2));
    pc.connect(&server, None).await.unwrap();

    let access = pc.engine.grant(&profile(), &name("PC-Portable")).await;
    laptop
        .engine
        .adopt(&profile(), &access.unwrap())
        .await
        .unwrap();
    let devices = pc.engine.devices(&profile()).await.unwrap();
    assert!(
        devices
            .iter()
            .any(|device| device.name.as_deref() == Some("PC-Portable"))
    );
    assert_eq!(laptop.secrets_count(), 2);

    // Un accès jamais parti ne laisse aucun appareil derrière lui
    let lost = pc.engine.grant(&profile(), &name("Perdu")).await.unwrap();
    pc.engine.withdraw(&lost).await.unwrap();
    assert_eq!(
        pc.engine.devices(&profile()).await.unwrap().len(),
        devices.len()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_about_a_device_is_kept_until_the_cloud_is_left() {
    let server = TestServer::start(0, Config::default()).await.unwrap();
    let pc = Install::new(1);
    pc.connect(&server, None).await.unwrap();
    let laptop = domain::sync::DeviceKey::from_bytes([7; 32]);

    assert!(!pc.device.cloud.cloud_peer_answered(&laptop).unwrap());
    pc.engine.remember_peer(&profile(), &laptop).await.unwrap();
    assert!(pc.device.cloud.cloud_peer_answered(&laptop).unwrap());
    pc.engine.disconnect(&profile(), false).await.unwrap();
    assert!(!pc.device.cloud.cloud_peer_answered(&laptop).unwrap());
}

/// Sur un vrai serveur, avec un compte d'essai (tout ce qui est créé est effacé à la fin) :
/// `CLOUD_SERVER=… CLOUD_TOKEN=… cargo test -p adapter-cloud --test engine -- --ignored`
#[tokio::test(flavor = "multi_thread")]
#[ignore = "demande un serveur : CLOUD_SERVER et CLOUD_TOKEN"]
async fn two_devices_work_through_a_hosted_server() {
    let server = ServerAddress::parse(&std::env::var("CLOUD_SERVER").unwrap()).unwrap();
    let token = AccessToken::parse(&std::env::var("CLOUD_TOKEN").unwrap()).unwrap();
    let (pc, phone) = (Install::new(1), Install::new(2));
    pc.connect_to(server, token, None).await.unwrap();
    let long = format!("# Longue\n{}", "é — ".repeat(100_000));
    let cloud = pc.device.cloud_root();
    pc.device.add("# Courte\nun\ndeux", Some(cloud));
    pc.device.add(&long, Some(cloud));
    pc.engine.local_change(&profile());

    let mut link = pc
        .engine
        .start_link(&profile(), LinkMode::Copy)
        .await
        .unwrap();
    let mut join = phone.join(reach(&mut link, uri).await).await;
    let (_, code) = reach(&mut link, shown_code).await;
    assert_eq!(reach(&mut join, own_code).await, code);
    pc.engine.answer_link(true);
    reach(&mut join, |s| (*s == JoinState::Joined).then_some(())).await;
    until("notes reçues", || {
        phone.device.contents().contains(&long) && phone.device.contents().len() == 2
    })
    .await;

    // Modifiée des deux côtés en même temps : les deux textes restent
    phone.device.edit(
        phone.device.find("Courte").id,
        "# Courte\nun\ndeux\ntéléphone",
    );
    pc.device
        .edit(pc.device.find("Courte").id, "# Courte\nPC\nun\ndeux");
    phone.engine.local_change(&profile());
    pc.engine.local_change(&profile());
    until("modifications réunies", || {
        [&pc, &phone].iter().all(|install| {
            let merged = install.device.find("Courte").content;
            merged == "# Courte\nPC\nun\ndeux\ntéléphone"
        })
    })
    .await;

    let devices = pc.engine.devices(&profile()).await.unwrap();
    let phone_id = devices.iter().find(|d| !d.current).unwrap().id;
    pc.engine.revoke_device(&profile(), phone_id).await.unwrap();
    until("téléphone refusé", || {
        phone.state() == Some(CloudState::Error)
    })
    .await;
    assert_eq!(phone.device.contents().len(), 2);
    pc.engine.disconnect(&profile(), true).await.unwrap();
}
