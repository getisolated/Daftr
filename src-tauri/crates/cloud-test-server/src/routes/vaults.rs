use axum::Json;
use axum::extract::{Path, RawQuery};
use axum::http::HeaderMap;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use cloud_protocol::messages::{Empty, Keyring, PushManifest, PushResults, VaultCreated, Vaults};
use cloud_protocol::{ErrorCode, VaultId};

use super::{AppState, Incoming};
use crate::http::{ApiError, Form, Reply, bearer};

pub(super) fn vault_id(text: &str) -> Result<VaultId, ErrorCode> {
    VaultId::parse(text).ok_or(ErrorCode::Invalid)
}

pub(super) async fn list(app: AppState, headers: HeaderMap) -> Reply<Vaults> {
    let state = app.state();
    let caller = state.caller(bearer(&headers).as_ref())?;
    Ok(Json(state.vaults(caller)?))
}

pub(super) async fn create(
    app: AppState,
    headers: HeaderMap,
    body: Incoming,
) -> Reply<VaultCreated> {
    let caller = app.state().caller(bearer(&headers).as_ref())?;
    let vault = Form::read(body).await?.json()?;
    Ok(Json(app.state().create_vault(caller, vault)?))
}

pub(super) async fn delete(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Reply<Empty> {
    let mut state = app.state();
    let caller = state.caller(bearer(&headers).as_ref())?;
    state.delete_vault(caller, vault_id(&id)?)?;
    Ok(Json(Empty {}))
}

pub(super) async fn keyring(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Reply<Keyring> {
    let mut state = app.state();
    let caller = state.caller(bearer(&headers).as_ref())?;
    Ok(Json(state.keyring(caller, vault_id(&id)?)?))
}

pub(super) async fn changes(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
    RawQuery(query): RawQuery,
) -> Result<Response, ApiError> {
    let frame = {
        let mut state = app.state();
        let caller = state.caller(bearer(&headers).as_ref())?;
        state.changes(caller, vault_id(&id)?, since(query.as_deref())?)?
    };
    let bytes = frame.encode().map_err(|_| ErrorCode::Internal)?;
    Ok(([(CONTENT_TYPE, "application/octet-stream")], bytes).into_response())
}

fn since(query: Option<&str>) -> Result<u64, ErrorCode> {
    query
        .unwrap_or_default()
        .split('&')
        .find_map(|pair| pair.strip_prefix("since="))
        .and_then(|value| value.parse().ok())
        .ok_or(ErrorCode::Invalid)
}

pub(super) async fn push(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Incoming,
) -> Reply<PushResults> {
    let caller = app.state().caller(bearer(&headers).as_ref())?;
    let form = Form::read(body).await?;
    if form.data.len() as u64 > app.config.limits.request {
        return Err(ErrorCode::TooLarge.into());
    }
    let manifest: PushManifest = form.json()?;
    let results = app
        .state()
        .push(caller, vault_id(&id)?, &manifest, &form.data)?;
    Ok(Json(results))
}
