//! Chiffrement de bout en bout. Format figé par des vecteurs calculés hors de ce code.
//!
//! - Clés dérivées par HKDF-SHA-256, une étiquette par usage.
//! - Contenu chiffré par XChaCha20-Poly1305, avec un nonce aléatoire de 24 octets.
//! - Chaque donnée est liée à sa place (coffre, objet, destinataire) par les données associées.

mod keyring;
mod link;
mod object;
mod pairing;
mod recovery;
mod seal;
#[cfg(test)]
mod tests;

pub use keyring::{Holder, VaultKeys};
pub use link::LinkSecret;
pub use object::{Content, ObjectName, Opened};
pub use pairing::{
    PairingCandidate, PairingCode, PairingConfig, PairingRequester, PairingSecret, PairingUriError,
};
pub use recovery::RecoveryKey;
pub use seal::WrappingKey;

use zeroize::Zeroizing;

use crate::error::CryptoError;

/// Clé de 32 octets, effacée de la mémoire à l'abandon.
type Key = Zeroizing<[u8; 32]>;

pub(crate) fn random<const N: usize>() -> Result<[u8; N], CryptoError> {
    let mut bytes = [0_u8; N];
    getrandom::fill(&mut bytes).map_err(|_| CryptoError::Random)?;
    Ok(bytes)
}

pub(crate) fn random_key() -> Result<Key, CryptoError> {
    let mut key = Key::default();
    getrandom::fill(key.as_mut_slice()).map_err(|_| CryptoError::Random)?;
    Ok(key)
}

/// Dérive `N` octets de `secret` pour un usage donné.
fn derive<const N: usize>(
    secret: &[u8],
    salt: &[u8],
    usage: &str,
) -> Result<Zeroizing<[u8; N]>, CryptoError> {
    let mut bytes = Zeroizing::new([0_u8; N]);
    hkdf::Hkdf::<sha2::Sha256>::new(Some(salt), secret)
        .expand(usage.as_bytes(), bytes.as_mut_slice())
        .map_err(|_| CryptoError::Malformed)?;
    Ok(bytes)
}
