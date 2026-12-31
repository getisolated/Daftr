//! État du serveur, sans HTTP : comptes, coffres, liens et liaisons. Chaque méthode est une
//! transaction, car l'appelant tient le verrou de l'état.

mod access;
mod pairings;
mod sharing;
mod vaults;

use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use cloud_protocol::messages::Right;
use cloud_protocol::{
    AccessToken, DeviceId, ErrorCode, LinkId, MemberId, ObjectId, Opaque, PairingId, TokenHash,
    VaultId,
};

use crate::Config;
pub(crate) use access::{Caller, Need};
use pairings::Pairing;

/// Résultat d'une transaction : un code du contrat en cas de refus.
pub(crate) type Outcome<T> = Result<T, ErrorCode>;

/// Compte : le rang de son jeton d'installation.
pub(crate) type Account = usize;

/// Tout ce que le serveur garde.
#[derive(Clone)]
pub(crate) struct State {
    config: Config,
    accounts: HashMap<TokenHash, Account>,
    devices: HashMap<DeviceId, DeviceEntry>,
    vaults: HashMap<VaultId, VaultEntry>,
    pairings: HashMap<PairingId, Pairing>,
    revoked_links: HashSet<LinkId>,
    revoked_tokens: HashSet<TokenHash>,
}

#[derive(Clone)]
struct DeviceEntry {
    account: Account,
    token: TokenHash,
    label: Opaque,
    created_at: u64,
    revoked: bool,
}

#[derive(Clone)]
struct VaultEntry {
    account: Account,
    epoch: String,
    generation: u32,
    keyring: Opaque,
    rev: u64,
    objects: HashMap<ObjectId, ObjectEntry>,
    links: HashMap<LinkId, LinkEntry>,
    members: HashMap<MemberId, MemberEntry>,
}

#[derive(Clone)]
struct ObjectEntry {
    rev: u64,
    bytes: Vec<u8>,
}

#[derive(Clone)]
struct LinkEntry {
    token: TokenHash,
    right: Right,
    keyring: Opaque,
    created_at: u64,
}

#[derive(Clone)]
struct MemberEntry {
    link: LinkId,
    name: Opaque,
    joined_at: u64,
}

impl State {
    pub(crate) fn new(config: Config, setup_tokens: &[AccessToken]) -> Self {
        let accounts = setup_tokens
            .iter()
            .enumerate()
            .map(|(account, token)| (token.hash(), account))
            .collect();
        Self {
            config,
            accounts,
            devices: HashMap::new(),
            vaults: HashMap::new(),
            pairings: HashMap::new(),
            revoked_links: HashSet::new(),
            revoked_tokens: HashSet::new(),
        }
    }

    /// Ce que doit faire l'administrateur après une restauration de sauvegarde.
    pub(crate) fn renew_epochs(&mut self) -> Outcome<()> {
        for vault in self.vaults.values_mut() {
            vault.epoch = new_epoch()?;
        }
        Ok(())
    }
}

fn new_epoch() -> Outcome<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| ErrorCode::Internal)?;
    Ok(VaultId::from_bytes(bytes).to_string())
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests;
