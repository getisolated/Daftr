//! Écriture des octets dans le JSON et les adresses : base64url sans remplissage, ou
//! hexadécimal minuscule.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub(crate) fn to_base64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn from_base64(text: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(text).ok()
}

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    use fmt::Write;

    bytes.iter().fold(String::new(), |mut text, byte| {
        // Écrire dans une `String` n'échoue jamais
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Hexadécimal minuscule strict : une seule écriture par valeur, comparable comme un texte.
pub(crate) fn from_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let is_digit = |byte: &u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    if text.len() != 2 * N || !text.as_bytes().iter().all(is_digit) {
        return None;
    }
    let mut bytes = [0_u8; N];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(2 * index..2 * index + 2)?, 16).ok()?;
    }
    Some(bytes)
}

/// Octets chiffrés que le serveur garde sans les comprendre (trousseau, nom, demande de
/// liaison). En base64url sans remplissage dans le JSON.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Opaque(Vec<u8>);

impl Opaque {
    /// Les octets reçus ou à envoyer.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Les octets.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Opaque {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Opaque({} octets)", self.0.len())
    }
}

impl Serialize for Opaque {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&to_base64(&self.0))
    }
}

impl<'de> Deserialize<'de> for Opaque {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        from_base64(&text)
            .map(Self)
            .ok_or_else(|| serde::de::Error::custom("base64url attendu"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hexadecimal_has_a_single_spelling() {
        assert_eq!(to_hex(&[0x00, 0xab]), "00ab");
        assert_eq!(from_hex::<2>("00ab"), Some([0x00, 0xab]));
        for bad in ["00AB", "00a", "00abcd", "00ag", "+0ab", "é00"] {
            assert_eq!(from_hex::<2>(bad), None, "{bad}");
        }
    }

    #[test]
    fn opaque_bytes_travel_as_base64url() {
        let opaque = Opaque::new(vec![0xfb, 0xff, 0x00]);
        let json = serde_json::to_string(&opaque).unwrap();
        assert_eq!(json, "\"-_8A\"");
        assert_eq!(serde_json::from_str::<Opaque>(&json).unwrap(), opaque);
        assert!(serde_json::from_str::<Opaque>("\"+/8A\"").is_err());
        assert!(serde_json::from_str::<Opaque>("\"-_8=\"").is_err());
    }
}
