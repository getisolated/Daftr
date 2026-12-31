//! Client HTTP du contrat : une méthode par route, aucune décision.

mod answer;

use std::time::Duration;

use cloud_protocol::messages::{
    Access, Devices, Empty, Info, Keyring, Links, NewDevice, NewLink, NewPairing, NewVault,
    PairingAnswer, PairingRequest, PairingStatus, PushManifest, PushResults, RevokeLinks,
    VaultCreated, Vaults,
};
use cloud_protocol::{
    AccessToken, DATA_FIELD, DeviceId, Frame, MANIFEST_FIELD, PROTOCOL_VERSION, PairingId,
    SERVICE_NAME, ServerAddress, VaultId,
};
use reqwest::RequestBuilder;
use reqwest::multipart::{Form, Part};
use reqwest::redirect::Policy;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};
use crate::tls;
use answer::Answer;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Silence maximal pendant une réponse. Pas de durée totale : un gros envoi peut être lent.
const READ_TIMEOUT: Duration = Duration::from_secs(60);

/// Une réponse JSON plus grosse ne vient pas d'un serveur compatible.
const MAX_JSON_BYTES: usize = 4 * 1024 * 1024;

/// Taille maximale d'une page de `changes`, fixée par le contrat.
const MAX_PAGE_BYTES: usize = 64 * 1024 * 1024;

/// Accès à un serveur, avec un jeton (ou sans, pour `GET /info`).
#[derive(Debug, Clone)]
pub struct CloudClient {
    http: reqwest::Client,
    server: ServerAddress,
    token: Option<AccessToken>,
}

impl CloudClient {
    /// Prépare un client. N'ouvre aucune connexion.
    pub fn new(server: ServerAddress, token: Option<AccessToken>) -> Result<Self> {
        let mut builder = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            // Une redirection enverrait le jeton ou les données ailleurs que prévu
            .redirect(Policy::none());
        // En clair, l'adresse est forcément celle de cette machine : ni TLS ni proxy
        builder = if server.is_secure() {
            builder.tls_backend_preconfigured(tls::config()?)
        } else {
            builder.tls_backend_preconfigured(tls::unused()?)
        };
        if server.is_loopback() {
            builder = builder.no_proxy();
        }
        if let Some((name, addresses)) = server.pinned_name() {
            builder = builder.resolve_to_addrs(name, &addresses);
        }
        let http = builder
            .build()
            .map_err(|error| Error::Tls(error.to_string()))?;
        Ok(Self {
            http,
            server,
            token,
        })
    }

    /// Le même serveur avec un autre jeton.
    pub fn with_token(&self, token: AccessToken) -> Self {
        Self {
            token: Some(token),
            ..self.clone()
        }
    }

    /// Le serveur contacté.
    pub fn server(&self) -> &ServerAddress {
        &self.server
    }

    /// Vérifie que l'adresse est celle d'un serveur compatible et rend ses limites.
    pub async fn info(&self) -> Result<Info> {
        let answer = self.get("/info", MAX_JSON_BYTES).await?;
        let status = answer.status();
        let info: Info = answer.json()?;
        let compatible = info.service == SERVICE_NAME
            && info.protocol == PROTOCOL_VERSION
            && info.limits.is_valid();
        if compatible {
            Ok(info)
        } else {
            Err(Error::Unexpected(status))
        }
    }

    /// Ce que permet le jeton.
    pub async fn access(&self) -> Result<Access> {
        self.get_json("/access").await
    }

    /// Les appareils du compte.
    pub async fn devices(&self) -> Result<Devices> {
        self.get_json("/devices").await
    }

    /// Ajoute un appareil. Rejouable après une réponse perdue.
    pub async fn add_device(&self, device: &NewDevice) -> Result<()> {
        self.post("/devices", device).await.map(done)
    }

    /// Révoque un appareil.
    pub async fn revoke_device(&self, id: DeviceId) -> Result<()> {
        let path = format!("/devices/{id}/revoke");
        self.post(&path, &Empty {}).await.map(done)
    }

    /// Les coffres du compte.
    pub async fn vaults(&self) -> Result<Vaults> {
        self.get_json("/vaults").await
    }

    /// Crée un coffre. S'il existait (`created` faux), relire son trousseau.
    pub async fn create_vault(&self, vault: &NewVault) -> Result<VaultCreated> {
        self.post("/vaults", vault).await
    }

    /// Supprime un coffre et révoque ses liens.
    pub async fn delete_vault(&self, vault: VaultId) -> Result<()> {
        let path = format!("/vaults/{vault}/delete");
        self.post(&path, &Empty {}).await.map(done)
    }

    /// Le trousseau déposé pour ce jeton.
    pub async fn keyring(&self, vault: VaultId) -> Result<Keyring> {
        self.get_json(&format!("/vaults/{vault}/keyring")).await
    }

