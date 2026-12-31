use axum::Json;
use axum::extract::Path;
use axum::http::HeaderMap;
use cloud_protocol::messages::{Access, Devices, Empty, Info};
use cloud_protocol::{DeviceId, ErrorCode, PROTOCOL_VERSION, SERVICE_NAME};

use super::{AppState, Incoming};
use crate::http::{Form, Reply, bearer};

pub(super) async fn info(app: AppState) -> Json<Info> {
    Json(Info {
        service: SERVICE_NAME.to_owned(),
        protocol: PROTOCOL_VERSION,
        websocket: false,
        limits: app.config.limits,
    })
}

pub(super) async fn access(app: AppState, headers: HeaderMap) -> Reply<Access> {
    let caller = app.state().caller(bearer(&headers).as_ref())?;
    Ok(Json(caller.describe()))
}

pub(super) async fn list(app: AppState, headers: HeaderMap) -> Reply<Devices> {
    let state = app.state();
    let caller = state.caller(bearer(&headers).as_ref())?;
    Ok(Json(state.devices(caller)?))
}

pub(super) async fn add(app: AppState, headers: HeaderMap, body: Incoming) -> Reply<Empty> {
    let caller = app.state().caller(bearer(&headers).as_ref())?;
    let device = Form::read(body).await?.json()?;
    app.state().add_device(caller, device)?;
    Ok(Json(Empty {}))
}

pub(super) async fn revoke(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Reply<Empty> {
    let mut state = app.state();
    let caller = state.caller(bearer(&headers).as_ref())?;
    let id = DeviceId::parse(&id).ok_or(ErrorCode::Invalid)?;
    state.revoke_device(caller, id)?;
    Ok(Json(Empty {}))
}
