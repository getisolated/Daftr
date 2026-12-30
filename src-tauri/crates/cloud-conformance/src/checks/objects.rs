use std::collections::BTreeMap;

use anyhow::ensure;
use cloud_protocol::messages::{PushItem, PushResults, PushStatus};
use cloud_protocol::{ErrorCode, MAX_REV, ObjectId};

use crate::suite::{Suite, TestVault, manifest, object};

pub(super) async fn bytes_are_kept(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    // Toutes les valeurs d'octet, plus ce qu'un serveur pourrait prendre pour un séparateur
    let mut tricky: Vec<u8> = (0..=255).collect();
    tricky.extend_from_slice(b"\r\n--boundary--\r\n\0\0");
    let (first, second) = (object()?, object()?);
    let objects: [(ObjectId, u64, &[u8]); 2] = [(first, 0, &tricky), (second, 0, b"second")];
    let answer = suite.push(&suite.owner, &vault, &objects).await?;
    let results: PushResults = answer.ok()?;
    let order: Vec<_> = results.results.iter().map(|result| result.id).collect();
    ensure!(order == [first, second], "résultats dans un autre ordre");
    ensure!(
        results.results[0].rev < results.results[1].rev && results.results[1].rev <= MAX_REV,
        "rev non croissants, ou trop grands"
    );

    let page = suite.changes(&suite.owner, &vault, 0).await?;
    let read: Vec<_> = page
        .objects()
        .map(|(item, bytes)| (item.id, bytes))
        .collect();
    ensure!(
        read == [(first, tricky.as_slice()), (second, b"second")],
        "octets modifiés"
    );
    ensure!(page.changes.epoch == vault.epoch, "epoch différent");
    Ok(())
}

pub(super) async fn a_wrong_base_conflicts(suite: &Suite) -> anyhow::Result<()> {
    let (vault, id) = (suite.vault().await?, object()?);
    let absent = suite.push_one(&vault, id, 5, b"x").await?;
    ensure!(
        (absent.status, absent.rev) == (PushStatus::Conflict, 0),
        "objet absent : reçu {absent:?}"
    );
    let first = suite.push_one(&vault, id, 0, b"one").await?;
    ensure!(first.status == PushStatus::Ok, "reçu {first:?}");
    let blind = suite.push_one(&vault, id, 0, b"blind").await?;
    ensure!(
        (blind.status, blind.rev) == (PushStatus::Conflict, first.rev),
        "écriture sans avoir lu : reçu {blind:?}"
    );
    let page = suite.changes(&suite.owner, &vault, 0).await?;
    let read: Vec<_> = page.objects().map(|(_, bytes)| bytes).collect();
    ensure!(read == [b"one"], "un conflit a modifié l'objet");
    Ok(())
}

pub(super) async fn items_are_independent(suite: &Suite) -> anyhow::Result<()> {
    let (vault, refused, accepted) = (suite.vault().await?, object()?, object()?);
    let objects: [(ObjectId, u64, &[u8]); 2] = [(refused, 9, b"a"), (accepted, 0, b"b")];
    let answer = suite.push(&suite.owner, &vault, &objects).await?;
    let results: PushResults = answer.ok()?;
    let statuses: Vec<_> = results.results.iter().map(|result| result.status).collect();
    ensure!(
        statuses == [PushStatus::Conflict, PushStatus::Ok],
        "reçu {statuses:?}"
    );
    Ok(())
}

pub(super) async fn only_the_last_version_is_listed(suite: &Suite) -> anyhow::Result<()> {
    let (vault, moved, still) = (suite.vault().await?, object()?, object()?);
    let first = suite.push_one(&vault, moved, 0, b"v1").await?;
    let other = suite.push_one(&vault, still, 0, b"x").await?;
    let last = suite.push_one(&vault, moved, first.rev, b"v2").await?;

    let page = suite.changes(&suite.owner, &vault, 0).await?;
    let read: Vec<_> = page
        .objects()
        .map(|(item, bytes)| (item.rev, bytes))
        .collect();
    ensure!(
        read == [(other.rev, &b"x"[..]), (last.rev, b"v2")],
        "versions ou ordre inattendus"
    );
    ensure!(
        page.changes.next == last.rev && !page.changes.more,
        "curseur"
    );
    let rest = suite.changes(&suite.owner, &vault, other.rev).await?;
    ensure!(rest.changes.items.len() == 1, "since n'est pas exclusif");
    let nothing = suite.changes(&suite.owner, &vault, last.rev).await?;
    ensure!(
        nothing.changes.items.is_empty() && nothing.changes.next == last.rev,
        "page finale inattendue"
    );
    Ok(())
}

