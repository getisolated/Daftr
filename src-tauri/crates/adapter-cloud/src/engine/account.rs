//! Connexion d'un profil à un serveur, appareils du compte, déconnexion.

use std::sync::Arc;

use app::ports::cloud::CloudStore;
use app::ports::secrets::{Secret, SecretKind, SecretName, SecretStore};
use app::{AppError, AppResult};
use cloud_protocol::messages::{Access, NewDevice};
use cloud_protocol::{AccessToken, DeviceId, ErrorCode, ServerAddress};
use domain::profile::ProfileId;
use domain::sync::DeviceName;
use zeroize::Zeroizing;

use super::CloudEngine;
use crate::client::CloudClient;
use crate::crypto::{RecoveryKey, random, random_key};
use crate::error::{Error, Result};
use crate::sync::{CloudSession, blocking};

/// Connexion d'un profil par l'adresse et le jeton d'un serveur.
pub struct ConnectRequest {
    /// Le profil.
    pub profile: ProfileId,
    /// Le serveur.
    pub server: ServerAddress,
    /// Jeton d'installation, échangé contre un jeton propre à cet appareil.
    pub token: AccessToken,
    /// Clé de récupération d'un cloud existant ; `None` en crée un nouveau.
    pub recovery: Option<RecoveryKey>,
    /// Nom de cet appareil.
    pub device_name: DeviceName,
}

/// Un appareil qui a accès au cloud du profil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudDevice {
    /// Son identifiant.
    pub id: DeviceId,
    /// Son nom, `None` s'il a été chiffré avec une autre clé (autre profil du même compte).
    pub name: Option<String>,
    /// Date d'ajout, en secondes Unix.
    pub created_at: u64,
    /// C'est cet appareil.
    pub current: bool,
}

/// Accès enregistré d'un profil.
pub(super) struct ProfileAccess {
    pub(super) client: CloudClient,
    pub(super) recovery: RecoveryKey,
}

impl CloudEngine {
    /// Branche le profil sur un serveur. Rien n'est enregistré si la connexion échoue.
    pub async fn connect(&self, request: ConnectRequest) -> Result<()> {
        self.ensure_not_joined(&request.profile).await?;
        let client = CloudClient::new(request.server, Some(request.token))?;
        client.info().await?;
        let Access::Owner { .. } = client.access().await? else {
            return Err(Error::Refused {
                code: ErrorCode::Forbidden,
                retry_after: None,
            });
        };
        let recovery = match request.recovery {
            Some(recovery) => existing(&client, recovery).await?,
            None => RecoveryKey::generate()?,
        };
        let token = register(&client, &recovery, &request.device_name).await?;
        self.install(&request.profile, &client, token, recovery)
            .await
    }

    /// Débranche le profil : ses notes restent ici. `erase` efface aussi le coffre du serveur,
    /// pour tous les appareils ; en cas d'échec, le profil reste branché.
    pub async fn disconnect(&self, profile: &ProfileId, erase: bool) -> Result<()> {
        let store = self.store(profile).await?;
        let access = self.access(profile, &store).await;
        if erase {
            let access = access.as_ref().map_err(|_| Error::MissingSecret)?;
            let vault = access.recovery.profile_vault()?;
            match access.client.delete_vault(vault).await {
                Err(Error::Refused {
                    code: ErrorCode::NotFound,
                    ..
                })
                | Ok(()) => {}
                Err(error) => return Err(error),
            }
        }
        self.stop_worker(profile);
        blocking(&store, |store| store.leave_cloud()).await?;
        self.forget_secrets(profile).await?;
        if let Ok(access) = access {
            revoke_self(&access.client).await;
        }
        Ok(())
    }

    /// Le profil a été supprimé : sa base n'existe plus, ses secrets non plus.
    pub async fn forget_profile(&self, profile: &ProfileId) -> Result<()> {
        self.stop_worker(profile);
        self.forget_secrets(profile).await
    }

    /// Clé de récupération du profil, à montrer après vérification de son mot de passe.
    pub async fn recovery_key(&self, profile: &ProfileId) -> Result<Zeroizing<String>> {
        let store = self.store(profile).await?;
        Ok(self.access(profile, &store).await?.recovery.to_text())
    }

    /// Les appareils du compte.
    pub async fn devices(&self, profile: &ProfileId) -> Result<Vec<CloudDevice>> {
        let store = self.store(profile).await?;
        let access = self.access(profile, &store).await?;
        let own = own_device(&access.client).await?;
        let devices = access.client.devices().await?.devices;
        Ok(devices
            .into_iter()
            .map(|device| CloudDevice {
                id: device.id,
                name: access
                    .recovery
                    .open_device_name(device.id, &device.label)
                    .ok(),
                created_at: device.created_at,
                current: own == Some(device.id),
            })
            .collect())
    }

    /// Révoque un appareil : il garde ses notes, sans plus rien échanger.
    pub async fn revoke_device(&self, profile: &ProfileId, device: DeviceId) -> Result<()> {
        let store = self.store(profile).await?;
        let access = self.access(profile, &store).await?;
        access.client.revoke_device(device).await
    }

    /// Enregistre l'accès d'un profil, ouvre son coffre et démarre sa tâche.
    pub(super) async fn install(
        &self,
        profile: &ProfileId,
        client: &CloudClient,
        token: AccessToken,
        recovery: RecoveryKey,
    ) -> Result<()> {
        let store = self.store(profile).await?;
        let own = client.with_token(token.clone());
        self.save_secrets(profile, &token, &recovery).await?;
        if let Err(error) = CloudSession::activate(own.clone(), recovery, &store).await {
            if let Err(error) = self.forget_secrets(profile).await {
                tracing::warn!(%error, "secrets d'une connexion échouée non effacés");
            }
            revoke_self(&own).await;
            return Err(error);
        }
        tracing::info!(profile = profile.as_str(), "profil branché sur le cloud");
        self.start_worker(profile);
        Ok(())
    }

