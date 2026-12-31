//! `CLOUD_TOKEN=… [CLOUD_OTHER_TOKEN=…] cargo run -p cloud-conformance -- <adresse>`

use std::process::ExitCode;

use anyhow::{Context, bail};
use cloud_conformance::{Verdict, run};
use cloud_protocol::{AccessToken, ServerAddress};

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [address] = arguments.as_slice() else {
        bail!("usage : cloud-conformance <adresse du serveur>");
    };
    let owner = token("CLOUD_TOKEN")?.context("variable CLOUD_TOKEN absente")?;
    let other = token("CLOUD_OTHER_TOKEN")?;

    let outcomes = run(ServerAddress::parse(address)?, owner, other).await?;
    let mut failures = 0;
    for outcome in &outcomes {
        match &outcome.verdict {
            Verdict::Passed => println!("ok      {}", outcome.name),
            Verdict::Skipped => println!("ignoré  {} (CLOUD_OTHER_TOKEN absent)", outcome.name),
            Verdict::Failed(reason) => {
                failures += 1;
                println!("ÉCHEC   {}\n        {reason}", outcome.name);
            }
        }
    }
    println!("\n{} vérifications, {failures} échec(s)", outcomes.len());
    Ok(if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Les jetons passent par l'environnement : la ligne de commande reste dans l'historique.
fn token(variable: &str) -> anyhow::Result<Option<AccessToken>> {
    let Ok(text) = std::env::var(variable) else {
        return Ok(None);
    };
    let token = AccessToken::parse(&text).with_context(|| format!("{variable} invalide"))?;
    Ok(Some(token))
}
