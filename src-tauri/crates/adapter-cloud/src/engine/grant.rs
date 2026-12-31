//! Passage du LAN au cloud : un appareil déjà lié en LAN reçoit l'accès au cloud d'un profil
//! par la session LAN chiffrée, sans QR code.

use app::ports::cloud::CloudAccess;
use app::ports::secrets::Secret;
use cloud_protocol::ServerAddress;
use domain::profile::ProfileId;
use domain::sync::{DeviceKey, DeviceName};

use super::CloudEngine;
use super::account::{recovery_of, register, revoke_self, token_of};
use crate::client::CloudClient;
use crate::error::{Error, Result};
use crate::sync::blocking;

impl CloudEngine {
    /// Crée l'accès d'un appareil, à lui envoyer aussitôt.
    pub async fn grant(&self, profile: &ProfileId, name: &DeviceName) -> Result<CloudAccess> {
        let store = self.store(profile).await?;
        let access = self.access(profile, &store).await?;
        let token = register(&access.client, &access.recovery, name).await?;
        Ok(CloudAccess {
            server: access.client.server().to_string(),
            token: Secret::new(token.as_str().as_bytes().to_vec()),
            recovery: Secret::new(access.recovery.as_bytes().to_vec()),
        })
    }

    /// L'accès n'a pas pu être envoyé : son jeton ne doit servir à personne.
    pub async fn withdraw(&self, access: &CloudAccess) -> Result<()> {
        let client = open(access)?;
        revoke_self(&client).await;
        Ok(())
    }

    /// L'utilisateur a répondu pour cet appareil : on ne le redemandera pas.
    pub async fn remember_peer(&self, profile: &ProfileId, device: &DeviceKey) -> Result<()> {
        let (store, device) = (self.store(profile).await?, *device);
        blocking(&store, move |store| store.remember_cloud_peer(&device)).await
    }

    /// Branche le profil avec l'accès reçu. Tant que le serveur est injoignable, réessaie : cet
    /// accès n'est envoyé qu'une fois.
    pub async fn adopt(&self, profile: &ProfileId, access: &CloudAccess) -> Result<()> {
        let client = open(access)?;
        let mut failures = 0;
        loop {
            self.ensure_not_joined(profile).await?;
            match client.info().await {
                Err(error) if error.is_transient() => {
                    failures += 1;
                    tokio::time::sleep(self.0.deps.timing.retry(failures)).await;
                }
                Err(error) => return Err(error),
                Ok(_) => break,
            }
        }
        let token = token_of(&access.token).ok_or(Error::MissingSecret)?;
        let recovery = recovery_of(&access.recovery).ok_or(Error::MissingSecret)?;
        self.install(profile, &client, token, recovery).await
    }
}

fn open(access: &CloudAccess) -> Result<CloudClient> {
    let server = ServerAddress::parse(&access.server).map_err(|_| Error::MissingSecret)?;
    let token = token_of(&access.token).ok_or(Error::MissingSecret)?;
    CloudClient::new(server, Some(token))
}
