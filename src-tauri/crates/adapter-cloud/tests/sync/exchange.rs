//! Usage normal : notes et dossiers entre deux appareils.

use app::ports::cloud::CloudStore;
use app::ports::sync::SyncStore;
use app::ports::{FolderStore, NoteStore};
use cloud_test_server::Config;
use domain::folder::FolderDeleteMode;

use super::device::{Device, linked, server, settle};
use adapter_cloud::crypto::RecoveryKey;

#[tokio::test]
async fn a_note_moved_to_cloud_appears_on_the_other_device() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    let private = devices[0].add("# Privée\nreste ici", None);
    let note = devices[0].add("# Recette secrète\nœufs", None);
    let folder = devices[0].folder("Cuisine", Some(devices[0].cloud_root()));
    devices[0].folder("Dossier local", None);
    devices[0].sync().await;
    assert!(devices[0].cloud_notes().is_empty());

    devices[0].move_to(note, Some(folder));
    devices[0].sync().await;
    devices[1].sync().await;

    assert_eq!(devices[1].cloud_notes(), devices[0].cloud_notes());
    assert_eq!(devices[1].contents(), ["# Recette secrète\nœufs"]);
    assert!(devices[0].notes().iter().any(|n| n.id == private));
    for secret in [
        "Recette",
        "œufs",
        "Cuisine",
        "étiquette",
        "Dossier local",
        "Privée",
    ] {
        assert!(!server.received(secret.as_bytes()), "{secret}");
    }
}

#[tokio::test]
async fn a_received_version_is_not_sent_back() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    devices[0].add("# A", Some(devices[0].cloud_root()));
    settle(&mut devices).await;

    let note = devices[1].find("# A").id;
    devices[1].edit(note, "# A\nmodifiée");
    assert_eq!(devices[1].sync().await.sent, 1);
    let received = devices[0].sync().await;
    assert_eq!((received.sent, received.applied.notes.len()), (0, 1));
    assert_eq!(
        devices[1].sync().await,
        adapter_cloud::CloudReport::default()
    );
}

#[tokio::test]
async fn offline_edits_of_the_same_note_are_both_kept() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    devices[0].add("# T\nmilieu", Some(devices[0].cloud_root()));
    settle(&mut devices).await;

    devices[0].edit(devices[0].find("milieu").id, "# T\ndébut milieu");
    devices[1].edit(devices[1].find("milieu").id, "# T\nmilieu fin");
    settle(&mut devices).await;
    assert_eq!(devices[0].contents(), ["# T\ndébut milieu fin"]);
    assert_eq!(devices[1].contents(), devices[0].contents());
}

#[tokio::test]
async fn a_deleted_note_is_deleted_everywhere() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    let note = devices[0].add("# T", Some(devices[0].cloud_root()));
    settle(&mut devices).await;
    NoteStore::delete(devices[0].store.as_ref(), note).unwrap();
    settle(&mut devices).await;
    assert!(devices[1].notes().is_empty());
}

#[tokio::test]
async fn a_note_taken_out_stays_only_where_it_was_taken_out() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    let note = devices[0].add("# T", Some(devices[0].cloud_root()));
    settle(&mut devices).await;

    devices[0].move_to(note, None);
    devices[0].sync().await;
    let report = devices[1].sync().await;
    assert_eq!(report.applied.removed.len(), 1);
    assert_eq!(devices[0].contents(), ["# T"]);
    assert!(devices[1].notes().is_empty());

    // Remise dans le cloud, elle revient, et une seule fois
    devices[0].move_to(note, Some(devices[0].cloud_root()));
    settle(&mut devices).await;
    assert_eq!(devices[1].cloud_notes(), devices[0].cloud_notes());
    assert_eq!(devices[1].contents(), ["# T"]);
}

#[tokio::test]
async fn unsent_edits_of_a_note_taken_out_are_kept_as_a_local_copy() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    let note = devices[0].add("# T", Some(devices[0].cloud_root()));
    settle(&mut devices).await;

    devices[1].edit(devices[1].find("# T").id, "# T\npas envoyé");
    devices[0].move_to(note, None);
    settle(&mut devices).await;
    assert_eq!(devices[0].contents(), ["# T"]);
    assert_eq!(devices[1].contents(), ["# T\npas envoyé"]);
    assert!(devices[1].cloud_notes().is_empty());
}

