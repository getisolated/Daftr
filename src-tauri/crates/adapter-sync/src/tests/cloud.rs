//! Passage du LAN au cloud : proposition, demande, accès donné ou non.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use app::AppResult;
use app::ports::cloud::{CloudAccess, CloudGate};
use app::ports::secrets::Secret;
use domain::sync::{DeviceKey, DeviceName};
use platform::sync::lock;

use super::support::{Device, contents, device, eventually, link, share, space, write_note};
use crate::MemoryNetwork;

/// Le cloud d'un appareil : les profils branchés, et ce que la session lui dit.
#[derive(Default)]
struct Gate {
    joined: Mutex<HashSet<String>>,
    answered: Mutex<HashSet<DeviceKey>>,
    requests: Mutex<Vec<(String, String)>>,
    received: Mutex<Vec<(String, CloudAccess)>>,
}

impl CloudGate for Gate {
    type Profile = String;

    fn offers(&self, profile: &String, device: &DeviceKey) -> AppResult<bool> {
        Ok(lock(&self.joined).contains(profile) && !lock(&self.answered).contains(device))
    }
    fn wants(&self, profile: &String) -> AppResult<bool> {
        Ok(!lock(&self.joined).contains(profile))
    }
    fn requested(&self, profile: &String, _: &DeviceKey, name: &DeviceName) {
        lock(&self.requests).push((profile.clone(), name.as_str().to_owned()));
    }
    fn received(&self, profile: &String, _: &DeviceName, access: CloudAccess) {
        lock(&self.received).push((profile.clone(), access));
    }
}

fn gate(device: &Device, joined: &[&str]) -> Arc<Gate> {
    let gate = Arc::new(Gate::default());
    lock(&gate.joined).extend(joined.iter().map(|profile| (*profile).to_owned()));
    device.engine.set_cloud_gate(Arc::clone(&gate) as _);
    gate
}

fn access() -> CloudAccess {
    CloudAccess {
        server: "https://notes.example.org".to_owned(),
        token: Secret::new(vec![1; 32]),
        recovery: Secret::new(vec![2; 32]),
    }
}

/// A et B partagent un profil (`p` chez A, `q` chez B) ; le moteur n'est pas démarré.
fn pair() -> (Device, Device) {
    let network = MemoryNetwork::new();
    let (a, b) = (device(&network, "A"), device(&network, "B"));
    a.create_space("p", space(1));
    share(&a, "p", &b, "q");
    link(&a, &b);
    (a, b)
}

async fn start(a: &Device, b: &Device) {
    a.engine.refresh().await.unwrap();
    b.engine.refresh().await.unwrap();
}

/// Une note de A arrive chez B : tout ce que la session avait à dire avant est passé.
async fn exchange(a: &Device, b: &Device, text: &str) {
    write_note(&a.store("p"), text);
    a.engine.local_change(&"p".to_owned());
    eventually("note reçue", || {
        contents(&b.store("q"))
            .iter()
            .any(|content| content == text)
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_linked_device_receives_the_access_once_accepted() {
    let (a, b) = pair();
    let (host, guest) = (gate(&a, &["p"]), gate(&b, &[]));
    start(&a, &b).await;

    eventually("demande de B", || lock(&host.requests).len() == 1).await;
    assert_eq!(lock(&host.requests)[0], ("p".to_owned(), "B".to_owned()));
    assert!(lock(&guest.received).is_empty(), "rien avant l'accord");

    let guest_key = b.key();
    let sent = a
        .engine
        .send_cloud_access("p".to_owned(), &guest_key, access());
    assert!(sent.await);
    eventually("accès reçu", || lock(&guest.received).len() == 1).await;
    assert_eq!(lock(&guest.received)[0], ("q".to_owned(), access()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_profile_joining_the_cloud_is_offered_to_connected_devices() {
    let (a, b) = pair();
    let (host, _guest) = (gate(&a, &[]), gate(&b, &[]));
    start(&a, &b).await;
    exchange(&a, &b, "avant").await;
    assert!(lock(&host.requests).is_empty());

    lock(&host.joined).insert("p".to_owned());
    a.engine.cloud_changed();
    eventually("demande de B", || lock(&host.requests).len() == 1).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answered_or_already_joined_device_is_left_alone() {
    let (a, b) = pair();
    let (host, _guest) = (gate(&a, &["p"]), gate(&b, &[]));
    lock(&host.answered).insert(b.key());
    start(&a, &b).await;
    exchange(&a, &b, "déjà répondu").await;
    assert!(lock(&host.requests).is_empty());

    let (a, b) = pair();
    let (host, _guest) = (gate(&a, &["p"]), gate(&b, &["q"]));
    start(&a, &b).await;
    exchange(&a, &b, "déjà dans un cloud").await;
    assert!(lock(&host.requests).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unsolicited_access_is_ignored() {
    let (a, b) = pair();
    // A n'a rien proposé : B n'a rien demandé
    let (_host, guest) = (gate(&a, &[]), gate(&b, &[]));
    start(&a, &b).await;
    exchange(&a, &b, "avant").await;
    a.engine
        .send_cloud_access("p".to_owned(), &b.key(), access())
        .await;
    exchange(&a, &b, "après").await;
    assert!(lock(&guest.received).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_device_without_cloud_support_keeps_syncing() {
    let (a, b) = pair();
    let host = gate(&a, &["p"]);
    start(&a, &b).await;
    exchange(&a, &b, "par le LAN").await;
    assert!(lock(&host.requests).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_absent_device_is_reported() {
    let (a, b) = pair();
    gate(&a, &["p"]);
    let guest_key = b.key();
    let sent = a
        .engine
        .send_cloud_access("p".to_owned(), &guest_key, access());
    assert!(!sent.await);
}
