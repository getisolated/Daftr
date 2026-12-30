use anyhow::ensure;
use cloud_protocol::messages::{Empty, Keyring, VaultCreated, Vaults};
use cloud_protocol::{ErrorCode, VaultId};
use serde_json::json;

use crate::suite::{Suite, object};

pub(super) async fn creation_is_idempotent(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    ensure!(
        (1..=64).contains(&vault.epoch.len()),
        "epoch vide ou trop long"
    );
    let again: VaultCreated = suite.create(vault.id, b"owner-other").await?.ok()?;
    ensure!(!again.created, "created vaut true pour un coffre existant");
    ensure!(again.epoch == vault.epoch, "epoch modifié");

    let path = format!("/vaults/{}/keyring", vault.id);
    let keyring: Keyring = suite.api.get(Some(&suite.owner), &path).await?.ok()?;
    ensure!(
        keyring.keyring.as_bytes() == b"owner-1",
        "trousseau remplacé"
    );
    let list: Vaults = suite.api.get(Some(&suite.owner), "/vaults").await?.ok()?;
    let listed = list.vaults.iter().filter(|entry| entry.id == vault.id);
    ensure!(
        listed.count() == 1,
        "coffre absent de la liste, ou en double"
    );
    Ok(())
}

pub(super) async fn a_deleted_vault_can_be_recreated(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    suite.push_one(&vault, object()?, 0, b"old").await?;
    let path = format!("/vaults/{}/delete", vault.id);
    let answer = suite.api.post(Some(&suite.owner), &path, &Empty {}).await?;
    answer.ok::<Empty>()?;
    let changes = format!("/vaults/{}/changes?since=0", vault.id);
    let answer = suite.api.get(Some(&suite.owner), &changes).await?;
    answer.refused(ErrorCode::NotFound)?;

    let again: VaultCreated = suite.create(vault.id, b"owner-1").await?.ok()?;
    ensure!(again.created, "coffre supprimé encore présent");
    ensure!(again.epoch != vault.epoch, "epoch réutilisé");
    let page = suite.changes(&suite.owner, &vault, 0).await?;
    ensure!(page.changes.items.is_empty(), "anciens objets revenus");
    Ok(())
}

pub(super) async fn malformed_identifiers_are_refused(suite: &Suite) -> anyhow::Result<()> {
    let upper = VaultId::from_bytes([0xab; 16]).to_string().to_uppercase();
    for id in ["zz", &upper] {
        let body = json!({ "id": id, "keyring": "" });
        let answer = suite.api.post(Some(&suite.owner), "/vaults", &body).await?;
        answer.refused(ErrorCode::Invalid)?;
    }
    let body = json!({ "keyring": "" });
    let answer = suite.api.post(Some(&suite.owner), "/vaults", &body).await?;
    answer.refused(ErrorCode::Invalid)
}
