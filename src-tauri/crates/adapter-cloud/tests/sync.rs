//! Appareils simulés : de vraies bases SQLite, le vrai client et le serveur de test.

// `allow-unwrap-in-tests` ne couvre pas les fonctions d'aide d'un test d'intégration
#![allow(clippy::unwrap_used, clippy::panic)]

#[path = "sync/device.rs"]
mod device;
#[path = "sync/exchange.rs"]
mod exchange;
#[path = "sync/faults.rs"]
mod faults;
#[path = "sync/random.rs"]
mod random;
