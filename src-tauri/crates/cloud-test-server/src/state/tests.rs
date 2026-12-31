//! Ce que la suite de conformité ne peut pas vérifier de l'extérieur.

use cloud_protocol::messages::{NewVault, PushItem, PushManifest, PushStatus};

use super::*;

const VAULT: VaultId = VaultId::from_bytes([1; 16]);

fn state(quota: Option<usize>) -> (State, Caller) {
    let token = AccessToken::from_bytes(&[7; 32]);
    let config = Config {
        quota,
        ..Config::default()
    };
    let mut state = State::new(config, std::slice::from_ref(&token));
    let owner = state.caller(Some(&token)).unwrap();
    let vault = NewVault {
        id: VAULT,
        keyring: Opaque::default(),
    };
    state.create_vault(owner, vault).unwrap();
    (state, owner)
}

fn push(state: &mut State, owner: Caller, id: u8, base: u64, length: usize) -> Outcome<PushStatus> {
    let vault = state.vault(owner, VAULT, Need::Own)?;
    let manifest = PushManifest {
        epoch: vault.epoch.clone(),
        generation: 1,
        items: vec![PushItem {
            id: ObjectId::from_bytes([id; 32]),
            base,
            offset: 0,
            length: length as u64,
        }],
    };
    let results = state.push(owner, VAULT, &manifest, &vec![0; length])?;
    Ok(results.results[0].status)
}

#[test]
fn a_full_vault_still_accepts_deletions() {
    let (mut state, owner) = state(Some(100));
    assert_eq!(push(&mut state, owner, 1, 0, 100), Ok(PushStatus::Ok));
    assert_eq!(
        push(&mut state, owner, 2, 0, 1),
        Ok(PushStatus::QuotaExceeded)
    );
    assert_eq!(push(&mut state, owner, 1, 1, 60), Ok(PushStatus::Ok));
    assert_eq!(push(&mut state, owner, 2, 0, 40), Ok(PushStatus::Ok));
}

#[test]
fn a_restored_backup_refuses_the_writes_prepared_before() {
    let (mut state, owner) = state(None);
    push(&mut state, owner, 1, 0, 10).unwrap();
    let mut backup = state.clone();
    let before = state.vaults(owner).unwrap().vaults[0].epoch.clone();
    push(&mut state, owner, 1, 1, 20).unwrap();

    backup.renew_epochs().unwrap();
    let manifest = PushManifest {
        epoch: before,
        generation: 1,
        items: vec![PushItem {
            id: ObjectId::from_bytes([1; 32]),
            base: 1,
            offset: 0,
            length: 0,
        }],
    };
    let refused = backup.push(owner, VAULT, &manifest, &[]);
    assert_eq!(refused, Err(ErrorCode::EpochChanged));
}

#[test]
fn only_token_hashes_are_kept() {
    let token = AccessToken::from_bytes(&[7; 32]);
    let state = State::new(Config::default(), std::slice::from_ref(&token));
    assert!(state.accounts.contains_key(&token.hash()));
    assert_ne!(token.hash().to_string(), token.as_str());
}
