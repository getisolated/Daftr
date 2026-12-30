//! Copie de tout ce que le serveur a reçu : les tests y cherchent ce qui ne devrait jamais
//! arriver en clair (titre, chemin, secret d'un lien).

use std::sync::Mutex;

use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use cloud_protocol::ErrorCode;
use platform::sync::lock;

use crate::http::ApiError;
use crate::routes::App;

/// Octets reçus : adresses, en-têtes et corps, bout à bout.
#[derive(Default)]
pub(crate) struct Traffic(Mutex<Vec<u8>>);

impl Traffic {
    pub(crate) fn contains(&self, needle: &[u8]) -> bool {
        !needle.is_empty()
            && lock(&self.0)
                .windows(needle.len())
                .any(|window| window == needle)
    }

    fn add(&self, bytes: &[u8]) {
        let mut log = lock(&self.0);
        log.extend_from_slice(bytes);
        log.push(b'\n');
    }
}

/// Note la requête puis la transmet, si le serveur a été configuré pour.
pub(crate) async fn record(State(app): State<App>, request: Request, next: Next) -> Response {
    if !app.config.record {
        return next.run(request).await;
    }
    let (parts, body) = request.into_parts();
    let Ok(body) = to_bytes(body, usize::MAX).await else {
        return ApiError::from(ErrorCode::Invalid).into_response();
    };
    app.traffic.add(parts.uri.to_string().as_bytes());
    for value in parts.headers.values() {
        app.traffic.add(value.as_bytes());
    }
    app.traffic.add(&body);
    next.run(Request::from_parts(parts, Body::from(body))).await
}
