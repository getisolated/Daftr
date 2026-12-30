use cloud_protocol::{DeviceId, LinkId, ObjectId, Opaque, VaultId};
use domain::uuid::Uuid;
use proptest::prelude::*;

use super::object::{self, Place};
use super::*;

const VAULT: VaultId = VaultId::from_bytes([0x11; 16]);
const OTHER_VAULT: VaultId = VaultId::from_bytes([0x12; 16]);
const LINK: LinkId = LinkId::from_bytes([0x55; 16]);
const NOTE: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";

/// Vecteurs calculés par une implémentation indépendante (Python, bibliothèque standard) :
/// un changement de format casse les données déjà sur les serveurs.
mod vectors {
    pub(super) const PROFILE_VAULT: &str = "b53a3844bfdee0c2d12db3078c11f724";
    pub(super) const OBJECT_ID: &str =
        "67d55b0c25259dbea07f9ac94bb8866b4daf1326c469b4dd2fd9f17358bf6205";
    pub(super) const OBJECT: &str = concat!(
        "01000000010000000000000007444444444444444444444444444444444444444444444444",
        "19ce15b85c8d72a0baa15b06d1765723906a0e1c3158"
    );
    pub(super) const OWNER_KEYRING: &str = concat!(
        "01444444444444444444444444444444444444444444444444",
        "89ae59a1ceb4f07083a7bb5dec52b5916ba730144b91ecb967a1aeb2ca07e39cf25cda068490778f",
        "f1707144097a652113e8112d749f68f9c71ff195fe77e492ff842217b4f299ca493aad0e9abeff28",
        "9fd0a045281d6279"
    );
    pub(super) const LINK_TOKEN: &str = "K3mkde6Y_QzDEkJ2m6APhNNFbESKDAy0NtqplRT0i9k";
    pub(super) const LINK_KEYRING: &str = concat!(
        "01444444444444444444444444444444444444444444444444",
        "f0dfb24b4e17d03211e9e2e46da0345d0d939ce18f3c07a9b28f5a62b603cd3321e2a5c291249e78",
        "0bc6a356e6c1fc9f895b2842b7dfda176465fb931198581e00281a367c7479ca6a9c68ccb0e19fc7",
        "2d47f8ecd95abe45"
    );
    pub(super) const RECOVERY: &str =
        "000G-40R4-0M30-E209-185G-R38E-1W81-24GK-2GAH-C5RR-34D1-P70X-3RFN-CHCD";
}

fn recovery() -> RecoveryKey {
    RecoveryKey::from_bytes(std::array::from_fn(|index| index as u8))
}

fn keys() -> VaultKeys {
    VaultKeys::from_parts(VAULT, [0x22; 32], [0x33; 32])
}

fn link() -> LinkSecret {
    LinkSecret::from_parts(LINK, [0x66; 32])
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|index| u8::from_str_radix(&text[2 * index..2 * index + 2], 16).unwrap())
        .collect()
}

fn present(text: &str) -> Content {
    Content::Present(text.as_bytes().to_vec())
}

#[test]
fn derivations_match_the_reference() {
    let vault = recovery().profile_vault().unwrap();
    assert_eq!(vault.to_string(), vectors::PROFILE_VAULT);
    assert_eq!(link().token().unwrap().as_str(), vectors::LINK_TOKEN);
    assert_eq!(recovery().to_text().as_str(), vectors::RECOVERY);
    let note = Uuid::parse(NOTE).unwrap();
    let id = keys().object_id(ObjectName::Note(&note)).unwrap();
    assert_eq!(id.to_string(), vectors::OBJECT_ID);
}

#[test]
fn objects_match_the_reference() {
    let id = ObjectId::parse(vectors::OBJECT_ID).unwrap();
    let place = Place {
        vault: VAULT,
        object: id,
    };
    let key = Key::new([0x33; 32]);
    let sealed = object::seal_with(&[0x44; 24], &key, 1, place, 7, &present("hello")).unwrap();
    assert_eq!(sealed, unhex(vectors::OBJECT));
    let opened = keys().open(id, &sealed).unwrap();
    assert_eq!((opened.counter, opened.content), (7, present("hello")));
}

