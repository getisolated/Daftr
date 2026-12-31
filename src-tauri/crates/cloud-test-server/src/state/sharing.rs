//! Liens de partage, révocation avec changement de clé, personnes entrées par un lien.

use std::collections::{HashMap, HashSet};

use cloud_protocol::messages::{Join, Leave, Link, Links, Member, Members, NewLink, RevokeLinks};
use cloud_protocol::{ErrorCode, LinkId, VaultId};

use super::{Caller, LinkEntry, MemberEntry, Need, Outcome, State, VaultEntry, unix_now};

impl State {
    pub(crate) fn links(&mut self, caller: Caller, id: VaultId) -> Outcome<Links> {
        let vault = self.vault(caller, id, Need::Own)?;
        let links = vault
            .links
            .iter()
            .map(|(id, link)| Link {
                id: *id,
                right: link.right,
                created_at: link.created_at,
            })
            .collect();
        Ok(Links { links })
    }

    pub(crate) fn add_link(&mut self, caller: Caller, id: VaultId, new: NewLink) -> Outcome<()> {
        let taken = self.link_is_taken(id, &new);
        let vault = self.vault(caller, id, Need::Own)?;
        if taken {
            return Err(ErrorCode::Exists);
        }
        if vault.links.contains_key(&new.id) {
            return Ok(());
        }
        if new.generation != vault.generation {
            return Err(ErrorCode::StaleKey);
        }
        let entry = LinkEntry {
            token: new.token_hash,
            right: new.right,
            keyring: new.keyring,
            created_at: unix_now(),
        };
        vault.links.insert(new.id, entry);
        Ok(())
    }

    /// L'identifiant a déjà servi, à un lien révoqué ou à un lien différent.
    fn link_is_taken(&self, vault: VaultId, new: &NewLink) -> bool {
        let differs = |id: &VaultId, link: &LinkEntry| *id != vault || link.token != new.token_hash;
        self.revoked_links.contains(&new.id)
            || self
                .vaults
                .iter()
                .filter_map(|(id, entry)| entry.links.get(&new.id).map(|link| (id, link)))
                .any(|(id, link)| differs(id, link))
    }

    pub(crate) fn revoke_links(
        &mut self,
        caller: Caller,
        id: VaultId,
        request: RevokeLinks,
    ) -> Outcome<()> {
        let vault = self.vault(caller, id, Need::Own)?;
        vault.check_revocation(&request)?;

        let mut tokens = Vec::new();
        for link in &request.links {
            tokens.extend(vault.links.remove(link).map(|link| link.token));
        }
        let mut keyrings: HashMap<_, _> = request
            .keyrings
            .into_iter()
            .map(|entry| (entry.link, entry.keyring))
            .collect();
        for (id, link) in &mut vault.links {
            link.keyring = keyrings.remove(id).unwrap_or_default();
        }
        vault.keyring = request.keyring;
        vault.generation = request.generation;
        let active = &vault.links;
        vault
            .members
            .retain(|_, member| active.contains_key(&member.link));

        self.revoked_links.extend(request.links);
        self.revoked_tokens.extend(tokens);
        Ok(())
    }

    pub(crate) fn members(&mut self, caller: Caller, id: VaultId) -> Outcome<Members> {
        let vault = self.vault(caller, id, Need::Own)?;
        let members = vault
            .members
            .iter()
            .map(|(id, member)| Member {
                id: *id,
                link: member.link,
                name: member.name.clone(),
                joined_at: member.joined_at,
            })
            .collect();
        Ok(Members { members })
    }

    pub(crate) fn join(&mut self, caller: Caller, id: VaultId, join: Join) -> Outcome<()> {
        let vault = self.vault(caller, id, Need::Read)?;
        let Caller::Link { link, .. } = caller else {
            return Err(ErrorCode::Forbidden);
        };
        let known = vault.members.get(&join.member);
        if known.is_some_and(|member| member.link != link) {
            return Err(ErrorCode::Exists);
        }
        let entry = MemberEntry {
            link,
            name: join.name,
            joined_at: known.map_or_else(unix_now, |member| member.joined_at),
        };
        vault.members.insert(join.member, entry);
        Ok(())
    }

    pub(crate) fn leave(&mut self, caller: Caller, id: VaultId, leave: Leave) -> Outcome<()> {
        let vault = self.vault(caller, id, Need::Read)?;
        let Caller::Link { link, .. } = caller else {
            return Err(ErrorCode::Forbidden);
        };
        vault
            .members
            .retain(|member, entry| *member != leave.member || entry.link != link);
        Ok(())
    }
}

impl VaultEntry {
    fn check_revocation(&self, request: &RevokeLinks) -> Outcome<()> {
        if Some(request.generation) != self.generation.checked_add(1) {
            return Err(ErrorCode::StaleKey);
        }
        let revoked: HashSet<LinkId> = request.links.iter().copied().collect();
        let renewed: HashSet<LinkId> = request.keyrings.iter().map(|entry| entry.link).collect();
        let active: HashSet<LinkId> = self.links.keys().copied().collect();

        let distinct =
            revoked.len() == request.links.len() && renewed.len() == request.keyrings.len();
        let covers_all = revoked.is_disjoint(&renewed) && &revoked | &renewed == active;
        if distinct && covers_all && !revoked.is_empty() {
            Ok(())
        } else {
            Err(ErrorCode::LinksChanged)
        }
    }
}
