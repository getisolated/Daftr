use axum::Json;
use axum::extract::Path;
use axum::http::HeaderMap;
use cloud_protocol::messages::{Empty, NewPairing, PairingAnswer, PairingRequest, PairingStatus};
use cloud_protocol::{ErrorCode, PairingId};

use super::{AppState, Incoming};
use crate::http::{Form, Reply, bearer};

fn pairing_id(text: &str) -> Result<PairingId, ErrorCode> {
    PairingId::parse(text).ok_or(ErrorCode::Invalid)
}

pub(super) async fn add(app: AppState, headers: HeaderMap, body: Incoming) -> Reply<Empty> {
    let caller = app.state().caller(bearer(&headers).as_ref())?;
    let pairing: NewPairing = Form::read(body).await?.json()?;
    app.state().add_pairing(caller, &pairing)?;
    Ok(Json(Empty {}))
}

pub(super) async fn status(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Reply<PairingStatus> {
    let token = bearer(&headers);
    let status = app.state().pairing(token.as_ref(), pairing_id(&id)?)?;
    Ok(Json(status))
}

pub(super) async fn request(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Incoming,
) -> Reply<Empty> {
    let token = bearer(&headers);
    let body: PairingRequest = Form::read(body).await?.json()?;
    app.state()
        .request_pairing(token.as_ref(), pairing_id(&id)?, body.request)?;
    Ok(Json(Empty {}))
}

pub(super) async fn answer(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Incoming,
) -> Reply<Empty> {
    let token = bearer(&headers);
    let body: PairingAnswer = Form::read(body).await?.json()?;
    app.state()
        .answer_pairing(token.as_ref(), pairing_id(&id)?, body)?;
    Ok(Json(Empty {}))
}

pub(super) async fn finish(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Reply<Empty> {
    let token = bearer(&headers);
    app.state()
        .finish_pairing(token.as_ref(), pairing_id(&id)?)?;
    Ok(Json(Empty {}))
}
