//! Liaison d'un appareil au cloud d'un profil, par QR code ou lien collé.
//!
//! 1. Le QR code donne l'adresse du serveur, un identifiant et un secret `k`.
//! 2. Le nouvel appareil envoie sa clé publique X25519 et son nom, chiffrés avec `k`.
//! 3. Les deux écrans affichent un même code, tiré de `k` et de cette clé : l'utilisateur
//!    vérifie que la demande vient bien de l'appareil qu'il tient.
//! 4. La configuration est chiffrée avec `k` et l'échange X25519 : ni le serveur ni quelqu'un
//!    qui a photographié le QR code ne peuvent la lire.

use std::fmt;

use cloud_protocol::{AccessToken, AddressError, Opaque, PairingId, ServerAddress};
use curve25519_dalek::MontgomeryPoint;
use domain::sync::DeviceName;
use serde::{Deserialize, Serialize};
use url::Url;
use zeroize::Zeroizing;

use super::{Key, RecoveryKey, WrappingKey, derive, random, random_key};
use crate::error::CryptoError;

const URI_VERSION: &str = "1";
const REQUEST_LABEL: &[u8] = b"daftr-cloud/v1/pairing-request";
const ANSWER_LABEL: &[u8] = b"daftr-cloud/v1/pairing-answer";
const CODE_VALUES: u32 = 1_000_000;

/// Contenu d'un QR code ou d'un lien de liaison refusé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PairingUriError {
    /// Ce n'est pas un lien de liaison.
    #[error("not a cloud pairing link")]
    Invalid,
    /// Lien d'une version plus récente : mettre l'application à jour.
    #[error("cloud pairing link from a newer version")]
    Newer,
    /// Adresse de serveur refusée.
    #[error(transparent)]
    Address(#[from] AddressError),
}

/// Identifiant et secret d'une liaison. Le secret n'est jamais envoyé au serveur.
#[derive(Clone)]
pub struct PairingSecret {
    id: PairingId,
    secret: Key,
}

impl PairingSecret {
    /// Une nouvelle liaison.
    pub fn generate() -> Result<Self, CryptoError> {
        Ok(Self {
            id: PairingId::from_bytes(random()?),
            secret: random_key()?,
        })
    }

    /// Une liaison connue.
    pub fn from_parts(id: PairingId, secret: [u8; 32]) -> Self {
        Self {
            id,
            secret: Key::new(secret),
        }
    }

    /// Identifiant, connu du serveur.
    pub fn id(&self) -> PairingId {
        self.id
    }

    /// Jeton du nouvel appareil pour cette liaison seulement.
    pub fn token(&self) -> Result<AccessToken, CryptoError> {
        let bytes = self.derive("daftr-cloud/v1/pairing/token")?;
        Ok(AccessToken::from_bytes(&bytes))
    }

    /// Texte du QR code, ou lien à coller.
    pub fn to_uri(&self, server: &ServerAddress) -> Zeroizing<String> {
        // Un jeton est l'écriture base64url de 32 octets : la même que celle du secret
        let secret = AccessToken::from_bytes(&self.secret);
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("v", URI_VERSION)
            .append_pair("s", &server.to_string())
            .append_pair("i", &self.id.to_string())
            .append_pair("k", secret.as_str())
            .finish();
        Zeroizing::new(format!("daftr://cloud/link?{query}"))
    }

    /// Lit un QR code ou un lien collé. Un paramètre inconnu est ignoré.
    pub fn parse_uri(text: &str) -> Result<(ServerAddress, Self), PairingUriError> {
        let url = Url::parse(text.trim()).map_err(|_| PairingUriError::Invalid)?;
        let place = (url.scheme(), url.host_str(), url.path());
        if place != ("daftr", Some("cloud"), "/link") {
            return Err(PairingUriError::Invalid);
        }
        let value = |name: &str| {
            url.query_pairs()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
                .ok_or(PairingUriError::Invalid)
        };
        if value("v")? != URI_VERSION {
            return Err(PairingUriError::Newer);
        }
        let id = PairingId::parse(&value("i")?).ok_or(PairingUriError::Invalid)?;
        let secret = secret_from_text(&value("k")?).ok_or(PairingUriError::Invalid)?;
        let server = ServerAddress::parse(&value("s")?)?;
        Ok((server, Self { id, secret }))
    }

