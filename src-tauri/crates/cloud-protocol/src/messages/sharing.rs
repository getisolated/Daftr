use serde::{Deserialize, Serialize};

use super::Right;
use crate::{LinkId, MemberId, Opaque, TokenHash};

/// `GET /vaults/{v}/links`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Links {
    /// Les liens actifs.
    pub links: Vec<Link>,
}

/// Un lien actif.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// Son identifiant.
    pub id: LinkId,
    /// Son droit.
    pub right: Right,
    /// Date de création, en secondes Unix.
    pub created_at: u64,
}

/// `POST /vaults/{v}/links`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewLink {
    /// Identifiant tiré au hasard.
    pub id: LinkId,
    /// Empreinte du jeton dérivé du secret du lien.
    pub token_hash: TokenHash,
    /// Droit accordé.
    pub right: Right,
    /// Génération du trousseau déposé.
    pub generation: u32,
    /// Trousseau chiffré pour ce lien.
    pub keyring: Opaque,
}

/// `POST /vaults/{v}/links/revoke` : révocation et changement de clé, indivisibles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevokeLinks {
    /// Les liens révoqués.
    pub links: Vec<LinkId>,
    /// Nouvelle génération : l'actuelle plus un.
    pub generation: u32,
    /// Nouveau trousseau du propriétaire.
    pub keyring: Opaque,
    /// Nouveau trousseau de chaque lien restant.
    pub keyrings: Vec<LinkKeyring>,
}

/// Trousseau redéposé pour un lien restant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkKeyring {
    /// Le lien.
    pub link: LinkId,
    /// Son trousseau.
    pub keyring: Opaque,
}

/// `GET /vaults/{v}/members`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Members {
    /// Les personnes entrées par un lien actif.
    pub members: Vec<Member>,
}

/// Une personne entrée par un lien.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// Son identifiant.
    pub id: MemberId,
    /// Le lien utilisé.
    pub link: LinkId,
    /// Son nom chiffré, déclaré par elle.
    pub name: Opaque,
    /// Date d'entrée, en secondes Unix.
    pub joined_at: u64,
}

/// `POST /vaults/{v}/join`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Join {
    /// Identifiant tiré au hasard par l'invité.
    pub member: MemberId,
    /// Son nom chiffré.
    pub name: Opaque,
}

/// `POST /vaults/{v}/leave`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leave {
    /// L'invité qui part.
    pub member: MemberId,
}
