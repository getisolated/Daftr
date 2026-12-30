//! Contexte des vérifications : jetons, limites, et tout ce qui est à effacer ensuite.

use std::sync::{Mutex, PoisonError};

use anyhow::{Context, ensure};
use cloud_protocol::messages::{
    Empty, Info, Limits, NewLink, NewVault, PushItem, PushManifest, PushResult, PushResults, Right,
    VaultCreated,
};
use cloud_protocol::{
    AccessToken, DeviceId, Frame, LinkId, ObjectId, Opaque, PROTOCOL_VERSION, SERVICE_NAME,
    ServerAddress, VaultId,
};

use crate::api::{Answer, Api};

pub(crate) struct Suite {
    pub(crate) api: Api,
    pub(crate) owner: AccessToken,
    pub(crate) limits: Limits,
    other: Option<AccessToken>,
    created: Mutex<Vec<Created>>,
}

#[derive(Clone, Copy)]
enum Created {
    Vault(VaultId),
    Device(DeviceId),
}

/// Un coffre créé pour une vérification.
#[derive(Clone)]
pub(crate) struct TestVault {
    pub(crate) id: VaultId,
    pub(crate) epoch: String,
}

/// Un lien créé pour une vérification.
pub(crate) struct TestLink {
    pub(crate) id: LinkId,
    pub(crate) token: AccessToken,
}

impl Suite {
    pub(crate) async fn new(
        address: ServerAddress,
        owner: AccessToken,
        other: Option<AccessToken>,
    ) -> anyhow::Result<Self> {
        let api = Api::new(address)?;
        let info: Info = api.get(None, "/info").await?.ok()?;
        ensure!(info.service == SERVICE_NAME, "service inattendu");
        ensure!(info.protocol == PROTOCOL_VERSION, "version non gérée");
        ensure!(info.limits.is_valid(), "limites sous le minimum du contrat");
        Ok(Self {
            api,
            owner,
            limits: info.limits,
            other,
            created: Mutex::default(),
        })
    }

    pub(crate) fn has_other(&self) -> bool {
        self.other.is_some()
    }

    pub(crate) fn other(&self) -> anyhow::Result<&AccessToken> {
        self.other.as_ref().context("jeton du second compte absent")
    }

    /// Un coffre neuf.
    pub(crate) async fn vault(&self) -> anyhow::Result<TestVault> {
        let id = VaultId::from_bytes(random()?);
        let created: VaultCreated = self.create(id, b"owner-1").await?.ok()?;
        ensure!(created.created, "created vaut false pour un nouveau coffre");
        ensure!(created.generation == 1, "generation 1 attendue");
        Ok(TestVault {
            id,
            epoch: created.epoch,
        })
    }

    pub(crate) async fn create(&self, id: VaultId, keyring: &[u8]) -> anyhow::Result<Answer> {
        self.remember(Created::Vault(id));
        let body = NewVault {
            id,
            keyring: Opaque::new(keyring.to_vec()),
        };
        self.api.post(Some(&self.owner), "/vaults", &body).await
    }

    /// Un lien neuf vers `vault`, encore à la génération 1.
    pub(crate) async fn link(&self, vault: &TestVault, right: Right) -> anyhow::Result<TestLink> {
        let (link, body) = new_link(right)?;
        let path = format!("/vaults/{}/links", vault.id);
        let answer = self.api.post(Some(&self.owner), &path, &body).await?;
        answer.ok::<Empty>()?;
        Ok(link)
    }

    /// Envoie des objets (identifiant, `base`, octets) avec la génération 1.
    pub(crate) async fn push(
        &self,
        token: &AccessToken,
        vault: &TestVault,
        objects: &[(ObjectId, u64, &[u8])],
    ) -> anyhow::Result<Answer> {
        let (manifest, data) = manifest(&vault.epoch, 1, objects);
        let path = format!("/vaults/{}/objects", vault.id);
        self.api.post_data(token, &path, &manifest, data).await
    }

    /// Envoie un seul objet et rend son résultat.
    pub(crate) async fn push_one(
        &self,
        vault: &TestVault,
        id: ObjectId,
        base: u64,
        bytes: &[u8],
    ) -> anyhow::Result<PushResult> {
        let answer = self.push(&self.owner, vault, &[(id, base, bytes)]).await?;
        let results: PushResults = answer.ok()?;
        ensure!(results.results.len() == 1, "un résultat par objet attendu");
        ensure!(results.results[0].id == id, "résultat d'un autre objet");
        Ok(results.results[0])
    }

    pub(crate) async fn changes(
        &self,
        token: &AccessToken,
        vault: &TestVault,
        since: u64,
    ) -> anyhow::Result<Frame> {
        let path = format!("/vaults/{}/changes?since={since}", vault.id);
        self.api.get(Some(token), &path).await?.frame()
    }

    pub(crate) fn remember_device(&self, id: DeviceId) {
        self.remember(Created::Device(id));
    }

    fn remember(&self, created: Created) {
        let mut all = self.created.lock().unwrap_or_else(PoisonError::into_inner);
        all.push(created);
    }

    /// Efface ce qu'une vérification a créé. Un échec ne change pas son verdict : l'élément a
    /// pu être supprimé par la vérification elle-même.
    pub(crate) async fn clean_up(&self) {
        let created = {
            let mut all = self.created.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *all)
        };
        for item in created {
            let path = match item {
                Created::Vault(id) => format!("/vaults/{id}/delete"),
                Created::Device(id) => format!("/devices/{id}/revoke"),
            };
            let _ = self.api.post(Some(&self.owner), &path, &Empty {}).await;
        }
    }
}

pub(crate) fn new_link(right: Right) -> anyhow::Result<(TestLink, NewLink)> {
    let token = AccessToken::from_bytes(&random()?);
    let id = LinkId::from_bytes(random()?);
    let body = NewLink {
        id,
        token_hash: token.hash(),
        right,
        generation: 1,
        keyring: Opaque::new(b"link-1".to_vec()),
    };
    Ok((TestLink { id, token }, body))
}

pub(crate) fn manifest(
    epoch: &str,
    generation: u32,
    objects: &[(ObjectId, u64, &[u8])],
) -> (PushManifest, Vec<u8>) {
    let mut data = Vec::new();
    let items = objects
        .iter()
        .map(|(id, base, bytes)| {
            let offset = data.len() as u64;
            data.extend_from_slice(bytes);
            PushItem {
                id: *id,
                base: *base,
                offset,
                length: bytes.len() as u64,
            }
        })
        .collect();
    let manifest = PushManifest {
        epoch: epoch.to_owned(),
        generation,
        items,
    };
    (manifest, data)
}

pub(crate) fn random<const N: usize>() -> anyhow::Result<[u8; N]> {
    let mut bytes = [0_u8; N];
    getrandom::fill(&mut bytes)
        .map_err(|error| anyhow::anyhow!("aléa du système indisponible : {error}"))?;
    Ok(bytes)
}

pub(crate) fn object() -> anyhow::Result<ObjectId> {
    Ok(ObjectId::from_bytes(random()?))
}