    pub(super) async fn ensure_not_joined(&self, profile: &ProfileId) -> Result<()> {
        let store = self.store(profile).await?;
        match blocking(&store, |store| store.cloud_vault()).await? {
            Some(_) => Err(Error::AlreadyJoined),
            None => Ok(()),
        }
    }

    pub(super) async fn store(&self, profile: &ProfileId) -> Result<Arc<dyn CloudStore>> {
        let (profiles, profile) = (Arc::clone(&self.0.deps.profiles), profile.clone());
        off_thread(move || profiles.store(&profile)).await
    }

    /// L'accès enregistré du profil.
    pub(super) async fn access(
        &self,
        profile: &ProfileId,
        store: &Arc<dyn CloudStore>,
    ) -> Result<ProfileAccess> {
        let vault = blocking(store, |store| store.cloud_vault())
            .await?
            .ok_or(Error::NotJoined)?;
        let server = ServerAddress::parse(&vault.server).map_err(|_| Error::NotJoined)?;
        let secrets = Arc::clone(&self.0.deps.secrets);
        let profile = profile.clone();
        let (token, recovery) = off_thread(move || read_secrets(secrets.as_ref(), &profile))
            .await?
            .ok_or(Error::MissingSecret)?;
        Ok(ProfileAccess {
            client: CloudClient::new(server, Some(token))?,
            recovery,
        })
    }

    async fn save_secrets(
        &self,
        profile: &ProfileId,
        token: &AccessToken,
        recovery: &RecoveryKey,
    ) -> Result<()> {
        let secrets = Arc::clone(&self.0.deps.secrets);
        let [token_name, recovery_name] = names(profile);
        let token = Secret::new(token.as_str().as_bytes().to_vec());
        let recovery = Secret::new(recovery.as_bytes().to_vec());
        off_thread(move || {
            secrets.write(&token_name, &token)?;
            secrets.write(&recovery_name, &recovery)
        })
        .await
    }

    async fn forget_secrets(&self, profile: &ProfileId) -> Result<()> {
        let secrets = Arc::clone(&self.0.deps.secrets);
        let names = names(profile);
        off_thread(move || names.iter().try_for_each(|name| secrets.delete(name))).await
    }
}

/// Ajoute un appareil au compte et rend son jeton.
pub(super) async fn register(
    client: &CloudClient,
    recovery: &RecoveryKey,
    name: &DeviceName,
) -> Result<AccessToken> {
    let id = DeviceId::from_bytes(random()?);
    let token = AccessToken::from_bytes(&*random_key()?);
    let device = NewDevice {
        id,
        token_hash: token.hash(),
        label: recovery.seal_device_name(id, name.as_str())?,
    };
    client.add_device(&device).await?;
    Ok(token)
}

/// La clé tapée ouvre bien un coffre de ce compte : une faute créerait sinon un cloud vide.
async fn existing(client: &CloudClient, recovery: RecoveryKey) -> Result<RecoveryKey> {
    let vault = recovery.profile_vault()?;
    let known = client.vaults().await?.vaults;
    if known.iter().any(|known| known.id == vault) {
        Ok(recovery)
    } else {
        Err(Error::UnknownRecoveryKey)
    }
}

async fn own_device(client: &CloudClient) -> Result<Option<DeviceId>> {
    Ok(match client.access().await? {
        Access::Owner { device } => device,
        Access::Link { .. } => None,
    })
}

/// Rend le jeton de cet appareil inutilisable. Hors ligne, il reste dans « Appareils cloud »,
/// où l'utilisateur peut le révoquer.
pub(super) async fn revoke_self(client: &CloudClient) {
    let revoked = async {
        match own_device(client).await? {
            Some(device) => client.revoke_device(device).await,
            None => Ok(()),
        }
    };
    if let Err(error) = revoked.await {
        tracing::warn!(%error, "jeton de cet appareil non révoqué");
    }
}

/// Un secret reçu ou relu, `None` s'il est mal formé.
pub(super) fn token_of(secret: &Secret) -> Option<AccessToken> {
    std::str::from_utf8(secret.as_bytes())
        .ok()
        .and_then(AccessToken::parse)
}

pub(super) fn recovery_of(secret: &Secret) -> Option<RecoveryKey> {
    <[u8; 32]>::try_from(secret.as_bytes())
        .ok()
        .map(RecoveryKey::from_bytes)
}

fn names(profile: &ProfileId) -> [SecretName; 2] {
    [SecretKind::CloudToken, SecretKind::CloudRecoveryKey].map(|kind| SecretName {
        profile: profile.clone(),
        kind,
    })
}

/// `None` si l'un des deux manque ou est illisible.
fn read_secrets(
    secrets: &dyn SecretStore,
    profile: &ProfileId,
) -> AppResult<Option<(AccessToken, RecoveryKey)>> {
    let [token, recovery] = names(profile);
    let token = secrets.read(&token)?.as_ref().and_then(token_of);
    let recovery = secrets.read(&recovery)?.as_ref().and_then(recovery_of);
    Ok(token.zip(recovery))
}

async fn off_thread<T: Send + 'static>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Error::Storage(AppError::storage(error)))?
        .map_err(Error::Storage)
}
