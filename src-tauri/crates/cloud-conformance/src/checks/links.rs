use anyhow::ensure;
use cloud_protocol::messages::{
    Access, Empty, Keyring, LinkKeyring, Links, PushResults, PushStatus, RevokeLinks, Right,
};
use cloud_protocol::{AccessToken, ErrorCode, LinkId, Opaque};

use crate::api::Answer;
use crate::suite::{Suite, TestVault, manifest, new_link, object, random};

pub(super) async fn a_link_opens_one_vault(suite: &Suite) -> anyhow::Result<()> {
    let (vault, private) = (suite.vault().await?, suite.vault().await?);
    let link = suite.link(&vault, Right::Read).await?;
    let access: Access = suite.api.get(Some(&link.token), "/access").await?.ok()?;
    let expected = Access::Link {
        vault: vault.id,
        right: Right::Read,
    };
    ensure!(access == expected, "reçu {access:?}");
    let keyring = keyring(suite, &link.token, &vault).await?;
    ensure!(
        keyring.keyring.as_bytes() == b"link-1" && keyring.generation == 1,
        "le lien ne reçoit pas son propre trousseau"
    );
    suite.changes(&link.token, &vault, 0).await?;

    for route in ["changes?since=0", "keyring"] {
        let path = format!("/vaults/{}/{route}", private.id);
        let answer = suite.api.get(Some(&link.token), &path).await?;
        answer.refused(ErrorCode::NotFound)?;
    }
    Ok(())
}

pub(super) async fn a_read_link_cannot_write(suite: &Suite) -> anyhow::Result<()> {
    let (vault, id) = (suite.vault().await?, object()?);
    let reader = suite.link(&vault, Right::Read).await?;
    let writer = suite.link(&vault, Right::Write).await?;
    let answer = suite.push(&reader.token, &vault, &[(id, 0, b"x")]).await?;
    answer.refused(ErrorCode::Forbidden)?;
    let answer = suite.push(&writer.token, &vault, &[(id, 0, b"x")]).await?;
    let results: PushResults = answer.ok()?;
    ensure!(
        results.results.first().map(|result| result.status) == Some(PushStatus::Ok),
        "un lien en modification n'écrit pas"
    );
    Ok(())
}

pub(super) async fn a_link_is_not_an_owner(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let link = suite.link(&vault, Right::Write).await?;
    let (links, members) = (
        format!("/vaults/{}/links", vault.id),
        format!("/vaults/{}/members", vault.id),
    );
    for path in ["/devices", "/vaults", &links, &members] {
        let answer = suite.api.get(Some(&link.token), path).await?;
        answer.refused(ErrorCode::Forbidden)?;
    }
    let path = format!("/vaults/{}/delete", vault.id);
    let answer = suite.api.post(Some(&link.token), &path, &Empty {}).await?;
    answer.refused(ErrorCode::Forbidden)?;
    let (_, body) = new_link(Right::Write)?;
    let answer = suite.api.post(Some(&link.token), &links, &body).await?;
    answer.refused(ErrorCode::Forbidden)?;
    let answer = revoke(suite, &link.token, &vault, &[link.id], 2, &[]).await?;
    answer.refused(ErrorCode::Forbidden)
}

pub(super) async fn creation_can_be_replayed(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let path = format!("/vaults/{}/links", vault.id);
    let (_, body) = new_link(Right::Read)?;
    for _ in 0..2 {
        let answer = suite.api.post(Some(&suite.owner), &path, &body).await?;
        answer.ok::<Empty>()?;
    }
    ensure!(links(suite, &vault).await?.len() == 1, "lien en double");

    let mut stolen = body.clone();
    stolen.token_hash = new_link(Right::Read)?.1.token_hash;
    let answer = suite.api.post(Some(&suite.owner), &path, &stolen).await?;
    answer.refused(ErrorCode::Exists)?;
    let (_, mut stale) = new_link(Right::Read)?;
    stale.generation = 2;
    let answer = suite.api.post(Some(&suite.owner), &path, &stale).await?;
    answer.refused(ErrorCode::StaleKey)
}