    /// Une page d'objets modifiés après `since`.
    pub async fn changes(&self, vault: VaultId, since: u64) -> Result<Frame> {
        let path = format!("/vaults/{vault}/changes?since={since}");
        self.get(&path, MAX_PAGE_BYTES).await?.frame()
    }

    /// Envoie un lot d'objets ; rend un résultat par objet, dans le même ordre.
    pub async fn push(
        &self,
        vault: VaultId,
        manifest: &PushManifest,
        data: Vec<u8>,
    ) -> Result<PushResults> {
        let form = form(manifest)?.part(DATA_FIELD, Part::bytes(data).file_name("data"));
        let path = format!("/vaults/{vault}/objects");
        let answer = self.post_form(&path, form).await?;
        let status = answer.status();
        let results: PushResults = answer.json()?;

        let sent = manifest.items.iter().map(|item| item.id);
        if sent.eq(results.results.iter().map(|result| result.id)) {
            Ok(results)
        } else {
            Err(Error::Unexpected(status))
        }
    }

    /// Les liens actifs d'un coffre.
    pub async fn links(&self, vault: VaultId) -> Result<Links> {
        self.get_json(&format!("/vaults/{vault}/links")).await
    }

    /// Crée un lien. Rejouable après une réponse perdue.
    pub async fn add_link(&self, vault: VaultId, link: &NewLink) -> Result<()> {
        let path = format!("/vaults/{vault}/links");
        self.post(&path, link).await.map(done)
    }

    /// Révoque des liens et change la clé du coffre, en une seule opération.
    pub async fn revoke_links(&self, vault: VaultId, request: &RevokeLinks) -> Result<()> {
        let path = format!("/vaults/{vault}/links/revoke");
        self.post(&path, request).await.map(done)
    }

    /// Ouvre une liaison, avant d'afficher son QR code.
    pub async fn add_pairing(&self, pairing: &NewPairing) -> Result<()> {
        self.post("/pairings", pairing).await.map(done)
    }

    /// Étape d'une liaison, avec la demande ou la réponse selon le jeton.
    pub async fn pairing(&self, id: PairingId) -> Result<PairingStatus> {
        self.get_json(&format!("/pairings/{id}")).await
    }

    /// Nouvel appareil : demande la liaison. Rejouable avec la même demande.
    pub async fn request_pairing(&self, id: PairingId, request: &PairingRequest) -> Result<()> {
        let path = format!("/pairings/{id}/request");
        self.post(&path, request).await.map(done)
    }

    /// Propriétaire : autorise ou refuse l'appareil.
    pub async fn answer_pairing(&self, id: PairingId, answer: &PairingAnswer) -> Result<()> {
        let path = format!("/pairings/{id}/answer");
        self.post(&path, answer).await.map(done)
    }

    /// Nouvel appareil : efface la liaison, une fois la réponse enregistrée.
    pub async fn finish_pairing(&self, id: PairingId) -> Result<()> {
        let path = format!("/pairings/{id}/finish");
        self.post(&path, &Empty {}).await.map(done)
    }

    async fn get(&self, path: &str, max_bytes: usize) -> Result<Answer> {
        self.send(self.http.get(self.server.route(path)), max_bytes)
            .await
    }

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.get(path, MAX_JSON_BYTES).await?.json()
    }

    async fn post<T: DeserializeOwned>(&self, path: &str, body: &impl Serialize) -> Result<T> {
        self.post_form(path, form(body)?).await?.json()
    }

    async fn post_form(&self, path: &str, form: Form) -> Result<Answer> {
        let request = self.http.post(self.server.route(path)).multipart(form);
        self.send(request, MAX_JSON_BYTES).await
    }

    async fn send(&self, mut request: RequestBuilder, max_bytes: usize) -> Result<Answer> {
        if let Some(token) = &self.token {
            request = request.bearer_auth(token.as_str());
        }
        let response = request.send().await.map_err(unreachable)?;
        Answer::read(response, max_bytes).await
    }
}

fn done(_: Empty) {}

fn form(manifest: &impl Serialize) -> Result<Form> {
    // Sérialiser nos propres messages n'échoue pas
    let json = serde_json::to_string(manifest).map_err(|_| Error::Unexpected(0))?;
    Ok(Form::new().text(MANIFEST_FIELD, json))
}

/// Cause d'un échec réseau, sans l'adresse demandée : elle finit dans les journaux.
fn unreachable(error: reqwest::Error) -> Error {
    let error = error.without_url();
    let mut cause: &dyn std::error::Error = &error;
    while let Some(source) = cause.source() {
        cause = source;
    }
    Error::Unreachable(cause.to_string())
}
