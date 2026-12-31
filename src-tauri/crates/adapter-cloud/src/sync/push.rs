//! Envoi des documents modifiés, par lots dans les limites du serveur.

use std::sync::Arc;

use app::ports::cloud::{CloudDoc, CloudSent, CloudStore};
use cloud_protocol::ErrorCode;
use cloud_protocol::messages::{PushItem, PushManifest, PushStatus};

use super::{CloudReport, CloudSession, Round, blocking, body};
use crate::error::{Error, Result};

/// Un envoi en préparation.
#[derive(Default)]
struct Batch {
    items: Vec<PushItem>,
    sent: Vec<CloudSent>,
    data: Vec<u8>,
}

/// Un objet chiffré, prêt à partir.
struct Sealed {
    base: u64,
    sent: CloudSent,
    bytes: Vec<u8>,
}

impl Batch {
    fn add(&mut self, sealed: Sealed) {
        self.items.push(PushItem {
            id: cloud_protocol::ObjectId::from_bytes(sealed.sent.object),
            base: sealed.base,
            offset: length(&self.data),
            length: length(&sealed.bytes),
        });
        self.sent.push(sealed.sent);
        self.data.extend(sealed.bytes);
    }
}

impl CloudSession {
    /// Envoie tout ce qui attend.
    pub(super) async fn push(
        &mut self,
        store: &Arc<dyn CloudStore>,
        report: &mut CloudReport,
    ) -> Result<Round> {
        report.too_large.clear();
        report.quota_full = false;

        let mut round = Round::Settled;
        let mut batch = Batch::default();
        for doc in blocking(store, |store| store.cloud_pending()).await? {
            let Some(sealed) = self.seal(store, doc).await? else {
                continue;
            };
            let size = length(&sealed.bytes);
            if size > self.limits.object {
                report.too_large.push(doc);
                continue;
            }
            let full = length(&batch.data) + size > self.limits.request
                || batch.items.len() as u64 >= self.limits.items;
            if full && self.send(store, std::mem::take(&mut batch), report).await? == Round::Again {
                round = Round::Again;
            }
            batch.add(sealed);
        }
        if !batch.items.is_empty() && self.send(store, batch, report).await? == Round::Again {
            round = Round::Again;
        }
        Ok(round)
    }

    /// Lit et chiffre la version à envoyer, `None` s'il n'y a plus rien à envoyer.
    async fn seal(&self, store: &Arc<dyn CloudStore>, doc: CloudDoc) -> Result<Option<Sealed>> {
        let id = body::object_id(&self.keys, doc)?;
        let object = *id.as_bytes();
        let outgoing = blocking(store, move |store| store.cloud_outgoing(doc, &object)).await?;
        let Some(outgoing) = outgoing else {
            return Ok(None);
        };
        let content = body::encode(doc, outgoing.update.as_ref());
        Ok(Some(Sealed {
            base: outgoing.base,
            bytes: self.keys.seal(id, outgoing.counter, &content)?,
            sent: CloudSent {
                doc,
                object,
                rev: 0,
                counter: outgoing.counter,
                seq: outgoing.seq,
                present: outgoing.update.is_some(),
            },
        }))
    }

    async fn send(
        &mut self,
        store: &Arc<dyn CloudStore>,
        batch: Batch,
        report: &mut CloudReport,
    ) -> Result<Round> {
        let known = blocking(store, |store| store.cloud_vault())
            .await?
            .ok_or(Error::NotJoined)?;
        let manifest = PushManifest {
            epoch: known.epoch,
            generation: self.keys.generation(),
            items: batch.items,
        };
        let answer = self.client.push(self.vault, &manifest, batch.data).await;
        let results = match answer {
            Ok(results) => results.results,
            Err(Error::Refused {
                code: ErrorCode::EpochChanged,
                ..
            }) => return Ok(Round::Again),
            Err(Error::Refused {
                code: ErrorCode::StaleKey,
                ..
            }) => {
                self.refresh_keys().await?;
                return Ok(Round::Again);
            }
            Err(error) => return Err(error),
        };

        let mut round = Round::Settled;
        let mut accepted = Vec::new();
        for (sent, result) in batch.sent.into_iter().zip(results) {
            match result.status {
                PushStatus::Ok => accepted.push(CloudSent {
                    rev: result.rev,
                    ..sent
                }),
                PushStatus::Conflict => round = Round::Again,
                PushStatus::TooLarge => report.too_large.push(sent.doc),
                PushStatus::QuotaExceeded => report.quota_full = true,
            }
        }
        report.sent += accepted.len();
        blocking(store, move |store| store.mark_cloud_sent(&accepted)).await?;
        Ok(round)
    }
}

fn length(bytes: &[u8]) -> u64 {
    bytes.len() as u64
}