pub(super) async fn revocation_rotates_the_key(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let revoked = suite.link(&vault, Right::Write).await?;
    let kept = suite.link(&vault, Right::Write).await?;
    let answer = revoke(suite, &suite.owner, &vault, &[revoked.id], 2, &[kept.id]).await?;
    answer.ok::<Empty>()?;

    let changes = format!("/vaults/{}/changes?since=0", vault.id);
    for path in ["/access", &changes] {
        let answer = suite.api.get(Some(&revoked.token), path).await?;
        answer.refused(ErrorCode::Revoked)?;
    }
    for (token, expected) in [(&suite.owner, &b"owner-2"[..]), (&kept.token, b"link-2")] {
        let keyring = keyring(suite, token, &vault).await?;
        ensure!(
            keyring.generation == 2 && keyring.keyring.as_bytes() == expected,
            "trousseau non remplacé"
        );
    }
    let left: Vec<_> = links(suite, &vault).await?;
    ensure!(left == [kept.id], "liens restants : {left:?}");

    let id = object()?;
    let answer = suite.push(&kept.token, &vault, &[(id, 0, b"x")]).await?;
    answer.refused(ErrorCode::StaleKey)?;
    let (body, data) = manifest(&vault.epoch, 2, &[(id, 0, b"x")]);
    let path = format!("/vaults/{}/objects", vault.id);
    let answer = suite.api.post_data(&kept.token, &path, &body, data).await?;
    answer.ok::<PushResults>()?;
    reused_link_is_refused(suite, &vault, revoked.id).await
}

async fn reused_link_is_refused(
    suite: &Suite,
    vault: &TestVault,
    id: LinkId,
) -> anyhow::Result<()> {
    let (_, mut body) = new_link(Right::Read)?;
    (body.id, body.generation) = (id, 2);
    let path = format!("/vaults/{}/links", vault.id);
    let answer = suite.api.post(Some(&suite.owner), &path, &body).await?;
    answer.refused(ErrorCode::Exists)
}

pub(super) async fn a_partial_revocation_is_refused(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let a = suite.link(&vault, Right::Read).await?;
    let b = suite.link(&vault, Right::Read).await?;
    let unknown = LinkId::from_bytes(random()?);
    let cases: [(&[LinkId], u32, &[LinkId], ErrorCode); 6] = [
        (&[a.id], 2, &[], ErrorCode::LinksChanged),
        (&[a.id], 2, &[a.id, b.id], ErrorCode::LinksChanged),
        (&[a.id], 2, &[b.id, unknown], ErrorCode::LinksChanged),
        (&[unknown], 2, &[a.id, b.id], ErrorCode::LinksChanged),
        (&[a.id], 1, &[b.id], ErrorCode::StaleKey),
        (&[a.id], 3, &[b.id], ErrorCode::StaleKey),
    ];
    for (revoked, generation, renewed, expected) in cases {
        let answer = revoke(suite, &suite.owner, &vault, revoked, generation, renewed).await?;
        answer.refused(expected)?;
    }
    for link in [&a, &b] {
        let keyring = keyring(suite, &link.token, &vault).await?;
        ensure!(
            keyring.generation == 1 && keyring.keyring.as_bytes() == b"link-1",
            "une révocation refusée a modifié le coffre"
        );
    }
    Ok(())
}

pub(super) async fn deleting_a_vault_revokes_its_links(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let link = suite.link(&vault, Right::Read).await?;
    let path = format!("/vaults/{}/delete", vault.id);
    let answer = suite.api.post(Some(&suite.owner), &path, &Empty {}).await?;
    answer.ok::<Empty>()?;
    let answer = suite.api.get(Some(&link.token), "/access").await?;
    answer.refused(ErrorCode::Revoked)
}

async fn links(suite: &Suite, vault: &TestVault) -> anyhow::Result<Vec<LinkId>> {
    let path = format!("/vaults/{}/links", vault.id);
    let links: Links = suite.api.get(Some(&suite.owner), &path).await?.ok()?;
    Ok(links.links.iter().map(|link| link.id).collect())
}

async fn keyring(suite: &Suite, token: &AccessToken, vault: &TestVault) -> anyhow::Result<Keyring> {
    let path = format!("/vaults/{}/keyring", vault.id);
    suite.api.get(Some(token), &path).await?.ok()
}

async fn revoke(
    suite: &Suite,
    token: &AccessToken,
    vault: &TestVault,
    revoked: &[LinkId],
    generation: u32,
    renewed: &[LinkId],
) -> anyhow::Result<Answer> {
    let keyrings = renewed.iter().map(|link| LinkKeyring {
        link: *link,
        keyring: Opaque::new(b"link-2".to_vec()),
    });
    let body = RevokeLinks {
        links: revoked.to_vec(),
        generation,
        keyring: Opaque::new(b"owner-2".to_vec()),
        keyrings: keyrings.collect(),
    };
    let path = format!("/vaults/{}/links/revoke", vault.id);
    suite.api.post(Some(token), &path, &body).await
}
