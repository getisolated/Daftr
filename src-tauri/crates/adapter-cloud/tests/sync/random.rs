//! Gestes au hasard sur trois appareils, dont deux sur le même réseau local : le LAN et le
//! cloud se mélangent, puis tout converge.

use app::ports::{FolderStore, NoteStore};
use cloud_test_server::Config;
use proptest::prelude::*;

use super::device::{Device, linked, server, settle};

#[derive(Debug, Clone)]
enum Step {
    Add(usize),
    Edit(usize, usize),
    Enter(usize, usize),
    Folder(usize),
    Delete(usize, usize),
    Sync(usize),
    Lan(bool),
}

fn step() -> impl Strategy<Value = Step> {
    let device = 0..3_usize;
    let note = 0..6_usize;
    prop_oneof![
        2 => device.clone().prop_map(Step::Add),
        4 => (device.clone(), note.clone()).prop_map(|(d, n)| Step::Edit(d, n)),
        1 => (device.clone(), note.clone()).prop_map(|(d, n)| Step::Enter(d, n)),
        1 => device.clone().prop_map(Step::Folder),
        1 => (device.clone(), note).prop_map(|(d, n)| Step::Delete(d, n)),
        4 => device.prop_map(Step::Sync),
        2 => any::<bool>().prop_map(Step::Lan),
    ]
}

/// Une note cloud de l'appareil, choisie par son rang.
fn cloud_note(device: &Device, rank: usize) -> Option<(i64, String)> {
    let cloud = device.cloud_notes();
    let mut notes = device.notes();
    notes.retain(|note| cloud.iter().any(|(content, _)| *content == note.content));
    notes.sort_by_key(|note| note.uuid);
    let index = rank.checked_rem(notes.len())?;
    Some((notes[index].id, notes[index].content.clone()))
}

async fn play(devices: &mut [Device], index: usize, step: &Step) {
    match *step {
        Step::Add(d) => {
            let root = devices[d].cloud_root();
            devices[d].add(&format!("# Note {index}"), Some(root));
        }
        Step::Edit(d, n) => {
            if let Some((id, content)) = cloud_note(&devices[d], n) {
                devices[d].edit(id, &format!("{content}\n[{index}]"));
            }
        }
        Step::Enter(d, n) => {
            let device = &devices[d];
            if let (Some((id, _)), Some(folder)) = (cloud_note(device, n), device.folder_named("F"))
            {
                device.move_to(id, Some(folder));
            }
        }
        Step::Folder(d) => {
            let device = &devices[d];
            match device.folder_named("F") {
                Some(folder) => {
                    let mode = domain::folder::FolderDeleteMode::MoveToRoot;
                    FolderStore::delete(device.store.as_ref(), folder, mode).unwrap();
                }
                None => {
                    device.folder("F", Some(device.cloud_root()));
                }
            }
        }
        Step::Delete(d, n) => {
            if let Some((id, _)) = cloud_note(&devices[d], n) {
                NoteStore::delete(devices[d].store.as_ref(), id).unwrap();
            }
        }
        Step::Sync(d) => {
            devices[d].sync().await;
        }
        Step::Lan(forward) => {
            let (from, to) = if forward { (0, 1) } else { (1, 0) };
            devices[from].lan_to(&devices[to]);
        }
    }
}

async fn converges(steps: Vec<Step>) {
    let server = server(Config::default()).await;
    let mut devices = linked(&server, 3).await;
    devices[0].create_space();
    let (host, others) = devices.split_at_mut(1);
    others[0].join_space(&host[0]);

    for (index, step) in steps.iter().enumerate() {
        play(&mut devices, index, step).await;
    }
    settle(&mut devices).await;
    devices[0].lan_to(&devices[1]);
    devices[1].lan_to(&devices[0]);
    settle(&mut devices).await;

    for device in &devices[1..] {
        assert_eq!(device.cloud_notes(), devices[0].cloud_notes());
        assert_eq!(device.contents(), devices[0].contents());
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn lan_and_cloud_converge(steps in prop::collection::vec(step(), 1..40)) {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(converges(steps));
    }
}
