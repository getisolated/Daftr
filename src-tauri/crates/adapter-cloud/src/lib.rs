//! Synchronisation cloud, côté application : chiffrement de bout en bout et client HTTP du
//! contrat (`docs/sync/contrat-cloud.md`). Aucune dépendance à Tauri : la même crate sert au
//! bureau et au mobile. Seul crate de synchronisation autorisé à sortir du réseau local.

mod client;
pub mod crypto;
pub mod engine;
mod error;
mod sync;
mod tls;

pub use client::CloudClient;
pub use cloud_protocol as protocol;
pub use error::{CryptoError, Error, Result};
pub use sync::{CloudReport, CloudSession};
#[cfg(target_os = "android")]
pub use tls::init_android;
