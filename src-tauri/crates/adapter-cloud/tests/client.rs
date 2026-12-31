//! Le client face au serveur de test, puis face à des serveurs qui répondent n'importe quoi.

// `allow-unwrap-in-tests` ne couvre pas les fonctions d'aide d'un test d'intégration
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use adapter_cloud::crypto::{
    Content, Holder, LinkSecret, ObjectName, PairingCandidate, PairingConfig, PairingRequester,
    PairingSecret, RecoveryKey, VaultKeys,
};
use adapter_cloud::protocol::messages::{
    LinkKeyring, NewDevice, NewLink, NewPairing, NewVault, PairingAnswer, PairingRequest, PushItem,
    PushManifest, PushStatus, RevokeLinks, Right,
};
use adapter_cloud::protocol::{AccessToken, DeviceId, ErrorCode, ObjectId, ServerAddress};
use adapter_cloud::{CloudClient, CryptoError, Error};
use axum::Router;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use cloud_test_server::{Config, TestServer};
use domain::sync::DeviceName;
use tokio::net::TcpListener;

const SECRET_TITLE: &str = "Journal intime de l'été";

struct Host {
    server: TestServer,
    client: CloudClient,
    recovery: RecoveryKey,
    keys: VaultKeys,
    epoch: String,
}

impl Host {
    async fn start() -> Self {
        let config = Config {
            record: true,
            ..Config::default()
        };
        let server = TestServer::start(0, config).await.unwrap();
        let token = server.setup_tokens()[0].clone();
        let client = CloudClient::new(server.address().unwrap(), Some(token)).unwrap();
        let recovery = RecoveryKey::generate().unwrap();
        let keys = VaultKeys::generate(recovery.profile_vault().unwrap()).unwrap();
        let wrapping = recovery.wrapping_key().unwrap();
        let vault = NewVault {
            id: keys.vault(),
            keyring: keys.seal_keyring(Holder::Owner, &wrapping).unwrap(),
        };
        let created = client.create_vault(&vault).await.unwrap();
        Self {
            server,
            client,
            recovery,
            keys,
            epoch: created.epoch,
        }
    }

    async fn share(&self, right: Right) -> LinkSecret {
        let link = LinkSecret::generate().unwrap();
        let body = NewLink {
            id: link.id(),
            token_hash: link.token().unwrap().hash(),
            right,
            generation: self.keys.generation(),
            keyring: self.keyring_for(&self.keys, &link),
        };
        self.client
            .add_link(self.keys.vault(), &body)
            .await
            .unwrap();
        link
    }

    fn keyring_for(&self, keys: &VaultKeys, link: &LinkSecret) -> adapter_cloud::protocol::Opaque {
        let wrapping = link.wrapping_key().unwrap();
        keys.seal_keyring(Holder::Link(link.id()), &wrapping)
            .unwrap()
    }

    async fn revoke(&mut self, revoked: &LinkSecret, kept: &LinkSecret) {
        let next = self.keys.rotated().unwrap();
        let owner = self.recovery.wrapping_key().unwrap();
        let request = RevokeLinks {
            links: vec![revoked.id()],
            generation: next.generation(),
            keyring: next.seal_keyring(Holder::Owner, &owner).unwrap(),
            keyrings: vec![LinkKeyring {
                link: kept.id(),
                keyring: self.keyring_for(&next, kept),
            }],
        };
        let vault = next.vault();
        self.client.revoke_links(vault, &request).await.unwrap();
        self.keys = next;
    }
}

async fn push(
    client: &CloudClient,
    keys: &VaultKeys,
    epoch: &str,
    id: ObjectId,
    base: u64,
    text: &str,
) -> adapter_cloud::Result<(PushStatus, u64)> {
    let content = Content::Present(text.as_bytes().to_vec());
    let data = keys.seal(id, base + 1, &content)?;
    let manifest = PushManifest {
        epoch: epoch.to_owned(),
        generation: keys.generation(),
        items: vec![PushItem {
            id,
            base,
            offset: 0,
            length: data.len() as u64,
        }],
    };
    let results = client.push(keys.vault(), &manifest, data).await?;
    Ok((results.results[0].status, results.results[0].rev))
}

/// Les clés que voit une personne entrée par `link`.
async fn guest_keys(client: &CloudClient, link: &LinkSecret, host: &Host) -> VaultKeys {
    let vault = host.keys.vault();
    let received = client.keyring(vault).await.unwrap();
    let wrapping = link.wrapping_key().unwrap();
    let holder = Holder::Link(link.id());
    VaultKeys::open_keyring(
        vault,
        holder,
        &wrapping,
        received.generation,
        &received.keyring,
    )
    .unwrap()
}

async fn read_all(client: &CloudClient, keys: &VaultKeys) -> Vec<Content> {
    let page = client.changes(keys.vault(), 0).await.unwrap();
    page.objects()
        .map(|(item, bytes)| keys.open(item.id, bytes).unwrap().content)
        .collect()
}

