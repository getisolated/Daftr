use anyhow::ensure;
use cloud_protocol::messages::{Access, Devices, Empty, NewDevice, NewVault, Vaults};
use cloud_protocol::{AccessToken, DeviceId, ErrorCode, Opaque, TokenHash};

use crate::suite::{Suite, random};

pub(super) async fn bad_tokens_are_refused(suite: &Suite) -> anyhow::Result<()> {
    let unknown = AccessToken::from_bytes(&random()?);
    for path in ["/access", "/devices", "/vaults"] {
        for token in [None, Some(&unknown)] {
            let answer = suite.api.get(token, path).await?;
            answer.refused(ErrorCode::Unauthorized)?;
        }
    }
    Ok(())
}

pub(super) async fn the_setup_token_owns_the_account(suite: &Suite) -> anyhow::Result<()> {
    let access: Access = suite.api.get(Some(&suite.owner), "/access").await?.ok()?;
    ensure!(access == Access::Owner { device: None }, "reçu {access:?}");
    Ok(())
}

async fn add_device(suite: &Suite) -> anyhow::Result<(NewDevice, AccessToken)> {
    let token = AccessToken::from_bytes(&random()?);
    let device = NewDevice {
        id: DeviceId::from_bytes(random()?),
        token_hash: token.hash(),
        label: Opaque::new(b"label".to_vec()),
    };
    suite.remember_device(device.id);
    let answer = suite
        .api
        .post(Some(&suite.owner), "/devices", &device)
        .await?;
    answer.ok::<Empty>()?;
    Ok((device, token))
}

pub(super) async fn a_device_gets_its_token(suite: &Suite) -> anyhow::Result<()> {
    let (device, token) = add_device(suite).await?;
    let access: Access = suite.api.get(Some(&token), "/access").await?.ok()?;
    let expected = Access::Owner {
        device: Some(device.id),
    };
    ensure!(access == expected, "reçu {access:?}");

    let list: Devices = suite.api.get(Some(&token), "/devices").await?.ok()?;
    let listed = list.devices.iter().find(|entry| entry.id == device.id);
    ensure!(
        listed.is_some_and(|entry| entry.label == device.label),
        "appareil absent de la liste, ou nom modifié"
    );

    let replay = suite.api.post(Some(&suite.owner), "/devices", &device);
    replay.await?.ok::<Empty>()?;
    let stolen = NewDevice {
        token_hash: TokenHash::from_bytes(random()?),
        ..device
    };
    let answer = suite.api.post(Some(&suite.owner), "/devices", &stolen);
    answer.await?.refused(ErrorCode::Exists)
}

pub(super) async fn a_revoked_device_is_unauthorized(suite: &Suite) -> anyhow::Result<()> {
    let (device, token) = add_device(suite).await?;
    let path = format!("/devices/{}/revoke", device.id);
    let answer = suite.api.post(Some(&suite.owner), &path, &Empty {}).await?;
    answer.ok::<Empty>()?;
    // `revoked` effacerait des notes reçues : il est réservé aux liens
    let answer = suite.api.get(Some(&token), "/access").await?;
    answer.refused(ErrorCode::Unauthorized)?;

    let list: Devices = suite.api.get(Some(&suite.owner), "/devices").await?.ok()?;
    ensure!(
        list.devices.iter().all(|entry| entry.id != device.id),
        "appareil révoqué encore listé"
    );
    Ok(())
}

pub(super) async fn accounts_are_isolated(suite: &Suite) -> anyhow::Result<()> {
    let (vault, other) = (suite.vault().await?, suite.other()?);
    let list: Vaults = suite.api.get(Some(other), "/vaults").await?.ok()?;
    ensure!(
        list.vaults.iter().all(|entry| entry.id != vault.id),
        "coffre visible dans l'autre compte"
    );
    for path in ["changes?since=0", "keyring", "links", "members"] {
        let path = format!("/vaults/{}/{path}", vault.id);
        let answer = suite.api.get(Some(other), &path).await?;
        answer.refused(ErrorCode::NotFound)?;
    }
    let path = format!("/vaults/{}/delete", vault.id);
    let answer = suite.api.post(Some(other), &path, &Empty {}).await?;
    answer.refused(ErrorCode::NotFound)?;

    let taken = NewVault {
        id: vault.id,
        keyring: Opaque::default(),
    };
    let answer = suite.api.post(Some(other), "/vaults", &taken).await?;
    answer.refused(ErrorCode::Exists)
}
