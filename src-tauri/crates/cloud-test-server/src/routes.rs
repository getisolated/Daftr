//! Routes du contrat : chacune contrôle le jeton, lit le corps, puis fait une transaction.

mod account;
mod pairings;
mod sharing;
mod vaults;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{DefaultBodyLimit, Request, State as Shared};
use axum::http::HeaderValue;
use axum::http::header::CACHE_CONTROL;
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use cloud_protocol::ErrorCode;
use platform::sync::lock;

use crate::Config;
use crate::http::ApiError;
use crate::state::State;
use crate::traffic::{self, Traffic};

/// Place laissée au manifeste et aux séparateurs du formulaire, au-delà de `data`.
const FORM_OVERHEAD: u64 = 1024 * 1024;

/// Ce que partagent les routes.
#[derive(Clone)]
pub(crate) struct App {
    pub(crate) state: Arc<Mutex<State>>,
    pub(crate) traffic: Arc<Traffic>,
    pub(crate) config: Config,
}

impl App {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        lock(&self.state)
    }
}

pub(crate) fn router(app: App) -> Router {
    let body = usize::try_from(app.config.limits.request + FORM_OVERHEAD).unwrap_or(usize::MAX);
    let routes = Router::new()
        .route("/info", get(account::info))
        .route("/access", get(account::access))
        .route("/devices", get(account::list).post(account::add))
        .route("/devices/{id}/revoke", post(account::revoke))
        .merge(vault_routes())
        .route("/pairings", post(pairings::add))
        .route("/pairings/{id}", get(pairings::status))
        .route("/pairings/{id}/request", post(pairings::request))
        .route("/pairings/{id}/answer", post(pairings::answer))
        .route("/pairings/{id}/finish", post(pairings::finish));

    Router::new()
        .nest("/v1", routes)
        .fallback(unknown_route)
        .method_not_allowed_fallback(unknown_route)
        .layer(middleware::from_fn_with_state(app.clone(), traffic::record))
        .layer(middleware::map_response(no_store))
        .layer(DefaultBodyLimit::max(body))
        .with_state(app)
}

fn vault_routes() -> Router<App> {
    Router::new()
        .route("/vaults", get(vaults::list).post(vaults::create))
        .route("/vaults/{id}/delete", post(vaults::delete))
        .route("/vaults/{id}/keyring", get(vaults::keyring))
        .route("/vaults/{id}/changes", get(vaults::changes))
        .route("/vaults/{id}/objects", post(vaults::push))
        .route("/vaults/{id}/links", get(sharing::list).post(sharing::add))
        .route("/vaults/{id}/links/revoke", post(sharing::revoke))
        .route("/vaults/{id}/members", get(sharing::members))
        .route("/vaults/{id}/join", post(sharing::join))
        .route("/vaults/{id}/leave", post(sharing::leave))
}

async fn unknown_route() -> Response {
    ApiError::from(ErrorCode::NotFound).into_response()
}

async fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// État partagé, tel que le reçoit une route.
type AppState = Shared<App>;
/// Requête entière, dont la route lit le corps après avoir contrôlé le jeton.
type Incoming = Request;
