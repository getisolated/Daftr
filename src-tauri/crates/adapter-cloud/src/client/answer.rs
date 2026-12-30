//! Lecture d'une réponse, bornée en taille et jamais crue sur parole.

use std::time::Duration;

use cloud_protocol::{ErrorBody, Frame};
use reqwest::Response;
use reqwest::header::RETRY_AFTER;
use serde::de::DeserializeOwned;

use super::unreachable;
use crate::error::{Error, Result};

/// Attente maximale acceptée d'un serveur.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(60 * 60);

const SUCCESS: u16 = 200;

/// Réponse réussie, corps lu en entier.
pub(super) struct Answer {
    status: u16,
    body: Vec<u8>,
}

impl Answer {
    /// Lit la réponse ; un refus du contrat devient [`Error::Refused`], tout autre statut
    /// [`Error::Unexpected`].
    pub(super) async fn read(mut response: Response, max_bytes: usize) -> Result<Self> {
        let status = response.status().as_u16();
        let retry_after = retry_after(&response);
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
            if body.len() + chunk.len() > max_bytes {
                return Err(Error::Unexpected(status));
            }
            body.extend_from_slice(&chunk);
        }
        if status == SUCCESS {
            return Ok(Self { status, body });
        }
        Err(refusal(status, &body, retry_after))
    }

    pub(super) fn status(&self) -> u16 {
        self.status
    }

    pub(super) fn json<T: DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_slice(&self.body).map_err(|_| Error::Unexpected(self.status))
    }

    pub(super) fn frame(&self) -> Result<Frame> {
        Frame::decode(&self.body).map_err(|_| Error::Unexpected(self.status))
    }
}

/// Un refus ne compte que si le code et le statut concordent : la page `410` d'un hébergeur
/// ne doit pas passer pour une révocation.
fn refusal(status: u16, body: &[u8], retry_after: Option<Duration>) -> Error {
    match serde_json::from_slice::<ErrorBody>(body) {
        Ok(body) if body.error.code.status() == status => Error::Refused {
            code: body.error.code,
            retry_after,
        },
        _ => Error::Unexpected(status),
    }
}

fn retry_after(response: &Response) -> Option<Duration> {
    let seconds = response.headers().get(RETRY_AFTER)?.to_str().ok()?;
    let wait = Duration::from_secs(seconds.trim().parse().ok()?);
    Some(wait.min(MAX_RETRY_AFTER))
}
