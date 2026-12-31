use anyhow::ensure;
use cloud_protocol::messages::{Empty, Join, Leave, Member, Members, RevokeLinks, Right};
use cloud_protocol::{AccessToken, ErrorCode, MemberId, Opaque};

use crate::suite::{Suite, TestVault, random};

pub(super) async fn members_are_listed(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let link = suite.link(&vault, Right::Read).await?;
    let guest = MemberId::from_bytes(random()?);
    join(suite, &link.token, &vault, guest, b"old").await?;
    join(suite, &link.token, &vault, guest, b"new").await?;
    let listed = members(suite, &vault).await?;
    ensure!(
        listed.len() == 1
            && (listed[0].id, listed[0].link) == (guest, link.id)
            && listed[0].name.as_bytes() == b"new",
        "reçu {listed:?}"
    );

    let owner = join_request(suite, &suite.owner, &vault, guest, b"x").await?;
    owner.refused(ErrorCode::Forbidden)?;

    let body = RevokeLinks {
        links: vec![link.id],
        generation: 2,
        keyring: Opaque::default(),
        keyrings: vec![],
    };
    let path = format!("/vaults/{}/links/revoke", vault.id);
    let answer = suite.api.post(Some(&suite.owner), &path, &body).await?;
    answer.ok::<Empty>()?;
    ensure!(
        members(suite, &vault).await?.is_empty(),
        "personne encore listée après la révocation de son lien"
    );
    Ok(())
}

pub(super) async fn a_link_only_removes_its_members(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let mine = suite.link(&vault, Right::Read).await?;
    let theirs = suite.link(&vault, Right::Read).await?;
    let guest = MemberId::from_bytes(random()?);
    join(suite, &mine.token, &vault, guest, b"guest").await?;

    let path = format!("/vaults/{}/leave", vault.id);
    let body = Leave { member: guest };
    for (token, left) in [(&theirs.token, 1), (&mine.token, 0)] {
        let answer = suite.api.post(Some(token), &path, &body).await?;
        answer.ok::<Empty>()?;
        let count = members(suite, &vault).await?.len();
        ensure!(count == left, "{count} personne(s) au lieu de {left}");
    }
    Ok(())
}

async fn join(
    suite: &Suite,
    token: &AccessToken,
    vault: &TestVault,
    member: MemberId,
    name: &[u8],
) -> anyhow::Result<()> {
    let answer = join_request(suite, token, vault, member, name).await?;
    answer.ok::<Empty>()?;
    Ok(())
}

async fn join_request(
    suite: &Suite,
    token: &AccessToken,
    vault: &TestVault,
    member: MemberId,
    name: &[u8],
) -> anyhow::Result<crate::api::Answer> {
    let body = Join {
        member,
        name: Opaque::new(name.to_vec()),
    };
    let path = format!("/vaults/{}/join", vault.id);
    suite.api.post(Some(token), &path, &body).await
}

async fn members(suite: &Suite, vault: &TestVault) -> anyhow::Result<Vec<Member>> {
    let path = format!("/vaults/{}/members", vault.id);
    let members: Members = suite.api.get(Some(&suite.owner), &path).await?.ok()?;
    Ok(members.members)
}