#[test]
fn keyrings_match_the_reference() {
    let owner = recovery().wrapping_key().unwrap();
    let guest = link().wrapping_key().unwrap();
    let id = ObjectId::parse(vectors::OBJECT_ID).unwrap();
    for (holder, wrapping, vector) in [
        (Holder::Owner, owner, vectors::OWNER_KEYRING),
        (Holder::Link(LINK), guest, vectors::LINK_KEYRING),
    ] {
        let keyring = Opaque::new(unhex(vector));
        let keys = VaultKeys::open_keyring(VAULT, holder, &wrapping, 1, &keyring).unwrap();
        let opened = keys.open(id, &unhex(vectors::OBJECT)).unwrap();
        assert_eq!(opened.content, present("hello"));
    }
}

#[test]
fn an_object_only_opens_in_its_place() {
    let keys = keys();
    let (id, other) = (
        keys.object_id(ObjectName::Cloud).unwrap(),
        keys.object_id(ObjectName::Index).unwrap(),
    );
    let sealed = keys.seal(id, 1, &present("x")).unwrap();
    assert!(keys.open(id, &sealed).is_ok());
    assert_eq!(keys.open(other, &sealed), Err(CryptoError::Decrypt));
    let elsewhere = VaultKeys::from_parts(OTHER_VAULT, [0x22; 32], [0x33; 32]);
    assert_eq!(elsewhere.open(id, &sealed), Err(CryptoError::Decrypt));
}

#[test]
fn every_altered_byte_is_detected() {
    let keys = keys();
    let id = keys.object_id(ObjectName::Cloud).unwrap();
    let sealed = keys.seal(id, 1, &Content::Deleted).unwrap();
    for index in 0..sealed.len() {
        let mut altered = sealed.clone();
        altered[index] ^= 1;
        assert!(keys.open(id, &altered).is_err(), "octet {index}");
        assert!(keys.open(id, &sealed[..index]).is_err(), "coupé à {index}");
    }
}

#[test]
fn a_server_cannot_forge_a_deletion() {
    let keys = keys();
    let id = keys.object_id(ObjectName::Cloud).unwrap();
    for forged in [vec![], vec![0], vec![1; 13], vec![0; 200]] {
        assert!(keys.open(id, &forged).is_err());
    }
}

#[test]
fn two_seals_of_the_same_content_differ() {
    let keys = keys();
    let id = keys.object_id(ObjectName::Cloud).unwrap();
    let seal = || keys.seal(id, 1, &present("x")).unwrap();
    assert_ne!(seal(), seal());
}

#[test]
fn a_rotation_keeps_the_past_and_hides_the_future() {
    let before = keys();
    let after = before.rotated().unwrap();
    let id = before.object_id(ObjectName::Cloud).unwrap();
    assert_eq!(after.object_id(ObjectName::Cloud).unwrap(), id);
    assert_eq!(after.generation(), 2);

    let old = before.seal(id, 1, &present("old")).unwrap();
    let new = after.seal(id, 2, &present("new")).unwrap();
    assert_eq!(after.open(id, &old).unwrap().content, present("old"));
    assert_eq!(
        before.open(id, &new),
        Err(CryptoError::UnknownGeneration(2))
    );
}

