//! Secrets des profils : coffre du système ([`SystemSecrets`]), avec repli sur des fichiers à
//! accès restreint ([`FileSecrets`]) quand il est absent (Linux sans trousseau, par exemple).

mod fallback;
mod file;
mod system;

pub use fallback::FallbackSecrets;
pub use file::FileSecrets;
pub use system::SystemSecrets;