#[tokio::test]
async fn another_device_recovers_everything_from_the_recovery_key() {
    let host = Host::start().await;
    let id = host.keys.object_id(ObjectName::Index).unwrap();
    push(&host.client, &host.keys, &host.epoch, id, 0, SECRET_TITLE)
        .await
        .unwrap();

    let typed = RecoveryKey::parse(&host.recovery.to_text()).unwrap();
    let vault = typed.profile_vault().unwrap();
    let received = host.client.keyring(vault).await.unwrap();
    let wrapping = typed.wrapping_key().unwrap();
    let keys = VaultKeys::open_keyring(
        vault,
        Holder::Owner,
        &wrapping,
        received.generation,
        &received.keyring,
    )
    .unwrap();
    let expected = Content::Present(SECRET_TITLE.as_bytes().to_vec());
    assert_eq!(read_all(&host.client, &keys).await, [expected]);
}

#[tokio::test]
async fn nothing_readable_reaches_the_server() {
    let host = Host::start().await;
    let link = host.share(Right::Write).await;
    let guest = host.client.with_token(link.token().unwrap());
    let keys = guest_keys(&guest, &link, &host).await;
    let id = keys.object_id(ObjectName::Cloud).unwrap();
    push(&guest, &keys, &host.epoch, id, 0, SECRET_TITLE)
        .await
        .unwrap();

    // Le témoin prouve que l'enregistrement fonctionne
    assert!(host.server.received(id.to_string().as_bytes()));
    assert!(!host.server.received(SECRET_TITLE.as_bytes()));
    for secret in [link.secret(), host.recovery.as_bytes()] {
        assert!(!host.server.received(secret));
        let written = adapter_cloud::protocol::AccessToken::from_bytes(secret);
        assert!(!host.server.received(written.as_str().as_bytes()));
    }
}

#[tokio::test]
async fn revoking_a_link_closes_it_and_hides_what_follows() {
    let mut host = Host::start().await;
    let (revoked, kept) = (
        host.share(Right::Write).await,
        host.share(Right::Write).await,
    );
    let (out, inside) = (
        host.client.with_token(revoked.token().unwrap()),
        host.client.with_token(kept.token().unwrap()),
    );
    let old_keys = guest_keys(&out, &revoked, &host).await;
    let id = old_keys.object_id(ObjectName::Cloud).unwrap();
    push(&host.client, &host.keys, &host.epoch, id, 0, "avant")
        .await
        .unwrap();
    host.revoke(&revoked, &kept).await;

    let refused = out.changes(old_keys.vault(), 0).await.unwrap_err();
    assert!(refused.is_revoked(), "{refused:?}");
    push(&host.client, &host.keys, &host.epoch, id, 1, "après")
        .await
        .unwrap();
    let page = inside.changes(old_keys.vault(), 0).await.unwrap();
    let (item, bytes) = page.objects().next().unwrap();
    let hidden = old_keys.open(item.id, bytes);
    assert_eq!(hidden, Err(CryptoError::UnknownGeneration(2)));

    let new_keys = guest_keys(&inside, &kept, &host).await;
    let expected = Content::Present("après".as_bytes().to_vec());
    assert_eq!(read_all(&inside, &new_keys).await, [expected]);
}

#[tokio::test]
async fn a_restored_server_is_noticed_before_any_overwrite() {
    let host = Host::start().await;
    let id = host.keys.object_id(ObjectName::Index).unwrap();
    let write = |base, text| push(&host.client, &host.keys, &host.epoch, id, base, text);
    write(0, "v1").await.unwrap();
    let backup = host.server.backup();
    write(1, "v2").await.unwrap();
    host.server.restore(backup).unwrap();

    let refused = write(1, "v3").await.unwrap_err();
    assert!(
        matches!(
            refused,
            Error::Refused {
                code: ErrorCode::EpochChanged,
                ..
            }
        ),
        "{refused:?}"
    );
    let page = host.client.changes(host.keys.vault(), 2).await.unwrap();
    assert_ne!(page.changes.epoch, host.epoch);
    assert_eq!(page.changes.next, 1);
}

#[tokio::test]
async fn a_paired_phone_reads_the_vault_with_its_own_token() {
    let host = Host::start().await;
    let id = host.keys.object_id(ObjectName::Index).unwrap();
    push(&host.client, &host.keys, &host.epoch, id, 0, "note")
        .await
        .unwrap();

    let shown = PairingSecret::generate().unwrap();
    let new = NewPairing {
        id: shown.id(),
        token_hash: shown.token().unwrap().hash(),
        ttl: 60,
    };
    host.client.add_pairing(&new).await.unwrap();

    let uri = shown.to_uri(host.client.server());
    let (server, scanned) = PairingSecret::parse_uri(&uri).unwrap();
    let guest = CloudClient::new(server, Some(scanned.token().unwrap())).unwrap();
    let phone = PairingRequester::new(scanned).unwrap();
    let request = phone.request(&DeviceName::parse("Pixel 8").unwrap());
    let request = PairingRequest {
        request: request.unwrap(),
    };
    guest.request_pairing(shown.id(), &request).await.unwrap();

    let seen = host.client.pairing(shown.id()).await.unwrap();
    let candidate = shown.open_request(&seen.request.unwrap()).unwrap();
    assert_eq!(candidate.code().unwrap(), phone.code().unwrap());
    let token = accept(&host, &shown, &candidate).await;

    let answer = guest.pairing(shown.id()).await.unwrap().answer.unwrap();
    let config = phone.open_answer(&answer).unwrap();
    guest.finish_pairing(shown.id()).await.unwrap();
    assert_eq!(config.token, token);
    let linked = host.client.with_token(config.token);
    let vault = config.recovery.profile_vault().unwrap();
    assert_eq!(linked.changes(vault, 0).await.unwrap().objects().count(), 1);
    assert!(!host.server.received(b"Pixel 8"));
}

