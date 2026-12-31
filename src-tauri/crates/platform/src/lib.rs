//! Socle générique, sans métier : journalisation, verrous, chemins canoniques, alimentation,
//! fichiers privés.
//!
//! Ne dépend d'aucun autre crate du projet ; copiable d'un projet à l'autre.

pub mod logging;
pub mod paths;
pub mod power;
pub mod private_file;
pub mod sync;
