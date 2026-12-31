//! TLS par `rustls` et `ring`, certificats vérifiés par le système : un certificat privé
//! installé par l'utilisateur est accepté comme dans son navigateur.

use std::sync::Arc;

use rustls::ClientConfig;
use rustls::crypto::ring;
use rustls_platform_verifier::BuilderVerifierExt;

use crate::error::{Error, Result};

pub(crate) fn config() -> Result<ClientConfig> {
    ready()?;
    ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .and_then(BuilderVerifierExt::with_platform_verifier)
        .map(|builder| builder.with_no_client_auth())
        .map_err(|error| Error::Tls(error.to_string()))
}

/// Configuration pour une adresse en clair : `reqwest` en demande une, qui ne servira pas. Sans
/// aucun certificat admis, une connexion TLS échouerait.
pub(crate) fn unused() -> Result<ClientConfig> {
    ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map(|builder| {
            builder
                .with_root_certificates(rustls::RootCertStore::empty())
                .with_no_client_auth()
        })
        .map_err(|error| Error::Tls(error.to_string()))
}

#[cfg(not(target_os = "android"))]
#[expect(clippy::unnecessary_wraps, reason = "même signature que sous Android")]
fn ready() -> Result<()> {
    Ok(())
}

#[cfg(target_os = "android")]
static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sans [`init_android`], la première connexion paniquerait dans le vérificateur.
#[cfg(target_os = "android")]
fn ready() -> Result<()> {
    if READY.load(std::sync::atomic::Ordering::Acquire) {
        Ok(())
    } else {
        Err(Error::Tls("init_android has not been called".to_owned()))
    }
}

/// Donne au vérificateur de certificats l'accès à Android. À appeler une fois, avant le
/// premier client `https`. L'application doit embarquer le composant Kotlin de
/// `rustls-platform-verifier`.
#[cfg(target_os = "android")]
pub fn init_android(env: &mut jni::Env<'_>, context: jni::objects::JObject<'_>) -> Result<()> {
    rustls_platform_verifier::android::init_with_env(env, context)
        .map_err(|error| Error::Tls(error.to_string()))?;
    READY.store(true, std::sync::atomic::Ordering::Release);
    Ok(())
}
