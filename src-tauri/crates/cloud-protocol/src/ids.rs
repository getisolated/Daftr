//! Identifiants choisis par le client, opaques pour le serveur.

/// Déclare un identifiant binaire écrit en texte dans le JSON et les adresses.
macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident, $size:literal, $encode:path, $decode:expr) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; $size]);

        impl $name {
            /// Les octets tels quels.
            pub const fn from_bytes(bytes: [u8; $size]) -> Self {
                Self(bytes)
            }

            /// Les octets.
            pub const fn as_bytes(&self) -> &[u8; $size] {
                &self.0
            }

            /// L'identifiant écrit dans sa forme unique, `None` pour toute autre écriture.
            pub fn parse(text: &str) -> Option<Self> {
                $decode(text).map(Self)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(&$encode(&self.0))
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(formatter, "{}({self})", stringify!($name))
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(source: D) -> Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(source)?;
                Self::parse(&text)
                    .ok_or_else(|| serde::de::Error::custom("identifiant mal formé"))
            }
        }
    };
}
pub(crate) use id_type;

use crate::codec::{from_base64, from_hex, to_base64, to_hex};

fn from_base64_id(text: &str) -> Option<[u8; 16]> {
    from_base64(text)?.try_into().ok()
}

id_type! {
    /// Coffre : ensemble d'objets chiffrés, avec sa clé et son compteur de versions.
    VaultId, 16, to_hex, from_hex::<16>
}

id_type! {
    /// Objet d'un coffre : un HMAC, qui ne révèle ni l'uuid de la note ni le chemin du fichier.
    ObjectId, 32, to_hex, from_hex::<32>
}

id_type! {
    /// Appareil du propriétaire.
    DeviceId, 16, to_hex, from_hex::<16>
}

id_type! {
    /// Personne entrée par un lien, tirée au hasard par son appareil.
    MemberId, 16, to_hex, from_hex::<16>
}

id_type! {
    /// Lien de partage.
    LinkId, 16, to_base64, from_base64_id
}

id_type! {
    /// Liaison d'un appareil en cours.
    PairingId, 16, to_base64, from_base64_id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vaults_and_objects_are_lowercase_hexadecimal() {
        let vault = VaultId::from_bytes([0xab; 16]);
        assert_eq!(vault.to_string(), "ab".repeat(16));
        assert_eq!(VaultId::parse(&vault.to_string()), Some(vault));
        assert_eq!(VaultId::parse(&"AB".repeat(16)), None);
        assert_eq!(ObjectId::parse(&"ab".repeat(16)), None);
    }

    #[test]
    fn links_are_base64url_of_sixteen_bytes() {
        let link = LinkId::from_bytes([0xff; 16]);
        assert_eq!(link.to_string().len(), 22);
        assert_eq!(LinkId::parse(&link.to_string()), Some(link));
        for bad in [
            "",
            "AAAA",
            "!!!!!!!!!!!!!!!!!!!!!!",
            "../../../../../../etc",
        ] {
            assert_eq!(LinkId::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_link_has_a_single_spelling() {
        // Les 4 derniers bits du 22e caractère ne portent rien : ils doivent être nuls
        assert!(LinkId::parse("AAAAAAAAAAAAAAAAAAAAAA").is_some());
        assert!(LinkId::parse("AAAAAAAAAAAAAAAAAAAAAB").is_none());
    }

    #[test]
    fn malformed_identifiers_are_refused_in_json() {
        assert!(serde_json::from_str::<VaultId>("\"zz\"").is_err());
        assert!(serde_json::from_str::<VaultId>("12").is_err());
    }
}
