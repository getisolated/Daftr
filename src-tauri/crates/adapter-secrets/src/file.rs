//! Repli : un fichier par secret, lisible par l'utilisateur seul.

use std::io::ErrorKind;
use std::path::PathBuf;

use app::ports::secrets::{Secret, SecretName, SecretStore};
use app::{AppError, AppResult};
use platform::private_file;

/// Les secrets dans un dossier, créé au premier enregistrement.
#[derive(Debug, Clone)]
pub struct FileSecrets {
    folder: PathBuf,
}

impl FileSecrets {
    /// Garde les secrets dans `folder`.
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn path(&self, name: &SecretName) -> PathBuf {
        self.folder.join(name.to_string())
    }
}

impl SecretStore for FileSecrets {
    fn read(&self, name: &SecretName) -> AppResult<Option<Secret>> {
        match std::fs::read(self.path(name)) {
            Ok(bytes) => Ok(Some(Secret::new(bytes))),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(AppError::file_system(error)),
        }
    }

    fn write(&self, name: &SecretName, secret: &Secret) -> AppResult<()> {
        std::fs::create_dir_all(&self.folder).map_err(AppError::file_system)?;
        private_file::replace(&self.path(name), secret.as_bytes()).map_err(AppError::file_system)
    }

    fn delete(&self, name: &SecretName) -> AppResult<()> {
        match std::fs::remove_file(self.path(name)) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(AppError::file_system(error)),
            Ok(()) | Err(_) => Ok(()),
        }
    }
}
