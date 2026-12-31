//! Serveur restauré, plein, incohérent ou d'une version plus récente.

use adapter_cloud::Error;
use adapter_cloud::crypto::{Content, Holder, LinkSecret, ObjectName, RecoveryKey, VaultKeys};
use adapter_cloud::protocol::messages::{
    Limits, NewLink, PushItem, PushManifest, RevokeLinks, Right,
};
use app::ports::NoteStore;
use cloud_test_server::Config;

use super::device::{client, linked, server, settle};

async fn keys(server: &cloud_test_server::TestServer, recovery: &RecoveryKey) -> VaultKeys {
    let vault = recovery.profile_vault().unwrap();
    let received = client(server).keyring(vault).await.unwrap();
    let wrapping = recovery.wrapping_key().unwrap();
    VaultKeys::open_keyring(
        vault,
        Holder::Owner,
        &wrapping,
        received.generation,
        &received.keyring,
    )
    .unwrap()
}

#[tokio::test]
async fn a_restored_server_deletes_nothing_and_gets_the_missing_notes_back() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    let old = devices[0].add("# Ancienne", Some(devices[0].cloud_root()));
    let gone = devices[0].add("# Sortie", Some(devices[0].cloud_root()));
    settle(&mut devices).await;
    let backup = server.backup();

    devices[0].edit(old, "# Ancienne\nmodifiée");
    devices[0].add("# Nouvelle", Some(devices[0].cloud_root()));
    devices[0].move_to(gone, None);
    settle(&mut devices).await;
    assert_eq!(
        devices[1].contents(),
        ["# Ancienne\nmodifiée", "# Nouvelle"]
    );
    server.restore(backup).unwrap();
    settle(&mut devices).await;

    let kept = ["# Ancienne\nmodifiée", "# Nouvelle"];
    assert_eq!(devices[1].contents(), kept);
    assert_eq!(devices[0].contents().len(), 3);
    assert_eq!(devices[0].cloud_notes(), devices[1].cloud_notes());

    // Un nouvel appareil voit bien la même chose
    let recovery = devices[0].session.as_ref().unwrap().recovery().clone();
    let mut third = super::device::Device::new(3);
    third.link(&server, &recovery).await;
    third.sync().await;
    assert_eq!(third.contents(), kept);
}

#[tokio::test]
async fn a_vault_missing_from_the_server_is_an_error_and_erases_nothing() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 1).await;
    devices[0].add("# T", Some(devices[0].cloud_root()));
    devices[0].sync().await;
    let recovery = devices[0].session.as_ref().unwrap().recovery().clone();
    let vault = recovery.profile_vault().unwrap();
    client(&server).delete_vault(vault).await.unwrap();

    assert!(matches!(
        devices[0].try_sync().await.0,
        Err(Error::Refused { .. })
    ));
    assert_eq!(devices[0].contents(), ["# T"]);
}

#[tokio::test]
async fn a_changed_vault_key_is_read_again() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    devices[0].add("# T", Some(devices[0].cloud_root()));
    settle(&mut devices).await;

    let recovery = devices[0].session.as_ref().unwrap().recovery().clone();
    let current = keys(&server, &recovery).await;
    let link = LinkSecret::generate().unwrap();
    let new = NewLink {
        id: link.id(),
        token_hash: link.token().unwrap().hash(),
        right: Right::Read,
        generation: current.generation(),
        keyring: current
            .seal_keyring(Holder::Link(link.id()), &link.wrapping_key().unwrap())
            .unwrap(),
    };
    let vault = current.vault();
    client(&server).add_link(vault, &new).await.unwrap();
    let next = current.rotated().unwrap();
    let request = RevokeLinks {
        links: vec![link.id()],
        generation: next.generation(),
        keyring: next
            .seal_keyring(Holder::Owner, &recovery.wrapping_key().unwrap())
            .unwrap(),
        keyrings: Vec::new(),
    };
    let rotated = client(&server).revoke_links(next.vault(), &request).await;
    rotated.unwrap();

    devices[0].edit(devices[0].find("# T").id, "# T\nsuite");
    settle(&mut devices).await;
    assert_eq!(devices[1].contents(), ["# T\nsuite"]);
}

#[tokio::test]
async fn an_unreadable_version_is_never_replaced() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 1).await;
    let id = devices[0].add("# T", Some(devices[0].cloud_root()));
    devices[0].sync().await;
    let recovery = devices[0].session.as_ref().unwrap().recovery().clone();
    let keys = keys(&server, &recovery).await;
    let object = keys
        .object_id(ObjectName::Note(&devices[0].notes()[0].uuid))
        .unwrap();

    // Un format que cette version ne connaît pas, écrit par un appareil plus récent
    let client = client(&server);
    let changes = client.changes(keys.vault(), 0).await.unwrap().changes;
    let known = changes.items.iter().find(|item| item.id == object).unwrap();
    let data = keys
        .seal(object, 9, &Content::Present(vec![1, 2, 3]))
        .unwrap();
    let manifest = PushManifest {
        epoch: changes.epoch.clone(),
        generation: keys.generation(),
        items: vec![PushItem {
            id: object,
            base: known.rev,
            offset: 0,
            length: data.len() as u64,
        }],
    };
    client.push(keys.vault(), &manifest, data).await.unwrap();

    devices[0].edit(id, "# T\nici");
    let report = devices[0].sync().await;
    assert_eq!((report.sent, report.applied.unreadable), (0, 1));
    assert_eq!(devices[0].contents(), ["# T\nici"]);
    assert_eq!(devices[0].sync().await.sent, 0);
}

#[tokio::test]
async fn a_note_too_big_for_the_server_does_not_block_the_others() {
    let limits = Limits {
        object: Limits::MIN_OBJECT,
        request: Limits::MIN_OBJECT,
        items: 2,
    };
    let server = server(Config {
        limits,
        ..Config::default()
    })
    .await;
    let mut devices = linked(&server, 2).await;
    let root = Some(devices[0].cloud_root());
    devices[0].add(&"x".repeat(1_100_000), root);
    for index in 0..7 {
        devices[0].add(&format!("# {index}\n{}", "y".repeat(300_000)), root);
    }
    let report = devices[0].sync().await;
    assert_eq!((report.too_large.len(), report.sent), (1, 8));
    devices[1].sync().await;
    assert_eq!(devices[1].notes().len(), 7);
}

#[tokio::test]
async fn a_full_server_is_reported_and_deletions_still_pass() {
    let server = server(Config {
        quota: Some(4_000),
        ..Config::default()
    })
    .await;
    let mut devices = linked(&server, 1).await;
    let root = Some(devices[0].cloud_root());
    let small = devices[0].add("# Petite", root);
    devices[0].sync().await;
    devices[0].add(&"z".repeat(8_000), root);
    assert!(devices[0].sync().await.quota_full);

    devices[0].move_to(small, None);
    let report = devices[0].sync().await;
    assert_eq!((report.sent, report.quota_full), (1, true));
    assert_eq!(NoteStore::all(devices[0].store.as_ref()).unwrap().len(), 2);
}