    /// Propriétaire : lit la demande déposée par un appareil.
    pub fn open_request(&self, request: &Opaque) -> Result<PairingCandidate, CryptoError> {
        let plain = self
            .request_key()?
            .open(&self.context(REQUEST_LABEL), request.as_bytes())?;
        let (public, name) = plain
            .split_first_chunk::<32>()
            .ok_or(CryptoError::Malformed)?;
        let name = std::str::from_utf8(name).map_err(|_| CryptoError::Malformed)?;
        Ok(PairingCandidate {
            pairing: self.clone(),
            public: *public,
            name: DeviceName::parse(name).ok_or(CryptoError::Malformed)?,
        })
    }

    fn request_key(&self) -> Result<WrappingKey, CryptoError> {
        self.derive("daftr-cloud/v1/pairing/request")
            .map(WrappingKey)
    }

    fn derive(&self, usage: &str) -> Result<Key, CryptoError> {
        derive(self.secret.as_slice(), self.id.as_bytes(), usage)
    }

    fn context(&self, label: &[u8]) -> Vec<u8> {
        [label, self.id.as_bytes()].concat()
    }

    fn code(&self, device: &[u8; 32]) -> Result<PairingCode, CryptoError> {
        let salt = [self.id.as_bytes().as_slice(), device].concat();
        let bytes = derive::<8>(self.secret.as_slice(), &salt, "daftr-cloud/v1/pairing/code")?;
        let value = u64::from_be_bytes(*bytes) % u64::from(CODE_VALUES);
        Ok(PairingCode(
            u32::try_from(value).map_err(|_| CryptoError::Malformed)?,
        ))
    }

    fn answer_key(&self, exchange: &Exchange<'_>) -> Result<WrappingKey, CryptoError> {
        let shared = Zeroizing::new(exchange.shared.to_bytes());
        // Clé publique dégénérée : l'échange n'apporterait aucun secret
        if *shared == [0; 32] {
            return Err(CryptoError::Malformed);
        }
        let secret = Zeroizing::new([shared.as_slice(), self.secret.as_slice()].concat());
        let salt = [
            self.id.as_bytes().as_slice(),
            exchange.device,
            exchange.owner,
        ]
        .concat();
        derive(&secret, &salt, "daftr-cloud/v1/pairing/answer").map(WrappingKey)
    }
}

/// Clés publiques des deux côtés et résultat de l'échange.
struct Exchange<'a> {
    shared: MontgomeryPoint,
    device: &'a [u8; 32],
    owner: &'a [u8; 32],
}

/// Le secret n'apparaît jamais dans les traces.
impl fmt::Debug for PairingSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "PairingSecret({}, ******)", self.id)
    }
}

fn secret_from_text(text: &str) -> Option<Key> {
    let opaque: Opaque = serde_json::from_value(text.into()).ok()?;
    opaque.as_bytes().try_into().ok().map(Key::new)
}

/// Code affiché sur les deux écrans, écrit `123 456`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairingCode(u32);

impl fmt::Display for PairingCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:03} {:03}", self.0 / 1000, self.0 % 1000)
    }
}

/// Ce que reçoit l'appareil accepté.
#[derive(Clone)]
pub struct PairingConfig {
    /// Son propre jeton, révocable seul.
    pub token: AccessToken,
    /// Clé de récupération du profil.
    pub recovery: RecoveryKey,
    /// Nom du profil, pour l'afficher ou le créer.
    pub profile: Option<String>,
}

/// Forme échangée de [`PairingConfig`].
#[derive(Serialize, Deserialize)]
struct WireConfig {
    token: Zeroizing<String>,
    recovery: Zeroizing<String>,
    #[serde(default)]
    profile: Option<String>,
}

