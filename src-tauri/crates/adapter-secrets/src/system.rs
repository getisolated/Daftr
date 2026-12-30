//! Coffre du système : Gestionnaire d'identification (Windows), Trousseau (macOS), Secret
//! Service (Linux), Keystore (Android).

use std::sync::Arc;

use app::ports::secrets::{Secret, SecretName, SecretStore};
use app::{AppError, AppResult};
use keyring_core::{CredentialStore, Entry, Error};

/// Les secrets dans le coffre du système, rangés sous un nom de service.
///
/// Le coffre est rouvert à chaque appel : il peut être démarré ou déverrouillé après
/// l'application, et les accès sont rares. Sous Android, `ndk-context` doit être initialisé
/// (Tauri le fait).
#[derive(Debug, Clone)]
pub struct SystemSecrets {
    service: String,
}

impl SystemSecrets {
    /// `service` : le nom sous lequel l'utilisateur voit les secrets dans son coffre.
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, name: &SecretName) -> AppResult<Entry> {
        let store = open().map_err(unavailable)?;
        entry_in(&store, &self.service, &name.to_string()).map_err(unavailable)
    }
}

impl SecretStore for SystemSecrets {
    fn read(&self, name: &SecretName) -> AppResult<Option<Secret>> {
        match self.entry(name)?.get_secret() {
            Ok(bytes) => Ok(Some(Secret::new(bytes))),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(unavailable(error)),
        }
    }

    fn write(&self, name: &SecretName, secret: &Secret) -> AppResult<()> {
        self.entry(name)?
            .set_secret(secret.as_bytes())
            .map_err(unavailable)
    }

    fn delete(&self, name: &SecretName) -> AppResult<()> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(unavailable(error)),
        }
    }
}

/// Seulement la nature de l'échec : certaines erreurs transportent le secret lu.
fn unavailable(error: Error) -> AppError {
    AppError::storage(match error {
        Error::PlatformFailure(cause) => format!("system vault failure: {cause}"),
        Error::NoStorageAccess(cause) => format!("system vault locked: {cause}"),
        Error::TooLong(..) => "secret too long for the system vault".to_owned(),
        _ => "system vault unavailable".to_owned(),
    })
}

#[cfg(windows)]
fn open() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}

#[cfg(target_os = "macos")]
fn open() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
}

#[cfg(target_os = "linux")]
fn open() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(zbus_secret_service_keyring_store::Store::new()?)
}

#[cfg(target_os = "android")]
fn open() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(android_native_keyring_store::Store::new()?)
}

#[cfg(not(any(
    windows,
    target_os = "macos",
    target_os = "linux",
    target_os = "android"
)))]
fn open() -> keyring_core::Result<Arc<CredentialStore>> {
    Err(Error::NoDefaultStore)
}

/// Par défaut, un secret Windows suit l'utilisateur sur les autres machines de son domaine :
/// un jeton est propre à un appareil, il reste donc sur celui-ci.
#[cfg(windows)]
fn entry_in(
    store: &Arc<CredentialStore>,
    service: &str,
    user: &str,
) -> keyring_core::Result<Entry> {
    let local = std::collections::HashMap::from([("persistence", "Local")]);
    Entry::new_in_store_with_modifiers(store, service, user, &local)
}

#[cfg(not(windows))]
fn entry_in(
    store: &Arc<CredentialStore>,
    service: &str,
    user: &str,
) -> keyring_core::Result<Entry> {
    Entry::new_in_store(store, service, user)
}

/// Touche au vrai coffre de la session, sous un nom de service propre au test. Sous Linux, un
/// serveur de CI n'en a pas ; sous macOS, il peut demander une confirmation.
#[cfg(all(test, windows))]
mod tests {
    use app::ports::secrets::SecretKind;
    use domain::profile::ProfileId;

    use super::*;

    #[test]
    fn the_windows_vault_keeps_replaces_and_forgets() {
        let secrets = SystemSecrets::new(format!("adapter-secrets-test-{}", std::process::id()));
        let name = SecretName {
            profile: ProfileId::default_profile(),
            kind: SecretKind::CloudToken,
        };
        assert_eq!(secrets.read(&name).unwrap(), None);
        for bytes in [vec![0, 159, 146, 150], vec![7; 32]] {
            let secret = Secret::new(bytes);
            secrets.write(&name, &secret).unwrap();
            assert_eq!(secrets.read(&name).unwrap(), Some(secret));
        }
        secrets.delete(&name).unwrap();
        secrets.delete(&name).unwrap();
        assert_eq!(secrets.read(&name).unwrap(), None);
    }

    #[test]
    fn a_secret_too_long_for_the_vault_is_an_error() {
        let secrets = SystemSecrets::new(format!("adapter-secrets-long-{}", std::process::id()));
        let name = SecretName {
            profile: ProfileId::default_profile(),
            kind: SecretKind::CloudToken,
        };
        assert!(secrets.write(&name, &Secret::new(vec![1; 10_000])).is_err());
        assert_eq!(secrets.read(&name).unwrap(), None);
    }
}
