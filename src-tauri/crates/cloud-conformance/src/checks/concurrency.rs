use std::collections::BTreeSet;

use anyhow::ensure;
use cloud_protocol::messages::PushStatus;

use crate::suite::{Suite, TestVault, object};

/// Envois lancés en même temps. Assez pour se croiser, sans gêner un petit hébergement.
const WRITERS: usize = 6;

/// Envois successifs de chacun.
const ROUNDS: usize = 5;

pub(super) async fn one_writer_wins(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    for _ in 0..ROUNDS {
        let id = object()?;
        let push = || suite.push_one(&vault, id, 0, b"x");
        let (a, b, c, d) = tokio::join!(push(), push(), push(), push());
        let mut winners = 0;
        for result in [a?, b?, c?, d?] {
            winners += usize::from(result.status == PushStatus::Ok);
        }
        ensure!(
            winners == 1,
            "{winners} écritures acceptées avec la même base"
        );
    }
    Ok(())
}

/// Pendant que plusieurs envois se croisent, un lecteur avance son curseur. Un `rev` rendu
/// lisible après un `rev` plus grand serait sauté pour toujours.
pub(super) async fn a_reader_misses_nothing(suite: &Suite) -> anyhow::Result<()> {
    let vault = suite.vault().await?;
    let done = std::sync::atomic::AtomicUsize::new(0);
    let writer = || async {
        let written = write_rounds(suite, &vault).await;
        done.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        written
    };
    let writers = async {
        let (a, b, c, d, e, f) =
            tokio::join!(writer(), writer(), writer(), writer(), writer(), writer());
        anyhow::Ok([a?, b?, c?, d?, e?, f?].concat())
    };
    let reader = async {
        let (mut seen, mut cursor) = (BTreeSet::new(), 0);
        loop {
            // Lu avant la page : la dernière page suit donc la dernière écriture
            let finished = done.load(std::sync::atomic::Ordering::SeqCst) == WRITERS;
            let page = suite.changes(&suite.owner, &vault, cursor).await?;
            seen.extend(page.changes.items.iter().map(|item| item.rev));
            cursor = page.changes.next;
            if finished && !page.changes.more {
                return anyhow::Ok(seen);
            }
        }
    };
    let (written, seen) = tokio::join!(writers, reader);
    let (written, seen) = (written?, seen?);
    let distinct: BTreeSet<u64> = written.iter().copied().collect();
    ensure!(distinct.len() == written.len(), "rev attribué deux fois");
    let missed: Vec<_> = distinct.difference(&seen).collect();
    ensure!(missed.is_empty(), "rev jamais lus : {missed:?}");
    Ok(())
}

async fn write_rounds(suite: &Suite, vault: &TestVault) -> anyhow::Result<Vec<u64>> {
    let mut revs = Vec::new();
    for _ in 0..ROUNDS {
        let result = suite.push_one(vault, object()?, 0, b"x").await?;
        ensure!(result.status == PushStatus::Ok, "reçu {result:?}");
        revs.push(result.rev);
    }
    Ok(revs)
}