pub(super) async fn an_empty_object_is_accepted(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let result = suite.push_one(&vault, object()?, 0, b"").await?;
    ensure!(result.status == PushStatus::Ok, "reçu {result:?}");
    let page = suite.changes(&suite.owner, &vault, 0).await?;
    ensure!(page.changes.items.len() == 1, "objet vide absent");
    Ok(())
}

pub(super) async fn a_cursor_ahead_reveals_a_rollback(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let empty = suite.changes(&suite.owner, &vault, 0).await?;
    ensure!(empty.changes.next == 0, "coffre vide : next vaut 0");
    let written = suite.push_one(&vault, object()?, 0, b"x").await?;
    let page = suite
        .changes(&suite.owner, &vault, written.rev + 100)
        .await?;
    ensure!(
        page.changes.items.is_empty() && page.changes.next == written.rev,
        "next devrait être le dernier rev du coffre"
    );
    Ok(())
}

pub(super) async fn epoch_and_generation_are_checked(suite: &Suite) -> anyhow::Result<()> {
    let (vault, id) = (suite.vault().await?, object()?);
    let path = format!("/vaults/{}/objects", vault.id);
    let cases = [
        ("autre", 1, ErrorCode::EpochChanged),
        (vault.epoch.as_str(), 0, ErrorCode::StaleKey),
        (vault.epoch.as_str(), 2, ErrorCode::StaleKey),
    ];
    for (epoch, generation, expected) in cases {
        let (body, data) = manifest(epoch, generation, &[(id, 0, b"x")]);
        let answer = suite.api.post_data(&suite.owner, &path, &body, data);
        answer.await?.refused(expected)?;
    }
    assert_untouched(suite, &vault).await
}

pub(super) async fn incoherent_batches_are_refused(suite: &Suite) -> anyhow::Result<()> {
    let (vault, id, good) = (suite.vault().await?, object()?, object()?);
    let path = format!("/vaults/{}/objects", vault.id);
    let item = |id, offset, length| PushItem {
        id,
        base: 0,
        offset,
        length,
    };
    let batches = [
        vec![],
        vec![item(id, 0, 1), item(id, 0, 1)],
        vec![item(good, 0, 1), item(id, 0, 4)],
        vec![item(good, 0, 1), item(id, u64::MAX, 2)],
    ];
    for items in batches {
        let (mut body, _) = manifest(&vault.epoch, 1, &[]);
        body.items = items;
        let answer = suite
            .api
            .post_data(&suite.owner, &path, &body, b"abc".to_vec());
        answer.await?.refused(ErrorCode::Invalid)?;
    }
    assert_untouched(suite, &vault).await
}

async fn assert_untouched(suite: &Suite, vault: &TestVault) -> anyhow::Result<()> {
    let page = suite.changes(&suite.owner, vault, 0).await?;
    ensure!(
        page.changes.items.is_empty(),
        "une requête refusée a modifié le coffre"
    );
    Ok(())
}

pub(super) async fn oversized_objects_are_reported(suite: &Suite) -> anyhow::Result<()> {
    let limit = usize::try_from(suite.limits.object)?;
    if suite.limits.request <= suite.limits.object {
        // Un tel objet ne tient pas dans une requête : rien à vérifier
        return Ok(());
    }
    let (vault, big, small) = (suite.vault().await?, object()?, object()?);
    let bytes = vec![7; limit + 1];
    let result = suite.push_one(&vault, big, 0, &bytes).await?;
    ensure!(result.status == PushStatus::TooLarge, "reçu {result:?}");
    let result = suite.push_one(&vault, small, 0, &bytes[..limit]).await?;
    ensure!(
        result.status == PushStatus::Ok,
        "taille maximale : {result:?}"
    );
    Ok(())
}

pub(super) async fn pages_cover_everything(suite: &Suite) -> anyhow::Result<()> {
    const OBJECTS: usize = 12;

    let vault = suite.vault().await?;
    let bytes = vec![1_u8; usize::try_from(suite.limits.object.min(1024 * 1024))?];
    let mut expected = BTreeMap::new();
    for _ in 0..OBJECTS {
        let id = object()?;
        let result = suite.push_one(&vault, id, 0, &bytes).await?;
        expected.insert(result.rev, id);
    }

    let (mut read, mut cursor) = (BTreeMap::new(), 0);
    loop {
        let page = suite.changes(&suite.owner, &vault, cursor).await?;
        let revs: Vec<u64> = page.changes.items.iter().map(|item| item.rev).collect();
        ensure!(revs.is_sorted(), "page non triée");
        read.extend(page.changes.items.iter().map(|item| (item.rev, item.id)));
        if !page.changes.more {
            break;
        }
        ensure!(
            revs.last() == Some(&page.changes.next) && page.changes.next > cursor,
            "page intermédiaire vide, ou next incohérent"
        );
        cursor = page.changes.next;
    }
    ensure!(read == expected, "objets perdus ou en trop");
    Ok(())
}
