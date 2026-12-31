//! Suite de conformité du contrat cloud (`docs/sync/contrat-cloud.md`, §8), en boîte noire :
//! elle ne parle au serveur que par HTTP et ne touche qu'à ce qu'elle a créé.

mod api;
mod checks;
mod suite;

use anyhow::Context;
use cloud_protocol::{AccessToken, ServerAddress};

use suite::Suite;

/// Issue d'une vérification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Le serveur respecte la règle.
    Passed,
    /// Il ne la respecte pas, avec l'écart constaté.
    Failed(String),
    /// Non vérifiée : il manque le jeton d'un second compte.
    Skipped,
}

/// Résultat d'une vérification.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// Règle vérifiée.
    pub name: &'static str,
    /// Issue.
    pub verdict: Verdict,
}

/// Vérifie le serveur `address`. `owner` et `other` sont les jetons d'installation de deux
/// comptes différents ; sans `other`, l'isolation des comptes n'est pas vérifiée.
///
/// Rend une erreur seulement si `GET /info` ne répond pas comme un serveur compatible.
pub async fn run(
    address: ServerAddress,
    owner: AccessToken,
    other: Option<AccessToken>,
) -> anyhow::Result<Vec<Outcome>> {
    let suite = Suite::new(address, owner, other)
        .await
        .context("ce n'est pas un serveur compatible")?;
    let mut outcomes = Vec::new();
    for check in checks::all() {
        let verdict = if check.needs_other && !suite.has_other() {
            Verdict::Skipped
        } else {
            match (check.run)(&suite).await {
                Ok(()) => Verdict::Passed,
                Err(error) => Verdict::Failed(format!("{error:#}")),
            }
        };
        suite.clean_up().await;
        outcomes.push(Outcome {
            name: check.name,
            verdict,
        });
    }
    Ok(outcomes)
}
