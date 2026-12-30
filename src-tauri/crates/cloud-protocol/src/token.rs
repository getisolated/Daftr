//! Jetons d'accès et leur empreinte, seule valeur gardée par le serveur.

use std::fmt;

use sha2::{Digest, Sha256};

use crate::codec::{from_hex, to_base64, to_hex};
use crate::ids::id_type;

/// Au-delà, ce n'est pas un jeton : certains serveurs web refusent les longs en-têtes.
const MAX_LENGTH: usize = 512;

/// Jeton envoyé dans `Authorization: Bearer`. N'apparaît jamais dans les traces.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken(String);

impl AccessToken {
    /// Le jeton de 32 octets aléatoires ou dérivés d'un secret.
    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        Self(to_base64(bytes))
    }

    /// Un jeton saisi (celui d'installation), espaces autour retirés. `None` s'il contient
    /// un caractère interdit dans l'en-tête `Bearer`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~+/=".contains(&byte);
        let valid = !text.is_empty() && text.len() <= MAX_LENGTH && text.bytes().all(allowed);
        valid.then(|| Self(text.to_owned()))
    }

    /// Le jeton tel qu'écrit dans l'en-tête.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// L'empreinte gardée par le serveur.
    pub fn hash(&self) -> TokenHash {
        TokenHash::from_bytes(Sha256::digest(self.0.as_bytes()).into())
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AccessToken(******)")
    }
}

id_type! {
    /// SHA-256 du jeton tel qu'écrit dans l'en-tête. Sans sel : un jeton a au moins 128 bits
    /// d'aléa, il ne se devine pas à partir de son empreinte.
    TokenHash, 32, to_hex, from_hex::<32>
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_covers_the_text_of_the_header() {
        let token = AccessToken::parse(" abc ").unwrap();
        assert_eq!(
            token.hash().to_string(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn tokens_that_would_break_the_header_are_refused() {
        for bad in ["", "  ", "a b", "a\r\nX-Evil: 1", "é", &"a".repeat(513)] {
            assert!(AccessToken::parse(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn the_token_stays_out_of_debug_output() {
        let token = AccessToken::parse("secret-token").unwrap();
        assert!(!format!("{token:?}").contains("secret"));
    }
}
