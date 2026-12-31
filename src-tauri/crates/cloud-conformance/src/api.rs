//! Client HTTP minimal : envoie n'importe quoi, juge la réponse.

use std::time::Duration;

use anyhow::{Context, ensure};
use cloud_protocol::{
    AccessToken, DATA_FIELD, ErrorBody, ErrorCode, Frame, MANIFEST_FIELD, ServerAddress,
};
use reqwest::header::CACHE_CONTROL;
use reqwest::multipart::{Form, Part};
use serde::Serialize;
use serde::de::DeserializeOwned;

const TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) struct Api {
    http: reqwest::Client,
    address: ServerAddress,
}

/// Réponse brute.
pub(crate) struct Answer {
    status: u16,
    no_store: bool,
    body: Vec<u8>,
}

impl Api {
    pub(crate) fn new(address: ServerAddress) -> anyhow::Result<Self> {
        // Une erreur signifie qu'un fournisseur est déjà installé : il convient aussi
        let _ = rustls::crypto::ring::default_provider().install_default();
        let mut builder = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none());
        if address.is_loopback() {
            builder = builder.no_proxy();
        }
        if let Some((name, addresses)) = address.pinned_name() {
            builder = builder.resolve_to_addrs(name, &addresses);
        }
        Ok(Self {
            http: builder.build()?,
            address,
        })
    }

    pub(crate) async fn get(
        &self,
        token: Option<&AccessToken>,
        path: &str,
    ) -> anyhow::Result<Answer> {
        let request = self.http.get(self.address.route(path));
        self.send(token, request).await
    }

    pub(crate) async fn post(
        &self,
        token: Option<&AccessToken>,
        path: &str,
        manifest: &impl Serialize,
    ) -> anyhow::Result<Answer> {
        let form = Form::new().text(MANIFEST_FIELD, serde_json::to_string(manifest)?);
        let request = self.http.post(self.address.route(path)).multipart(form);
        self.send(token, request).await
    }

    pub(crate) async fn post_data(
        &self,
        token: &AccessToken,
        path: &str,
        manifest: &impl Serialize,
        data: Vec<u8>,
    ) -> anyhow::Result<Answer> {
        let form = Form::new()
            .text(MANIFEST_FIELD, serde_json::to_string(manifest)?)
            .part(DATA_FIELD, Part::bytes(data).file_name("data"));
        let request = self.http.post(self.address.route(path)).multipart(form);
        self.send(Some(token), request).await
    }

    async fn send(
        &self,
        token: Option<&AccessToken>,
        mut request: reqwest::RequestBuilder,
    ) -> anyhow::Result<Answer> {
        if let Some(token) = token {
            request = request.bearer_auth(token.as_str());
        }
        let response = request.send().await.context("serveur injoignable")?;
        let no_store = response
            .headers()
            .get(CACHE_CONTROL)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains("no-store"));
        Ok(Answer {
            status: response.status().as_u16(),
            no_store,
            body: response.bytes().await?.to_vec(),
        })
    }
}

impl Answer {
    /// La réponse doit être un succès, lisible comme un `T`.
    pub(crate) fn ok<T: DeserializeOwned>(self) -> anyhow::Result<T> {
        self.check_success()?;
        serde_json::from_slice(&self.body)
            .with_context(|| format!("réponse illisible : {}", self.excerpt()))
    }

    /// La réponse doit être une page de `changes`.
    pub(crate) fn frame(self) -> anyhow::Result<Frame> {
        self.check_success()?;
        Frame::decode(&self.body).with_context(|| format!("page illisible : {}", self.excerpt()))
    }

    /// La réponse doit être ce refus : le code et le statut.
    pub(crate) fn refused(self, code: ErrorCode) -> anyhow::Result<()> {
        let body: ErrorBody = serde_json::from_slice(&self.body).with_context(|| {
            let (status, excerpt) = (self.status, self.excerpt());
            format!("{code:?} attendu, reçu {status} : {excerpt}")
        })?;
        ensure!(
            body.error.code == code && self.status == code.status(),
            "{code:?} ({}) attendu, reçu {:?} ({})",
            code.status(),
            body.error.code,
            self.status
        );
        self.check_no_store()
    }

    fn check_success(&self) -> anyhow::Result<()> {
        ensure!(
            self.status == 200,
            "200 attendu, reçu {} : {}",
            self.status,
            self.excerpt()
        );
        self.check_no_store()
    }

    fn check_no_store(&self) -> anyhow::Result<()> {
        ensure!(self.no_store, "Cache-Control: no-store absent");
        Ok(())
    }

    fn excerpt(&self) -> String {
        let text = String::from_utf8_lossy(&self.body);
        text.chars().take(200).collect()
    }
}
