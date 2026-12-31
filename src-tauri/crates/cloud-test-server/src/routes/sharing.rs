use axum::Json;
use axum::extract::Path;
use axum::http::HeaderMap;
use cloud_protocol::messages::{Empty, Links, Members};

use super::vaults::vault_id;
use super::{AppState, Incoming};
use crate::http::{Form, Reply, bearer};

pub(super) async fn list(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Reply<Links> {
    let mut state = app.state();
    let caller = state.caller(bearer(&headers).as_ref())?;
    Ok(Json(state.links(caller, vault_id(&id)?)?))
}

pub(super) async fn members(
    app: AppState,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Reply<Members> {
    let mut state = app.state();
    let caller = state.caller(bearer(&headers).as_ref())?;
    Ok(Json(state.members(caller, vault_id(&id)?)?))
}

/// Un `POST` sur un coffre dont la réponse est vide.
macro_rules! vault_action {
    ($name:ident, $method:ident) => {
        pub(super) async fn $name(
            app: AppState,
            headers: HeaderMap,
            Path(id): Path<String>,
            body: Incoming,
        ) -> Reply<Empty> {
            let caller = app.state().caller(bearer(&headers).as_ref())?;
            let request = Form::read(body).await?.json()?;
            app.state().$method(caller, vault_id(&id)?, request)?;
            Ok(Json(Empty {}))
        }
    };
}

vault_action!(add, add_link);
vault_action!(revoke, revoke_links);
vault_action!(join, join);
vault_action!(leave, leave);
