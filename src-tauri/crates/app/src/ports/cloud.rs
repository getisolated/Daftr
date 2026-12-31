//! Port du stockage des notes cloud d'un profil : ce qui reste à envoyer, ce qui est reçu.
//! Le stockage ne voit ni clé, ni jeton, ni serveur.

use domain::sync::{DeviceKey, DeviceName};
use domain::uuid::Uuid;

use super::secrets::Secret;
use crate::AppResult;
use crate::sync::Update;

/// Identifiant d'un objet sur le serveur, qui ne dit rien de ce qu'il désigne.
pub type CloudObjectId = [u8; 32];

/// Le coffre du profil et où en est sa réception.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudVault {
    /// Identifiant du coffre.
    pub id: [u8; 16],
    /// Adresse du serveur.
    pub server: String,
    /// Valeur du serveur qui change après une restauration.
    pub epoch: String,
    /// Dernier `rev` reçu.
    pub cursor: u64,
}

/// Un document du coffre du profil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CloudDoc {
    /// L'arborescence du dossier Cloud.
    Tree,
    /// Une note.
    Note(Uuid),
}

/// Une version à envoyer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudOutgoing {
    /// `rev` qu'elle remplace, `0` pour un nouvel objet.
    pub base: u64,
    /// Son compteur d'écritures.
    pub counter: u64,
    /// `seq` local envoyé.
    pub seq: u64,
    /// Le document entier, `None` pour une note sortie du cloud.
    pub update: Option<Update>,
}

/// Une version acceptée par le serveur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloudSent {
    /// Le document.
    pub doc: CloudDoc,
    /// Son objet.
    pub object: CloudObjectId,
    /// `rev` attribué par le serveur.
    pub rev: u64,
    /// Compteur envoyé.
    pub counter: u64,
    /// `seq` local envoyé.
    pub seq: u64,
    /// `false` pour une note sortie du cloud.
    pub present: bool,
}

/// Contenu d'un objet reçu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudContent {
    /// Un document entier.
    Present(CloudDoc, Update),
    /// Note sortie du cloud.
    Left,
    /// Indéchiffrable ou d'un format plus récent : à ne jamais remplacer.
    Unreadable,
}

/// Un objet reçu, déchiffré.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudIncoming {
    /// L'objet.
    pub object: CloudObjectId,
    /// Sa version sur le serveur.
    pub rev: u64,
    /// Son compteur d'écritures (`0` s'il est illisible).
    pub counter: u64,
    /// Son contenu.
    pub content: CloudContent,
}

/// Effet d'une page reçue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloudApplied {
    /// Notes ajoutées ou modifiées, copies locales comprises.
    pub notes: Vec<Uuid>,
    /// Notes sorties du cloud ailleurs, retirées d'ici.
    pub removed: Vec<Uuid>,
    /// L'arborescence a changé.
    pub folders: bool,
    /// Objets illisibles.
    pub unreadable: usize,
}

impl CloudApplied {
    /// Ajoute l'effet de la page suivante.
    pub fn merge(&mut self, next: Self) {
        self.notes.extend(next.notes);
        self.removed.extend(next.removed);
        self.folders |= next.folders;
        self.unreadable += next.unreadable;
    }

    /// Rien n'a changé dans le profil.
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty() && self.removed.is_empty() && !self.folders
    }
}

/// Stockage des notes cloud d'un profil.
pub trait CloudStore: Send + Sync {
    /// Le coffre du profil, `None` sans cloud.
    fn cloud_vault(&self) -> AppResult<Option<CloudVault>>;
    /// Branche le profil sur un coffre de `server` et crée le dossier Cloud. Un autre coffre que le
    /// précédent repart de zéro : tout sera reçu, puis tout ce qui manque envoyé.
    fn join_cloud(&self, vault: &[u8; 16], server: &str, epoch: &str) -> AppResult<()>;
    /// Débranche le profil. Le dossier Cloud et ses notes restent, sans être envoyés.
    fn leave_cloud(&self) -> AppResult<()>;
    /// Reprend la réception depuis le début (serveur restauré, objets illisibles), en
    /// oubliant les `rev` mais pas les compteurs d'écritures.
    fn restart_cloud(&self, epoch: &str) -> AppResult<()>;
    /// Des objets reçus n'ont pas pu être lus.
    fn has_unreadable(&self) -> AppResult<bool>;
    /// Les documents à envoyer, l'arborescence en premier.
    fn cloud_pending(&self) -> AppResult<Vec<CloudDoc>>;
    /// La version à envoyer de `doc`, dont l'objet est `object` ; `None` s'il n'y a plus rien
    /// à envoyer.
    fn cloud_outgoing(
        &self,
        doc: CloudDoc,
        object: &CloudObjectId,
    ) -> AppResult<Option<CloudOutgoing>>;
    /// Enregistre ce que le serveur a accepté.
    fn mark_cloud_sent(&self, sent: &[CloudSent]) -> AppResult<()>;
    /// Applique une page reçue et avance le curseur, en une transaction.
    fn apply_cloud(&self, objects: &[CloudIncoming], cursor: u64) -> AppResult<CloudApplied>;
    /// L'utilisateur a déjà répondu pour cet appareil du réseau local : on ne le redemande pas.
    fn cloud_peer_answered(&self, device: &DeviceKey) -> AppResult<bool>;
    /// Retient que l'utilisateur a répondu pour cet appareil, jusqu'au débranchement.
    fn remember_cloud_peer(&self, device: &DeviceKey) -> AppResult<()>;
}

/// Accès au cloud d'un profil, transmis à un appareil lié en LAN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudAccess {
    /// Adresse du serveur.
    pub server: String,
    /// Jeton créé pour l'appareil destinataire.
    pub token: Secret,
    /// Clé de récupération du profil.
    pub recovery: Secret,
}

/// Le cloud vu par la synchronisation LAN, qui propose à un appareil déjà lié de rejoindre le
/// cloud d'un profil partagé.
pub trait CloudGate: Send + Sync {
    /// Identifiant local d'un profil.
    type Profile;

    /// Le profil est dans le cloud, et l'utilisateur n'a pas encore répondu pour `device`.
    fn offers(&self, profile: &Self::Profile, device: &DeviceKey) -> AppResult<bool>;
    /// Le profil n'a pas de cloud : il accepterait celui d'un autre appareil.
    fn wants(&self, profile: &Self::Profile) -> AppResult<bool>;
    /// `device` attend que l'utilisateur lui donne accès au cloud du profil.
    fn requested(&self, profile: &Self::Profile, device: &DeviceKey, name: &DeviceName);
    /// `from` a donné accès au cloud du profil.
    fn received(&self, profile: &Self::Profile, from: &DeviceName, access: CloudAccess);
}
