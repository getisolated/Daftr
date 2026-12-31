//! Réception, page par page. Une page est appliquée avec son curseur en une transaction.

use std::sync::Arc;

use app::ports::cloud::{CloudContent, CloudIncoming, CloudStore};
use cloud_protocol::Frame;
use cloud_protocol::messages::ChangedObject;

use super::{CloudReport, CloudSession, blocking, body};
use crate::error::{CryptoError, Error, Result};

impl CloudSession {
    /// Reçoit tout ce qui suit le curseur du profil.
    pub(super) async fn receive(
        &mut self,
        store: &Arc<dyn CloudStore>,
        report: &mut CloudReport,
    ) -> Result<()> {
        let mut restarted = false;
        loop {
            let known = blocking(store, |store| store.cloud_vault())
                .await?
                .ok_or(Error::NotJoined)?;
            let page = self.client.changes(self.vault, known.cursor).await?;
            let (epoch, next, more) = {
                let changes = &page.changes;
                (changes.epoch.clone(), changes.next, changes.more)
            };
            if epoch != known.epoch || next < known.cursor {
                // Serveur restauré : tout relire, sans déduire aucune suppression. Une seule
                // fois par réception : un serveur incohérent ne doit pas nous faire boucler
                if restarted {
                    return Err(Error::Unexpected(200));
                }
                restarted = true;
                tracing::warn!("serveur cloud revenu en arrière : réception complète");
                blocking(store, move |store| store.restart_cloud(&epoch)).await?;
                continue;
            }
            let objects = self.open_page(&page).await?;
            let applied = blocking(store, move |store| store.apply_cloud(&objects, next)).await?;
            report.applied.merge(applied);
            if !more {
                return Ok(());
            }
            if next == known.cursor {
                return Err(Error::Unexpected(200));
            }
        }
    }

    async fn open_page(&mut self, page: &Frame) -> Result<Vec<CloudIncoming>> {
        let mut opened = Vec::new();
        let mut refreshed = false;
        for (object, bytes) in page.objects() {
            let mut incoming = self.open_object(object, bytes);
            if matches!(incoming, Err(CryptoError::UnknownGeneration(_))) && !refreshed {
                refreshed = true;
                self.refresh_keys().await?;
                incoming = self.open_object(object, bytes);
            }
            opened.push(incoming.unwrap_or_else(|error| {
                tracing::warn!(%error, "objet cloud illisible, ignoré");
                CloudIncoming {
                    object: *object.id.as_bytes(),
                    rev: object.rev,
                    counter: 0,
                    content: CloudContent::Unreadable,
                }
            }));
        }
        Ok(opened)
    }

    fn open_object(
        &self,
        object: &ChangedObject,
        bytes: &[u8],
    ) -> std::result::Result<CloudIncoming, CryptoError> {
        let opened = self.keys.open(object.id, bytes)?;
        Ok(CloudIncoming {
            object: *object.id.as_bytes(),
            rev: object.rev,
            counter: opened.counter,
            content: body::decode(&self.keys, object.id, opened.content)?,
        })
    }
}
