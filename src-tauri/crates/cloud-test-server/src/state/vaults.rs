//! Coffres et objets versionnés.

use std::collections::{HashMap, HashSet};

use cloud_protocol::messages::{
    ChangedObject, Changes, Keyring, NewVault, PushItem, PushManifest, PushResult, PushResults,
    PushStatus, Vault, VaultCreated, Vaults,
};
use cloud_protocol::{ErrorCode, Frame, Opaque, VaultId, slice};

use super::{Caller, Need, ObjectEntry, Outcome, State, VaultEntry, new_epoch};
use crate::Config;

impl State {
    pub(crate) fn vaults(&self, caller: Caller) -> Outcome<Vaults> {
        let account = caller.account()?;
        let vaults = self
            .vaults
            .iter()
            .filter(|(_, vault)| vault.account == account)
            .map(|(id, vault)| Vault {
                id: *id,
                epoch: vault.epoch.clone(),
                generation: vault.generation,
            })
            .collect();
        Ok(Vaults { vaults })
    }

    pub(crate) fn create_vault(&mut self, caller: Caller, new: NewVault) -> Outcome<VaultCreated> {
        let account = caller.account()?;
        if let Some(known) = self.vaults.get(&new.id) {
            return if known.account == account {
                Ok(known.created(false))
            } else {
                Err(ErrorCode::Exists)
            };
        }
        let entry = VaultEntry {
            account,
            epoch: new_epoch()?,
            generation: 1,
            keyring: new.keyring,
            rev: 0,
            objects: HashMap::new(),
            links: HashMap::new(),
            members: HashMap::new(),
        };
        let created = entry.created(true);
        self.vaults.insert(new.id, entry);
        Ok(created)
    }

    pub(crate) fn delete_vault(&mut self, caller: Caller, id: VaultId) -> Outcome<()> {
        self.vault(caller, id, Need::Own)?;
        if let Some(vault) = self.vaults.remove(&id) {
            self.revoked_links.extend(vault.links.keys());
            self.revoked_tokens
                .extend(vault.links.values().map(|link| link.token));
        }
        Ok(())
    }

    pub(crate) fn keyring(&mut self, caller: Caller, id: VaultId) -> Outcome<Keyring> {
        let vault = self.vault(caller, id, Need::Read)?;
        let keyring = match caller {
            Caller::Owner { .. } => vault.keyring.clone(),
            Caller::Link { link, .. } => vault.link_keyring(&link)?,
        };
        Ok(Keyring {
            generation: vault.generation,
            keyring,
        })
    }

    pub(crate) fn changes(&mut self, caller: Caller, id: VaultId, since: u64) -> Outcome<Frame> {
        let page = self.config.page_bytes;
        self.vault(caller, id, Need::Read)?.changes(since, page)
    }

    pub(crate) fn push(
        &mut self,
        caller: Caller,
        id: VaultId,
        manifest: &PushManifest,
        data: &[u8],
    ) -> Outcome<PushResults> {
        let config = self.config;
        let vault = self.vault(caller, id, Need::Write)?;
        check_manifest(manifest, data, &config)?;
        if manifest.epoch != vault.epoch {
            return Err(ErrorCode::EpochChanged);
        }
        if manifest.generation != vault.generation {
            return Err(ErrorCode::StaleKey);
        }
        let results = manifest
            .items
            .iter()
            .filter_map(|item| {
                let bytes = slice(data, item.offset, item.length)?;
                Some(vault.write(item, bytes, &config))
            })
            .collect();
        Ok(PushResults { results })
    }
}

fn check_manifest(manifest: &PushManifest, data: &[u8], config: &Config) -> Outcome<()> {
    let items = &manifest.items;
    let mut seen = HashSet::new();
    let valid = !items.is_empty()
        && items.len() as u64 <= config.limits.items
        && items
            .iter()
            .all(|item| seen.insert(item.id) && slice(data, item.offset, item.length).is_some());
    if valid {
        Ok(())
    } else {
        Err(ErrorCode::Invalid)
    }
}

impl VaultEntry {
    fn created(&self, created: bool) -> VaultCreated {
        VaultCreated {
            epoch: self.epoch.clone(),
            generation: self.generation,
            created,
        }
    }

    fn link_keyring(&self, link: &cloud_protocol::LinkId) -> Outcome<Opaque> {
        let link = self.links.get(link).ok_or(ErrorCode::Revoked)?;
        Ok(link.keyring.clone())
    }

    fn write(&mut self, item: &PushItem, bytes: &[u8], config: &Config) -> PushResult {
        let current = self.objects.get(&item.id);
        let rev = current.map_or(0, |object| object.rev);
        let known = current.map_or(0, |object| object.bytes.len());
        let result = |status, rev| PushResult {
            id: item.id,
            status,
            rev,
        };

        if item.base != rev {
            return result(PushStatus::Conflict, rev);
        }
        if item.length > config.limits.object {
            return result(PushStatus::TooLarge, rev);
        }
        // Une version plus courte passe toujours : c'est ainsi que l'on supprime
        let grown = self.stored() - known + bytes.len();
        if bytes.len() > known && config.quota.is_some_and(|quota| grown > quota) {
            return result(PushStatus::QuotaExceeded, rev);
        }

        self.rev += 1;
        let entry = ObjectEntry {
            rev: self.rev,
            bytes: bytes.to_vec(),
        };
        self.objects.insert(item.id, entry);
        result(PushStatus::Ok, self.rev)
    }

    fn stored(&self) -> usize {
        self.objects.values().map(|object| object.bytes.len()).sum()
    }

    fn changes(&self, since: u64, page_bytes: usize) -> Outcome<Frame> {
        let mut changed: Vec<_> = self
            .objects
            .iter()
            .filter(|(_, object)| object.rev > since)
            .collect();
        changed.sort_by_key(|(_, object)| object.rev);

        let (mut items, mut data) = (Vec::new(), Vec::new());
        for (id, object) in &changed {
            if !items.is_empty() && data.len() + object.bytes.len() > page_bytes {
                break;
            }
            items.push(ChangedObject {
                id: **id,
                rev: object.rev,
                offset: data.len() as u64,
                length: object.bytes.len() as u64,
            });
            data.extend_from_slice(&object.bytes);
        }

        let more = items.len() < changed.len();
        let last = items.last().map_or(self.rev, |item| item.rev);
        let manifest = Changes {
            epoch: self.epoch.clone(),
            next: if more { last } else { self.rev },
            more,
            items,
        };
        Frame::new(manifest, data).map_err(|_| ErrorCode::Internal)
    }
}
