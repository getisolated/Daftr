//! Port des secrets d'un profil : jeton du serveur cloud, clé de récupération, secrets des
//! liens reçus. Jamais dans la base ni dans les réglages, qui se copient et s'exportent.

use std::fmt;

use domain::profile::ProfileId;
use zeroize::Zeroizing;

use crate::AppResult;

/// Un secret, effacé de la mémoire à l'abandon et absent des traces.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<Vec<u8>>);

impl Secret {
    /// Enveloppe des octets secrets.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// Les octets.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(******)")
    }
}

/// Nature d'un secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecretKind {
    /// Jeton de cet appareil sur le serveur cloud.
    CloudToken,
    /// Clé de récupération du cloud.
    CloudRecoveryKey,
    /// Secret d'un lien de partage reçu, par identifiant de lien.
    CloudLink([u8; 16]),
}

/// Quel secret, de quel profil.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretName {
    /// Le profil.
    pub profile: ProfileId,
    /// La nature.
    pub kind: SecretKind,
}

/// Nom stable, sans distinction de casse : il sert de clé dans le coffre du système et de nom
/// de fichier.
impl fmt::Display for SecretName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.", self.profile.as_str())?;
        match self.kind {
            SecretKind::CloudToken => formatter.write_str("cloud-token"),
            SecretKind::CloudRecoveryKey => formatter.write_str("cloud-recovery-key"),
            SecretKind::CloudLink(link) => {
                formatter.write_str("cloud-link-")?;
                link.iter()
                    .try_for_each(|byte| write!(formatter, "{byte:02x}"))
            }
        }
    }
}

/// Garde les secrets hors de portée des autres utilisateurs de la machine.
pub trait SecretStore: Send + Sync {
    /// Le secret, `None` s'il n'a jamais été enregistré. Un coffre verrouillé ou absent est
    /// une erreur, jamais `None` : le cloud paraîtrait désactivé.
    fn read(&self, name: &SecretName) -> AppResult<Option<Secret>>;
    /// Enregistre ou remplace le secret.
    fn write(&self, name: &SecretName, secret: &Secret) -> AppResult<()>;
    /// Efface le secret ; sans effet s'il n'existe pas.
    fn delete(&self, name: &SecretName) -> AppResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_stable_and_lowercase() {
        let name = |kind| {
            let profile = ProfileId::parse("work").unwrap();
            SecretName { profile, kind }.to_string()
        };
        assert_eq!(name(SecretKind::CloudToken), "work.cloud-token");
        assert_eq!(
            name(SecretKind::CloudRecoveryKey),
            "work.cloud-recovery-key"
        );
        assert_eq!(
            name(SecretKind::CloudLink([0xAB; 16])),
            format!("work.cloud-link-{}", "ab".repeat(16))
        );
    }

    #[test]
    fn a_secret_stays_out_of_debug_output() {
        assert_eq!(format!("{:?}", Secret::new(vec![1, 2])), "Secret(******)");
    }
}