#[tokio::test]
async fn a_folder_enters_and_leaves_the_cloud_with_its_notes() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    let folder = devices[0].folder("Projet", None);
    let sub = devices[0].folder("Détails", Some(folder));
    devices[0].add("# Haut", Some(folder));
    devices[0].add("# Bas", Some(sub));

    let root = devices[0].cloud_root();
    FolderStore::set_parent(devices[0].store.as_ref(), folder, Some(root)).unwrap();
    settle(&mut devices).await;
    assert_eq!(devices[0].cloud_notes().len(), 2);
    assert_eq!(devices[1].cloud_notes(), devices[0].cloud_notes());

    FolderStore::set_parent(devices[0].store.as_ref(), folder, None).unwrap();
    settle(&mut devices).await;
    assert_eq!(devices[0].contents(), ["# Bas", "# Haut"]);
    assert!(devices[0].cloud_notes().is_empty());
    assert!(devices[1].notes().is_empty());
    assert_eq!(devices[1].folder_named("Projet"), None);
}

#[tokio::test]
async fn notes_of_a_removed_cloud_folder_stay_in_the_cloud() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    let folder = devices[0].folder("Projet", Some(devices[0].cloud_root()));
    devices[0].add("# A", Some(folder));
    settle(&mut devices).await;

    // Ajoutée ailleurs pendant la suppression du dossier
    let same = devices[1].folder_named("Projet");
    devices[1].add("# B", same);
    let mode = FolderDeleteMode::MoveToRoot;
    FolderStore::delete(devices[0].store.as_ref(), folder, mode).unwrap();
    settle(&mut devices).await;
    let expected = ["# A", "# B"].map(|note| (note.to_owned(), "Cloud".to_owned()));
    for device in &devices {
        assert_eq!(device.cloud_notes(), expected.clone().into());
    }
}

#[tokio::test]
async fn cloud_devices_join_the_same_lan_space_without_doubling_text() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    devices[0].add("# Commune\ntexte", Some(devices[0].cloud_root()));
    settle(&mut devices).await;
    let id = devices[1].find("Commune").id;
    devices[1].edit(id, "# Commune\ntexte ajouté");
    devices[1].sync().await;

    // L'hôte n'a pas encore reçu la modification déjà envoyée au serveur
    devices[0].create_space();
    devices[1].join_space(&devices[0]);
    devices[1].lan_to(&devices[0]);
    settle(&mut devices).await;
    for device in &devices {
        assert_eq!(device.contents(), ["# Commune\ntexte ajouté"]);
        assert_eq!(device.cloud_notes().len(), 1);
    }
}

#[tokio::test]
async fn a_lan_device_without_cloud_keeps_cloud_notes_readable() {
    let server = server(Config::default()).await;
    let host = Device::new(1);
    host.create_space();
    let peer = Device::new(2);
    peer.join_space(&host);
    let mut devices = [host, peer];
    let recovery = RecoveryKey::generate().unwrap();
    devices[0].link(&server, &recovery).await;
    let note = devices[0].add("# Partagée", None);
    devices[0].move_to(note, Some(devices[0].cloud_root()));
    devices[0].sync().await;
    devices[0].lan_to(&devices[1]);
    assert_eq!(devices[1].contents(), ["# Partagée"]);

    // Il est lié plus tard : la même note, rangée dans Cloud, sans rien renvoyer
    devices[1].link(&server, &recovery).await;
    assert_eq!(devices[1].sync().await.sent, 0);
    assert_eq!(devices[1].cloud_notes(), devices[0].cloud_notes());
}

#[tokio::test]
async fn leaving_the_cloud_keeps_everything_here_and_there() {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 2).await;
    devices[0].add("# T", Some(devices[0].cloud_root()));
    settle(&mut devices).await;
    devices[1].store.leave_cloud().unwrap();
    assert!(devices[1].store.cloud_vault().unwrap().is_none());
    assert_eq!(devices[1].contents(), ["# T"]);
    assert_eq!(devices[1].store.space_id().unwrap(), None);
    devices[0].sync().await;
    assert_eq!(devices[0].contents(), ["# T"]);
}
