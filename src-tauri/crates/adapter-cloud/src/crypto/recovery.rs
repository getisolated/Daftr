//! Clé de récupération d'un profil, et ce qui en découle.
//!
//! Écriture : base32 de Crockford (sans I, L, O ni U), de `clé ‖ contrôle`, où le contrôle est
//! le début d'un SHA-256. 35 octets donnent exactement 56 caractères, en 14 groupes de 4.

use std::fmt;

use cloud_protocol::{DeviceId, Opaque, VaultId};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::{Key, WrappingKey, derive, random_key};
use crate::error::CryptoError;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CHECK_LABEL: &[u8] = b"daftr-cloud/v1/recovery-check";
const CHECK_BYTES: usize = 3;
const TEXT_CHARS: usize = 56;
const GROUP_CHARS: usize = 4;
const DEVICE_LABEL: &[u8] = b"daftr-cloud/v1/device-name";

/// Clé de récupération : 32 octets aléatoires. Qui la possède, avec un jeton du serveur, lit
/// tout le cloud du profil.
#[derive(Clone)]
pub struct RecoveryKey(Key);

impl RecoveryKey {
    /// Une nouvelle clé, à l'activation du cloud.
    pub fn generate() -> Result<Self, CryptoError> {
        random_key().map(Self)
    }

    /// Une clé enregistrée.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Key::new(bytes))
    }

    /// Les 32 octets, pour le coffre du système.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// La clé à afficher et à sauvegarder.
    ///
    /// ```
    /// use adapter_cloud::crypto::RecoveryKey;
    ///
    /// let key = RecoveryKey::from_bytes([0; 32]);
    /// let text = key.to_text();
    /// assert!(text.starts_with("0000-0000-"));
    /// assert_eq!(RecoveryKey::parse(&text).unwrap().as_bytes(), &[0; 32]);
    /// ```
    pub fn to_text(&self) -> Zeroizing<String> {
        let bytes = Zeroizing::new([self.0.as_slice(), &check(&self.0)].concat());
        let mut text = Zeroizing::new(String::with_capacity(TEXT_CHARS + TEXT_CHARS / GROUP_CHARS));
        for index in 0..TEXT_CHARS {
            if index > 0 && index % GROUP_CHARS == 0 {
                text.push('-');
            }
            text.push(char::from(ALPHABET[usize::from(five_bits(&bytes, index))]));
        }
        text
    }

    /// Lit une clé saisie : espaces, tirets et casse ignorés, `O` lu `0`, `I` et `L` lus `1`.
    /// `None` si elle est incomplète ou si le contrôle échoue (faute de frappe).
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(digit)
            .collect::<Option<Vec<u8>>>()
            .map(Zeroizing::new)?;
        if digits.len() != TEXT_CHARS {
            return None;
        }
        let bytes = Zeroizing::new(to_bytes(&digits));
        let (key, received) = bytes.split_first_chunk::<32>()?;
        (received == check(key)).then(|| Self::from_bytes(*key))
    }

    /// Identifiant du coffre du profil : une saisie de la clé suffit à le retrouver.
    pub fn profile_vault(&self) -> Result<VaultId, CryptoError> {
        let bytes = derive(self.0.as_slice(), b"", "daftr-cloud/v1/profile-vault")?;
        Ok(VaultId::from_bytes(*bytes))
    }

    /// Clé des trousseaux du propriétaire, pour tous les coffres du profil.
    pub fn wrapping_key(&self) -> Result<WrappingKey, CryptoError> {
        derive(self.0.as_slice(), b"", "daftr-cloud/v1/owner-keyring").map(WrappingKey)
    }

    /// Chiffre le nom d'un appareil.
    pub fn seal_device_name(&self, id: DeviceId, name: &str) -> Result<Opaque, CryptoError> {
        let sealed = self
            .device_name_key()?
            .seal(&device_context(id), name.as_bytes())?;
        Ok(Opaque::new(sealed))
    }

    /// Lit le nom d'un appareil. Échoue pour un appareil d'un autre profil, qui utilise le
    /// même compte avec une autre clé.
    pub fn open_device_name(&self, id: DeviceId, sealed: &Opaque) -> Result<String, CryptoError> {
        let plain = self
            .device_name_key()?
            .open(&device_context(id), sealed.as_bytes())?;
        String::from_utf8(plain.to_vec()).map_err(|_| CryptoError::Malformed)
    }

    fn device_name_key(&self) -> Result<WrappingKey, CryptoError> {
        derive(self.0.as_slice(), b"", "daftr-cloud/v1/device-names").map(WrappingKey)
    }
}

fn device_context(id: DeviceId) -> Vec<u8> {
    [DEVICE_LABEL, id.as_bytes()].concat()
}

fn check(key: &[u8; 32]) -> [u8; CHECK_BYTES] {
    let digest = Sha256::new()
        .chain_update(CHECK_LABEL)
        .chain_update(key)
        .finalize();
    [digest[0], digest[1], digest[2]]
}

/// Le groupe de 5 bits de rang `index`, bits de poids fort d'abord.
fn five_bits(bytes: &[u8], index: usize) -> u8 {
    let bit = index * 5;
    let at = |offset: usize| u16::from(bytes.get(bit / 8 + offset).copied().unwrap_or(0));
    let window = (at(0) << 8) | at(1);
    u8::try_from((window >> (11 - bit % 8)) & 0x1F).unwrap_or(0)
}

fn to_bytes(digits: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0_u8; digits.len() * 5 / 8];
    for (index, digit) in digits.iter().enumerate() {
        for shift in 0..5 {
            let bit = index * 5 + shift;
            bytes[bit / 8] |= ((digit >> (4 - shift)) & 1) << (7 - bit % 8);
        }
    }
    bytes
}

fn digit(character: char) -> Option<u8> {
    let normalized = match character.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        other => other,
    };
    let position = ALPHABET
        .iter()
        .position(|letter| char::from(*letter) == normalized)?;
    u8::try_from(position).ok()
}

/// La clé n'apparaît jamais dans les traces.
impl fmt::Debug for RecoveryKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RecoveryKey(******)")
    }
}
