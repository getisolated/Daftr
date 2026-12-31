//! Le serveur de test respecte le contrat, isolation des comptes comprise.

use cloud_conformance::{Verdict, run};
use cloud_test_server::{Config, TestServer};

#[tokio::test(flavor = "multi_thread")]
async fn the_test_server_conforms() {
    let server = TestServer::start(0, Config::default()).await.unwrap();
    let [owner, other] = server.setup_tokens() else {
        panic!("deux comptes attendus");
    };
    let outcomes = run(
        server.address().unwrap(),
        owner.clone(),
        Some(other.clone()),
    )
    .await
    .unwrap();

    let failures: Vec<_> = outcomes
        .iter()
        .filter(|outcome| outcome.verdict != Verdict::Passed)
        .collect();
    assert!(!outcomes.is_empty());
    assert!(failures.is_empty(), "{failures:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn isolation_is_reported_as_skipped_without_a_second_account() {
    let server = TestServer::start(0, Config::default()).await.unwrap();
    let owner = server.setup_tokens()[0].clone();
    let outcomes = run(server.address().unwrap(), owner, None).await.unwrap();
    let skipped = outcomes
        .iter()
        .filter(|outcome| outcome.verdict == Verdict::Skipped)
        .count();
    assert_eq!(skipped, 1);
}
