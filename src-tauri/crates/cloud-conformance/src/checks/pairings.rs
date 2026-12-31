use std::time::Duration;

use anyhow::ensure;
use cloud_protocol::messages::{
    Empty, MAX_PAIRING_TTL, NewPairing, PairingAnswer, PairingRequest, PairingState, PairingStatus,
};
use cloud_protocol::{AccessToken, ErrorCode, Opaque, PairingId};

use crate::api::Answer;
use crate::suite::{Suite, random};

struct TestPairing {
    path: String,
    device: AccessToken,
}

async fn pairing(suite: &Suite, ttl: u64) -> anyhow::Result<TestPairing> {
    let device = AccessToken::from_bytes(&random()?);
    let id = PairingId::from_bytes(random()?);
    let body = NewPairing {
        id,
        token_hash: device.hash(),
        ttl,
    };
    let answer = suite
        .api
        .post(Some(&suite.owner), "/pairings", &body)
        .await?;
    answer.ok::<Empty>()?;
    Ok(TestPairing {
        path: format!("/pairings/{id}"),
        device,
    })
}

impl TestPairing {
    async fn status(&self, suite: &Suite, token: &AccessToken) -> anyhow::Result<PairingStatus> {
        suite.api.get(Some(token), &self.path).await?.ok()
    }

    async fn request(&self, suite: &Suite, request: &[u8]) -> anyhow::Result<Answer> {
        let body = PairingRequest {
            request: Opaque::new(request.to_vec()),
        };
        let path = format!("{}/request", self.path);
        suite.api.post(Some(&self.device), &path, &body).await
    }

    async fn answer(
        &self,
        suite: &Suite,
        token: &AccessToken,
        answer: Option<&[u8]>,
    ) -> anyhow::Result<Answer> {
        let body = PairingAnswer {
            accept: answer.is_some(),
            answer: answer.map(|bytes| Opaque::new(bytes.to_vec())),
        };
        let path = format!("{}/answer", self.path);
        suite.api.post(Some(token), &path, &body).await
    }

    async fn expect(
        &self,
        suite: &Suite,
        token: &AccessToken,
        state: PairingState,
    ) -> anyhow::Result<PairingStatus> {
        let status = self.status(suite, token).await?;
        ensure!(status.state == state, "{state:?} attendu, reçu {status:?}");
        Ok(status)
    }
}

pub(super) async fn an_accepted_pairing_delivers(suite: &Suite) -> anyhow::Result<()> {
    let pairing = pairing(suite, 60).await?;
    let owner = &suite.owner;
    pairing.expect(suite, owner, PairingState::Waiting).await?;
    let early = pairing.answer(suite, owner, Some(b"config")).await?;
    early.refused(ErrorCode::InvalidState)?;

    // La même demande renvoyée après une réponse perdue n'est pas une deuxième demande
    for _ in 0..2 {
        let answer = pairing.request(suite, b"phone").await?;
        answer.ok::<Empty>()?;
    }
    let seen = pairing
        .expect(suite, owner, PairingState::Requested)
        .await?;
    ensure!(
        seen.request == Some(Opaque::new(b"phone".to_vec())),
        "demande modifiée"
    );
    let by_device = pairing.answer(suite, &pairing.device, Some(b"x")).await?;
    by_device.refused(ErrorCode::Forbidden)?;

    let answer = pairing.answer(suite, owner, Some(b"config")).await?;
    answer.ok::<Empty>()?;
    for _ in 0..2 {
        let status = pairing.expect(suite, &pairing.device, PairingState::Accepted);
        ensure!(
            status.await?.answer == Some(Opaque::new(b"config".to_vec())),
            "réponse modifiée, ou effacée avant la fin"
        );
    }
    let path = format!("{}/finish", pairing.path);
    let answer = suite.api.post(Some(&pairing.device), &path, &Empty {});
    answer.await?.ok::<Empty>()?;
    let answer = suite.api.get(Some(&pairing.device), &pairing.path).await?;
    answer.refused(ErrorCode::NotFound)
}

pub(super) async fn a_refused_pairing_delivers_nothing(suite: &Suite) -> anyhow::Result<()> {
    let pairing = pairing(suite, 60).await?;
    pairing.request(suite, b"phone").await?.ok::<Empty>()?;
    let answer = pairing.answer(suite, &suite.owner, None).await?;
    answer.ok::<Empty>()?;
    let status = pairing.expect(suite, &pairing.device, PairingState::Refused);
    ensure!(
        status.await?.answer.is_none(),
        "réponse donnée malgré le refus"
    );
    let change = pairing.answer(suite, &suite.owner, Some(b"config")).await?;
    change.refused(ErrorCode::InvalidState)
}

pub(super) async fn a_second_request_blocks_the_pairing(suite: &Suite) -> anyhow::Result<()> {
    let pairing = pairing(suite, 60).await?;
    pairing.request(suite, b"phone").await?.ok::<Empty>()?;
    let second = pairing.request(suite, b"someone else").await?;
    second.refused(ErrorCode::InvalidState)?;
    for token in [&suite.owner, &pairing.device] {
        pairing
            .expect(suite, token, PairingState::Contested)
            .await?;
    }
    let answer = pairing.answer(suite, &suite.owner, Some(b"config")).await?;
    answer.refused(ErrorCode::InvalidState)
}

pub(super) async fn pairings_expire(suite: &Suite) -> anyhow::Result<()> {
    for ttl in [0, MAX_PAIRING_TTL + 1] {
        let body = NewPairing {
            id: PairingId::from_bytes(random()?),
            token_hash: suite.owner.hash(),
            ttl,
        };
        let answer = suite
            .api
            .post(Some(&suite.owner), "/pairings", &body)
            .await?;
        answer.refused(ErrorCode::Invalid)?;
    }
    let pairing = pairing(suite, 1).await?;
    // Une seconde de marge pour un serveur qui compte en secondes entières
    tokio::time::sleep(Duration::from_millis(2_100)).await;
    let late = pairing.request(suite, b"phone").await?;
    late.refused(ErrorCode::NotFound)
}

pub(super) async fn a_pairing_token_opens_nothing_else(suite: &Suite) -> anyhow::Result<()> {
    let (pairing, other) = (pairing(suite, 60).await?, pairing(suite, 60).await?);
    for path in ["/access", "/vaults", "/devices", &other.path] {
        let answer = suite.api.get(Some(&pairing.device), path).await?;
        answer.refused(ErrorCode::Unauthorized)?;
    }
    let answer = suite.api.get(None, &pairing.path).await?;
    answer.refused(ErrorCode::Unauthorized)
}