impl PairingConfig {
    fn encode(&self) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
        let wire = WireConfig {
            token: Zeroizing::new(self.token.as_str().to_owned()),
            recovery: self.recovery.to_text(),
            profile: self.profile.clone(),
        };
        serde_json::to_vec(&wire)
            .map(Zeroizing::new)
            .map_err(|_| CryptoError::Malformed)
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let wire: WireConfig = serde_json::from_slice(bytes).ok()?;
        Some(Self {
            token: AccessToken::parse(&wire.token)?,
            recovery: RecoveryKey::parse(&wire.recovery)?,
            profile: wire.profile,
        })
    }
}

/// Appareil qui demande la liaison, vu du propriétaire.
#[derive(Debug, Clone)]
pub struct PairingCandidate {
    pairing: PairingSecret,
    public: [u8; 32],
    name: DeviceName,
}

impl PairingCandidate {
    /// Nom déclaré par l'appareil : rien ne le garantit, d'où le code à comparer.
    pub fn name(&self) -> &DeviceName {
        &self.name
    }

    /// Code à comparer avec celui de l'appareil.
    pub fn code(&self) -> Result<PairingCode, CryptoError> {
        self.pairing.code(&self.public)
    }

    /// Chiffre la configuration pour cet appareil seulement.
    pub fn seal_answer(&self, config: &PairingConfig) -> Result<Opaque, CryptoError> {
        let secret = random_key()?;
        let owner = MontgomeryPoint::mul_base_clamped(*secret).to_bytes();
        let key = self.pairing.answer_key(&Exchange {
            shared: MontgomeryPoint(self.public).mul_clamped(*secret),
            device: &self.public,
            owner: &owner,
        })?;
        let sealed = key.seal(&self.pairing.context(ANSWER_LABEL), &config.encode()?)?;
        Ok(Opaque::new([owner.as_slice(), &sealed].concat()))
    }
}

/// Nouvel appareil, le temps de sa liaison. À garder jusqu'à la réponse : sa clé privée n'est
/// écrite nulle part.
pub struct PairingRequester {
    pairing: PairingSecret,
    secret: Key,
    public: [u8; 32],
}

impl PairingRequester {
    /// Prépare une demande pour la liaison scannée.
    pub fn new(pairing: PairingSecret) -> Result<Self, CryptoError> {
        let secret = random_key()?;
        let public = MontgomeryPoint::mul_base_clamped(*secret).to_bytes();
        Ok(Self {
            pairing,
            secret,
            public,
        })
    }

    /// La demande à envoyer. À garder pour la renvoyer telle quelle : une demande différente
    /// bloque la liaison.
    pub fn request(&self, name: &DeviceName) -> Result<Opaque, CryptoError> {
        let plain = [self.public.as_slice(), name.as_str().as_bytes()].concat();
        let sealed = self
            .pairing
            .request_key()?
            .seal(&self.pairing.context(REQUEST_LABEL), &plain)?;
        Ok(Opaque::new(sealed))
    }

    /// Code à comparer avec celui du propriétaire.
    pub fn code(&self) -> Result<PairingCode, CryptoError> {
        self.pairing.code(&self.public)
    }

    /// Lit la configuration reçue.
    pub fn open_answer(&self, answer: &Opaque) -> Result<PairingConfig, CryptoError> {
        let (owner, sealed) = answer
            .as_bytes()
            .split_first_chunk::<32>()
            .ok_or(CryptoError::Malformed)?;
        let key = self.pairing.answer_key(&Exchange {
            shared: MontgomeryPoint(*owner).mul_clamped(*self.secret),
            device: &self.public,
            owner,
        })?;
        let plain = key.open(&self.pairing.context(ANSWER_LABEL), sealed)?;
        PairingConfig::decode(&plain).ok_or(CryptoError::Malformed)
    }
}

#[cfg(test)]
mod tests;
