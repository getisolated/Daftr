//! Synchronisation du coffre d'un profil : recevoir, fusionner, envoyer. L'application décide
//! quand lancer un passage ; un passage interrompu reprend au suivant sans rien perdre.

mod body;
mod push;
mod receive;

use std::sync::Arc;

use app::AppError;
use app::ports::cloud::{CloudApplied, CloudDoc, CloudStore};
use cloud_protocol::VaultId;
use cloud_protocol::messages::{Limits, NewVault};

use crate::client::CloudClient;
use crate::crypto::{Holder, RecoveryKey, VaultKeys};
use crate::error::{Error, Result};

/// Reprises d'un passage : chacune suit un conflit, une clé changée ou un serveur restauré.
/// Au-delà, le passage suivant continuera.
const MAX_ROUNDS: usize = 6;

/// Effet d'un passage, rempli au fur et à mesure : valable même si le passage échoue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloudReport {
    /// Ce qui a changé dans le profil.
    pub applied: CloudApplied,
    /// Versions envoyées.
    pub sent: usize,
    /// Documents trop gros pour ce serveur.
    pub too_large: Vec<CloudDoc>,
    /// Le serveur est plein.
    pub quota_full: bool,
}

/// Accès ouvert au coffre d'un profil. Les clés restent en mémoire.
pub struct CloudSession {
    client: CloudClient,
    recovery: RecoveryKey,
    vault: VaultId,
    keys: VaultKeys,
    limits: Limits,
}

impl CloudSession {
    /// Active le cloud d'un profil : crée son coffre, ou ouvre celui qui existe déjà.
    pub async fn activate(
        client: CloudClient,
        recovery: RecoveryKey,
        store: &Arc<dyn CloudStore>,
    ) -> Result<Self> {
        let limits = client.info().await?.limits;
        let vault = recovery.profile_vault()?;
        let keys = VaultKeys::generate(vault)?;
        let new = NewVault {
            id: vault,
            keyring: keys.seal_keyring(Holder::Owner, &recovery.wrapping_key()?)?,
        };
        let created = client.create_vault(&new).await?;
        let mut session = Self {
            client,
            recovery,
            vault,
            keys,
            limits,
        };
        if !created.created {
            session.refresh_keys().await?;
        }
        let epoch = created.epoch;
        let server = session.client.server().to_string();
        blocking(store, move |store| {
            store.join_cloud(vault.as_bytes(), &server, &epoch)
        })
        .await?;
        Ok(session)
    }

    /// Ouvre le coffre d'un profil déjà branché. Un coffre disparu du serveur est une erreur :
    /// il n'est jamais recréé en silence.
    pub async fn open(
        client: CloudClient,
        recovery: RecoveryKey,
        store: &Arc<dyn CloudStore>,
    ) -> Result<Self> {
        let limits = client.info().await?.limits;
        let vault = recovery.profile_vault()?;
        let keys = read_keys(&client, &recovery, vault).await?;
        // Une mise à jour de l'application a pu apprendre à lire ces objets
        blocking(store, |store| match store.cloud_vault()? {
            Some(known) if store.has_unreadable()? => store.restart_cloud(&known.epoch),
            _ => Ok(()),
        })
        .await?;
        Ok(Self {
            client,
            recovery,
            vault,
            keys,
            limits,
        })
    }

    /// Le client de cette session.
    pub fn client(&self) -> &CloudClient {
        &self.client
    }

    /// La clé de récupération du profil.
    pub fn recovery(&self) -> &RecoveryKey {
        &self.recovery
    }

    /// Un passage complet : reçoit tout, puis envoie tout ce qui a changé ici.
    pub async fn sync(
        &mut self,
        store: &Arc<dyn CloudStore>,
        report: &mut CloudReport,
    ) -> Result<()> {
        for _ in 0..MAX_ROUNDS {
            self.receive(store, report).await?;
            if self.push(store, report).await? == Round::Settled {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Relit le trousseau : une autre session a changé la clé du coffre.
    async fn refresh_keys(&mut self) -> Result<()> {
        self.keys = read_keys(&self.client, &self.recovery, self.vault).await?;
        Ok(())
    }
}

/// Suite à donner après un envoi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Round {
    /// Rien de plus à faire.
    Settled,
    /// Recevoir de nouveau, puis renvoyer.
    Again,
}

async fn read_keys(
    client: &CloudClient,
    recovery: &RecoveryKey,
    vault: VaultId,
) -> Result<VaultKeys> {
    let keyring = client.keyring(vault).await?;
    let wrapping = recovery.wrapping_key()?;
    Ok(VaultKeys::open_keyring(
        vault,
        Holder::Owner,
        &wrapping,
        keyring.generation,
        &keyring.keyring,
    )?)
}

/// Accès au stockage hors des threads du réseau.
pub(crate) async fn blocking<T: Send + 'static>(
    store: &Arc<dyn CloudStore>,
    work: impl FnOnce(&dyn CloudStore) -> app::AppResult<T> + Send + 'static,
) -> Result<T> {
    let store = Arc::clone(store);
    tokio::task::spawn_blocking(move || work(store.as_ref()))
        .await
        .map_err(|error| Error::Storage(AppError::storage(error)))?
        .map_err(Error::Storage)
}
