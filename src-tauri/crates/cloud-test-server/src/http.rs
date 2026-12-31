//! Lecture des formulaires et des jetons, écriture des réponses du contrat.

use axum::Json;
use axum::extract::multipart::MultipartError;
use axum::extract::{FromRequest, Multipart, Request};
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use cloud_protocol::{AccessToken, DATA_FIELD, ErrorBody, ErrorCode, ErrorDetail, MANIFEST_FIELD};
use serde::de::DeserializeOwned;

/// Refus renvoyé au client.
#[derive(Debug)]
pub(crate) struct ApiError(ErrorCode);

/// Réponse JSON ou refus.
pub(crate) type Reply<T> = Result<Json<T>, ApiError>;

impl From<ErrorCode> for ApiError {
    fn from(code: ErrorCode) -> Self {
        Self(code)
    }
}

impl From<MultipartError> for ApiError {
    fn from(error: MultipartError) -> Self {
        Self(if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            ErrorCode::TooLarge
        } else {
            ErrorCode::Invalid
        })
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.0.status());
        let body = ErrorBody {
            error: ErrorDetail {
                code: self.0,
                message: format!("{:?}", self.0),
            },
        };
        let status = status.unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, Json(body)).into_response()
    }
}

/// Le jeton de la requête, `None` s'il est absent ou mal formé.
pub(crate) fn bearer(headers: &HeaderMap) -> Option<AccessToken> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    AccessToken::parse(value.strip_prefix("Bearer ")?)
}

/// Formulaire d'un `POST` : un champ JSON et, au besoin, un fichier.
#[derive(Default)]
pub(crate) struct Form {
    manifest: Option<Vec<u8>>,
    pub(crate) data: Vec<u8>,
}

impl Form {
    pub(crate) async fn read(request: Request) -> Result<Self, ApiError> {
        let mut parts = Multipart::from_request(request, &())
            .await
            .map_err(|_| ErrorCode::Invalid)?;
        let mut form = Self::default();
        while let Some(field) = parts.next_field().await? {
            let name = field.name().unwrap_or_default().to_owned();
            let is_file = field.file_name().is_some();
            let bytes = field.bytes().await?.to_vec();
            match (name.as_str(), is_file) {
                (MANIFEST_FIELD, false) => form.manifest = Some(bytes),
                (DATA_FIELD, true) => form.data = bytes,
                _ => {}
            }
        }
        Ok(form)
    }

    pub(crate) fn json<T: DeserializeOwned>(&self) -> Result<T, ApiError> {
        let manifest = self.manifest.as_deref().ok_or(ErrorCode::Invalid)?;
        Ok(serde_json::from_slice(manifest).map_err(|_| ErrorCode::Invalid)?)
    }
}