#[test]
fn a_keyring_only_opens_for_its_holder() {
    let keys = keys().rotated().unwrap();
    let (owner, guest) = (
        recovery().wrapping_key().unwrap(),
        link().wrapping_key().unwrap(),
    );
    let keyring = keys.seal_keyring(Holder::Link(LINK), &guest).unwrap();
    let open = |vault, holder, wrapping: &WrappingKey, generation| {
        VaultKeys::open_keyring(vault, holder, wrapping, generation, &keyring).map(|_| ())
    };
    let (link, other) = (
        Holder::Link(LINK),
        Holder::Link(LinkId::from_bytes([9; 16])),
    );
    assert_eq!(open(VAULT, link, &guest, 2), Ok(()));
    assert_eq!(open(VAULT, link, &owner, 2), Err(CryptoError::Decrypt));
    assert_eq!(open(VAULT, other, &guest, 2), Err(CryptoError::Decrypt));
    assert_eq!(
        open(VAULT, Holder::Owner, &guest, 2),
        Err(CryptoError::Decrypt)
    );
    assert_eq!(
        open(OTHER_VAULT, link, &guest, 2),
        Err(CryptoError::Decrypt)
    );
    // Un ancien trousseau resservi avec la génération actuelle
    assert_eq!(
        open(VAULT, link, &guest, 3),
        Err(CryptoError::UnknownGeneration(3))
    );
}

#[test]
fn a_typed_recovery_key_forgives_spelling_but_not_mistakes() {
    let expected = recovery();
    let sloppy = vectors::RECOVERY.to_lowercase().replace('-', " ");
    let confused = vectors::RECOVERY.replace('0', "o").replace('1', "l");
    for text in [vectors::RECOVERY, &sloppy, &confused] {
        let read = RecoveryKey::parse(text).unwrap();
        assert_eq!(read.as_bytes(), expected.as_bytes());
    }
    let typo = vectors::RECOVERY.replacen('G', "H", 1);
    let cut = &vectors::RECOVERY[..50];
    for text in ["", &typo, cut, "U".repeat(56).as_str()] {
        assert!(RecoveryKey::parse(text).is_none(), "{text}");
    }
}

#[test]
fn a_device_name_is_bound_to_its_device_and_profile() {
    let (key, id) = (recovery(), DeviceId::from_bytes([1; 16]));
    let sealed = key.seal_device_name(id, "Téléphone").unwrap();
    assert_eq!(key.open_device_name(id, &sealed).unwrap(), "Téléphone");
    let other = DeviceId::from_bytes([2; 16]);
    assert!(key.open_device_name(other, &sealed).is_err());
    let profile = RecoveryKey::from_bytes([9; 32]);
    assert!(profile.open_device_name(id, &sealed).is_err());
}

#[test]
fn secrets_stay_out_of_debug_output() {
    let shown = format!("{:?} {:?} {:?}", recovery(), link(), keys());
    for secret in ["66", "102", "33333", "000G"] {
        assert!(!shown.contains(secret), "{shown}");
    }
}

proptest! {
    #[test]
    fn any_content_round_trips(
        bytes in proptest::collection::vec(any::<u8>(), 0..2_000),
        counter: u64,
        rotations in 0_usize..4,
    ) {
        let mut keys = keys();
        for _ in 0..rotations {
            keys = keys.rotated().unwrap();
        }
        let owner = recovery().wrapping_key().unwrap();
        let keyring = keys.seal_keyring(Holder::Owner, &owner).unwrap();
        let read =
            VaultKeys::open_keyring(VAULT, Holder::Owner, &owner, keys.generation(), &keyring)
                .unwrap();

        let id = keys.object_id(ObjectName::Index).unwrap();
        let content = Content::Present(bytes);
        let sealed = keys.seal(id, counter, &content).unwrap();
        prop_assert_eq!(read.open(id, &sealed).unwrap(), Opened { counter, content });
    }

    #[test]
    fn any_recovery_key_round_trips(bytes: [u8; 32]) {
        let text = RecoveryKey::from_bytes(bytes).to_text();
        let read = RecoveryKey::parse(&text).unwrap();
        prop_assert_eq!(read.as_bytes(), &bytes);
    }

    #[test]
    fn hostile_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
        let keys = keys();
        let id = keys.object_id(ObjectName::Index).unwrap();
        prop_assert!(keys.open(id, &bytes).is_err());
        let owner = recovery().wrapping_key().unwrap();
        let keyring = Opaque::new(bytes);
        prop_assert!(
            VaultKeys::open_keyring(VAULT, Holder::Owner, &owner, 1, &keyring).is_err()
        );
    }
}
