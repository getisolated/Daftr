//! Choix entre le coffre du système et le repli.
//!
//! Le repli ne contient un secret que si le coffre a refusé la dernière écriture : il est donc
//! toujours le plus récent, et se lit en premier.

use app::AppResult;
use app::ports::secrets::{Secret, SecretName, SecretStore};

/// Écrit dans `primary`, ou dans `fallback` s'il est indisponible.
pub struct FallbackSecrets<P, F> {
    primary: P,
    fallback: F,
}

impl<P: SecretStore, F: SecretStore> FallbackSecrets<P, F> {
    /// Combine deux coffres.
    pub fn new(primary: P, fallback: F) -> Self {
        Self { primary, fallback }
    }
}

impl<P: SecretStore, F: SecretStore> SecretStore for FallbackSecrets<P, F> {
    fn read(&self, name: &SecretName) -> AppResult<Option<Secret>> {
        match self.fallback.read(name)? {
            Some(secret) => Ok(Some(secret)),
            None => self.primary.read(name),
        }
    }

    fn write(&self, name: &SecretName, secret: &Secret) -> AppResult<()> {
        match self.primary.write(name, secret) {
            // Une ancienne copie du repli masquerait celle-ci
            Ok(()) => self.fallback.delete(name),
            Err(error) => {
                tracing::warn!(%error, "coffre du système indisponible : secret en fichier");
                self.fallback.write(name, secret)
            }
        }
    }

    fn delete(&self, name: &SecretName) -> AppResult<()> {
        let Err(error) = self.primary.delete(name) else {
            return self.fallback.delete(name);
        };
        // Sans aucun coffre sur la machine, le secret du repli doit pouvoir être effacé
        if self.fallback.read(name)?.is_none() {
            return Err(error);
        }
        tracing::warn!(%error, "coffre du système indisponible : seul le fichier est effacé");
        self.fallback.delete(name)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use app::AppError;
    use app::ports::secrets::SecretKind;
    use domain::profile::ProfileId;
    use platform::sync::lock;

    use super::*;
    use crate::FileSecrets;

    /// Coffre du système qui peut se verrouiller.
    #[derive(Default)]
    struct Vault {
        secrets: Mutex<HashMap<SecretName, Secret>>,
        locked: AtomicBool,
    }

    impl Vault {
        fn check(&self) -> AppResult<()> {
            if self.locked.load(Ordering::SeqCst) {
                Err(AppError::storage("locked"))
            } else {
                Ok(())
            }
        }
    }

    impl SecretStore for &Vault {
        fn read(&self, name: &SecretName) -> AppResult<Option<Secret>> {
            self.check()?;
            Ok(lock(&self.secrets).get(name).cloned())
        }

        fn write(&self, name: &SecretName, secret: &Secret) -> AppResult<()> {
            self.check()?;
            lock(&self.secrets).insert(name.clone(), secret.clone());
            Ok(())
        }

        fn delete(&self, name: &SecretName) -> AppResult<()> {
            self.check()?;
            lock(&self.secrets).remove(name);
            Ok(())
        }
    }

    fn name() -> SecretName {
        SecretName {
            profile: ProfileId::default_profile(),
            kind: SecretKind::CloudRecoveryKey,
        }
    }

    fn secret(text: &str) -> Secret {
        Secret::new(text.as_bytes().to_vec())
    }

    #[test]
    fn a_file_is_used_only_while_the_vault_refuses() {
        let (vault, folder) = (Vault::default(), tempfile::tempdir().unwrap());
        let files = FileSecrets::new(folder.path().join("secrets"));
        let secrets = FallbackSecrets::new(&vault, files.clone());

        secrets.write(&name(), &secret("one")).unwrap();
        assert_eq!(files.read(&name()).unwrap(), None);

        vault.locked.store(true, Ordering::SeqCst);
        secrets.write(&name(), &secret("two")).unwrap();
        assert_eq!(secrets.read(&name()).unwrap(), Some(secret("two")));

        // Le coffre, de retour, contient encore l'ancienne valeur
        vault.locked.store(false, Ordering::SeqCst);
        assert_eq!(secrets.read(&name()).unwrap(), Some(secret("two")));

        secrets.write(&name(), &secret("three")).unwrap();
        assert_eq!(files.read(&name()).unwrap(), None);
        assert_eq!(secrets.read(&name()).unwrap(), Some(secret("three")));
    }

    #[test]
    fn a_locked_vault_is_not_an_absent_secret() {
        let (vault, folder) = (Vault::default(), tempfile::tempdir().unwrap());
        let secrets = FallbackSecrets::new(&vault, FileSecrets::new(folder.path().into()));
        assert_eq!(secrets.read(&name()).unwrap(), None);
        vault.locked.store(true, Ordering::SeqCst);
        assert!(secrets.read(&name()).is_err());
    }

    #[test]
    fn deleting_forgets_both_copies() {
        let (vault, folder) = (Vault::default(), tempfile::tempdir().unwrap());
        let files = FileSecrets::new(folder.path().into());
        let secrets = FallbackSecrets::new(&vault, files.clone());
        secrets.write(&name(), &secret("old")).unwrap();
        files.write(&name(), &secret("new")).unwrap();
        secrets.delete(&name()).unwrap();
        assert_eq!(secrets.read(&name()).unwrap(), None);
    }

    #[test]
    fn without_a_vault_only_a_secret_in_a_file_can_be_deleted() {
        let (vault, folder) = (Vault::default(), tempfile::tempdir().unwrap());
        vault.locked.store(true, Ordering::SeqCst);
        let files = FileSecrets::new(folder.path().into());
        let secrets = FallbackSecrets::new(&vault, files.clone());
        secrets.write(&name(), &secret("x")).unwrap();
        secrets.delete(&name()).unwrap();
        assert_eq!(files.read(&name()).unwrap(), None);
        assert!(secrets.delete(&name()).is_err());
    }
}
