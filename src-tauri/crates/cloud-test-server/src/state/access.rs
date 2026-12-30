//! Jetons, appareils et contrôle des droits.

use cloud_protocol::messages::{Access, Device, Devices, NewDevice, Right};
use cloud_protocol::{AccessToken, DeviceId, ErrorCode, LinkId, VaultId};

use super::{Account, DeviceEntry, Outcome, State, VaultEntry, unix_now};

/// Porteur du jeton d'une requête.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Caller {
    Owner {
        account: Account,
        device: Option<DeviceId>,
    },
    Link {
        vault: VaultId,
        link: LinkId,
        right: Right,
    },
}

/// Droit exigé sur un coffre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Need {
    Read,
    Write,
    Own,
}

impl Caller {
    /// Le compte du propriétaire ; un lien est refusé.
    pub(super) fn account(self) -> Outcome<Account> {
        match self {
            Self::Owner { account, .. } => Ok(account),
            Self::Link { .. } => Err(ErrorCode::Forbidden),
        }
    }

    fn may(self, need: Need) -> bool {
        match (self, need) {
            (Self::Owner { .. }, _) | (Self::Link { .. }, Need::Read) => true,
            (Self::Link { right, .. }, Need::Write) => right == Right::Write,
            (Self::Link { .. }, Need::Own) => false,
        }
    }

    pub(crate) fn describe(self) -> Access {
        match self {
            Self::Owner { device, .. } => Access::Owner { device },
            Self::Link { vault, right, .. } => Access::Link { vault, right },
        }
    }
}

impl State {
    pub(crate) fn caller(&self, token: Option<&AccessToken>) -> Outcome<Caller> {
        let hash = token.ok_or(ErrorCode::Unauthorized)?.hash();
        if let Some(account) = self.accounts.get(&hash) {
            return Ok(Caller::Owner {
                account: *account,
                device: None,
            });
        }
        if self.revoked_tokens.contains(&hash) {
            return Err(ErrorCode::Revoked);
        }
        let device = self
            .devices
            .iter()
            .find(|(_, device)| device.token == hash && !device.revoked)
            .map(|(id, device)| Caller::Owner {
                account: device.account,
                device: Some(*id),
            });
        let link = || {
            self.vaults.iter().find_map(|(vault, entry)| {
                let (link, found) = entry.links.iter().find(|(_, link)| link.token == hash)?;
                Some(Caller::Link {
                    vault: *vault,
                    link: *link,
                    right: found.right,
                })
            })
        };
        device.or_else(link).ok_or(ErrorCode::Unauthorized)
    }

    /// Le coffre, si l'appelant le voit et a le droit `need`.
    pub(super) fn vault(
        &mut self,
        caller: Caller,
        id: VaultId,
        need: Need,
    ) -> Outcome<&mut VaultEntry> {
        let entry = self.vaults.get_mut(&id).ok_or(ErrorCode::NotFound)?;
        let visible = match caller {
            Caller::Owner { account, .. } => entry.account == account,
            Caller::Link { vault, .. } => vault == id,
        };
        match (visible, caller.may(need)) {
            (false, _) => Err(ErrorCode::NotFound),
            (true, false) => Err(ErrorCode::Forbidden),
            (true, true) => Ok(entry),
        }
    }

    pub(crate) fn devices(&self, caller: Caller) -> Outcome<Devices> {
        let account = caller.account()?;
        let mut devices: Vec<Device> = self
            .devices
            .iter()
            .filter(|(_, device)| device.account == account && !device.revoked)
            .map(|(id, device)| Device {
                id: *id,
                label: device.label.clone(),
                created_at: device.created_at,
            })
            .collect();
        devices.sort_by_key(|device| (device.created_at, device.id));
        Ok(Devices { devices })
    }

    pub(crate) fn add_device(&mut self, caller: Caller, new: NewDevice) -> Outcome<()> {
        let account = caller.account()?;
        if let Some(known) = self.devices.get(&new.id) {
            let same = known.account == account && known.token == new.token_hash && !known.revoked;
            return if same { Ok(()) } else { Err(ErrorCode::Exists) };
        }
        let entry = DeviceEntry {
            account,
            token: new.token_hash,
            label: new.label,
            created_at: unix_now(),
            revoked: false,
        };
        self.devices.insert(new.id, entry);
        Ok(())
    }

    pub(crate) fn revoke_device(&mut self, caller: Caller, id: DeviceId) -> Outcome<()> {
        let account = caller.account()?;
        let device = self
            .devices
            .get_mut(&id)
            .filter(|device| device.account == account)
            .ok_or(ErrorCode::NotFound)?;
        device.revoked = true;
        Ok(())
    }
}
