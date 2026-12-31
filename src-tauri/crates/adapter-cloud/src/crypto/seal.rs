//! Primitive commune, et enveloppe des petites données : `version ‖ nonce ‖ chiffré`.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

use super::{Key, random};
use crate::error::CryptoError;

pub(super) const NONCE_BYTES: usize = 24;

const VERSION: u8 = 1;

pub(super) fn encrypt(
    key: &Key,
    nonce: &[u8; NONCE_BYTES],
    associated: &[u8],
    plain: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let payload = Payload {
        msg: plain,
        aad: associated,
    };
    cipher(key)
        .encrypt(&XNonce::from(*nonce), payload)
        .map_err(|_| CryptoError::Malformed)
}

pub(super) fn decrypt(
    key: &Key,
    nonce: &[u8; NONCE_BYTES],
    associated: &[u8],
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    let payload = Payload {
        msg: sealed,
        aad: associated,
    };
    cipher(key)
        .decrypt(&XNonce::from(*nonce), payload)
        .map(Zeroizing::new)
        .map_err(|_| CryptoError::Decrypt)
}

fn cipher(key: &Key) -> XChaCha20Poly1305 {
    let key: &[u8; 32] = key;
    XChaCha20Poly1305::new(key.into())
}

/// Clé qui chiffre les trousseaux et les noms destinés à un seul type d'accès.
#[derive(Clone)]
pub struct WrappingKey(pub(super) Key);

impl WrappingKey {
    /// Chiffre `plain`, lié à `context` : la donnée ne s'ouvre pas ailleurs.
    pub(super) fn seal(&self, context: &[u8], plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.seal_with(&random()?, context, plain)
    }

    pub(super) fn seal_with(
        &self,
        nonce: &[u8; NONCE_BYTES],
        context: &[u8],
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let sealed = encrypt(&self.0, nonce, context, plain)?;
        Ok([&[VERSION], nonce.as_slice(), &sealed].concat())
    }

    /// Ouvre ce que [`seal`](Self::seal) a produit avec le même contexte.
    pub(super) fn open(
        &self,
        context: &[u8],
        bytes: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
        let (&version, rest) = bytes.split_first().ok_or(CryptoError::Malformed)?;
        if version != VERSION {
            return Err(CryptoError::Version(version));
        }
        let (nonce, sealed) = rest
            .split_first_chunk::<NONCE_BYTES>()
            .ok_or(CryptoError::Malformed)?;
        decrypt(&self.0, nonce, context, sealed)
    }
}