/// Le propriétaire crée le jeton de l'appareil et lui envoie la configuration.
async fn accept(host: &Host, shown: &PairingSecret, candidate: &PairingCandidate) -> AccessToken {
    let token = AccessToken::from_bytes(&[42; 32]);
    let id = DeviceId::from_bytes([7; 16]);
    let device = NewDevice {
        id,
        token_hash: token.hash(),
        label: host
            .recovery
            .seal_device_name(id, candidate.name().as_str())
            .unwrap(),
    };
    host.client.add_device(&device).await.unwrap();
    let config = PairingConfig {
        token: token.clone(),
        recovery: host.recovery.clone(),
        profile: None,
    };
    let answer = PairingAnswer {
        accept: true,
        answer: Some(candidate.seal_answer(&config).unwrap()),
    };
    host.client
        .answer_pairing(shown.id(), &answer)
        .await
        .unwrap();
    token
}

/// Un serveur qui répond toujours la même chose.
async fn answering(answer: impl IntoResponse + Clone + Send + Sync + 'static) -> CloudClient {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let router = Router::new().fallback(move || std::future::ready(answer.clone()));
    tokio::spawn(async move { axum::serve(listener, router).await });
    CloudClient::new(ServerAddress::parse(&address).unwrap(), None).unwrap()
}

#[tokio::test]
async fn a_foreign_410_is_not_a_revocation() {
    let vault = RecoveryKey::generate().unwrap().profile_vault().unwrap();
    let revoked = r#"{"error":{"code":"revoked","message":""}}"#;
    for (status, body) in [
        (StatusCode::GONE, "<html>Gone</html>"),
        (StatusCode::GONE, r#"{"error":{"code":"not_found"}}"#),
        (StatusCode::NOT_FOUND, revoked),
        (StatusCode::OK, revoked),
    ] {
        let error = answering((status, body))
            .await
            .changes(vault, 0)
            .await
            .unwrap_err();
        assert!(!error.is_revoked(), "{status} {body}");
        assert!(matches!(error, Error::Unexpected(_)), "{error:?}");
    }
    let real = answering((StatusCode::GONE, revoked)).await;
    assert!(real.changes(vault, 0).await.unwrap_err().is_revoked());
}

#[tokio::test]
async fn a_busy_server_gives_its_delay() {
    let body = r#"{"error":{"code":"rate_limited"}}"#;
    for (header, expected) in [("120", Some(120)), ("999999", Some(3600)), ("demain", None)] {
        let answer = (
            StatusCode::TOO_MANY_REQUESTS,
            [("retry-after", header)],
            body,
        );
        let error = answering(answer).await.access().await.unwrap_err();
        assert!(error.is_transient());
        let Error::Refused { retry_after, .. } = error else {
            panic!("refus attendu : {error:?}");
        };
        assert_eq!(retry_after, expected.map(Duration::from_secs), "{header}");
    }
}

#[tokio::test]
async fn redirections_are_not_followed() {
    let answer = (StatusCode::FOUND, [("location", "/ailleurs")], "");
    let error = answering(answer).await.access().await.unwrap_err();
    assert!(matches!(error, Error::Unexpected(302)), "{error:?}");
}

#[tokio::test]
async fn another_website_is_not_a_server() {
    for body in [
        "<!DOCTYPE html>",
        "{}",
        r#"{"service":"autre","protocol":1,"limits":{"object":9999999,"request":9999999,"items":1}}"#,
        r#"{"service":"daftr-cloud","protocol":2,"limits":{"object":9999999,"request":9999999,"items":1}}"#,
        r#"{"service":"daftr-cloud","protocol":1,"limits":{"object":10,"request":10,"items":1}}"#,
    ] {
        let error = answering(body).await.info().await.unwrap_err();
        assert!(matches!(error, Error::Unexpected(200)), "{body}");
    }
}

#[tokio::test]
async fn an_endless_answer_is_cut() {
    let huge = "x".repeat(5 * 1024 * 1024);
    let error = answering(huge).await.access().await.unwrap_err();
    assert!(matches!(error, Error::Unexpected(200)), "{error:?}");
}

#[tokio::test]
async fn an_absent_server_is_a_transient_failure_without_its_address() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let address = ServerAddress::parse(&format!("http://127.0.0.1:{port}/prive")).unwrap();
    let client = CloudClient::new(address, None).unwrap();
    let error = client.info().await.unwrap_err();
    assert!(error.is_transient(), "{error:?}");
    assert!(!error.to_string().contains("prive"), "{error}");
}
