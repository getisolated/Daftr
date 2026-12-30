//! Adresse d'un serveur, telle que l'utilisateur la saisit.

use std::fmt;

use url::{Host, Url};

/// Adresse refusée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddressError {
    /// Pas une adresse web.
    #[error("invalid server address")]
    Invalid,
    /// `http://` vers une autre machine : le jeton circulerait en clair.
    #[error("the server address must use https")]
    Insecure,
}

/// Adresse configurée d'un serveur, sans `/v1` ni barre finale.
///
/// ```
/// use cloud_protocol::ServerAddress;
///
/// let address = ServerAddress::parse("https://notes.example.org/cloud/").unwrap();
/// assert_eq!(address.to_string(), "https://notes.example.org/cloud");
/// assert_eq!(address.route("/info"), "https://notes.example.org/cloud/v1/info");
/// assert!(ServerAddress::parse("http://notes.example.org").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddress {
    base: String,
    loopback: bool,
}

impl ServerAddress {
    /// Lit une adresse saisie : `https://`, ou `http://` vers cette machine seulement. Une
    /// adresse avec identifiants, paramètres ou fragment est refusée.
    pub fn parse(text: &str) -> Result<Self, AddressError> {
        let url = Url::parse(text.trim()).map_err(|_| AddressError::Invalid)?;
        let plain = url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none();
        let loopback = is_loopback(url.host().ok_or(AddressError::Invalid)?);
        match url.scheme() {
            _ if !plain => Err(AddressError::Invalid),
            "http" if !loopback => Err(AddressError::Insecure),
            "http" | "https" => Ok(Self {
                base: url.as_str().trim_end_matches('/').to_owned(),
                loopback,
            }),
            _ => Err(AddressError::Invalid),
        }
    }

    /// L'adresse complète d'une route du contrat (`/info`, `/vaults/…`).
    pub fn route(&self, path: &str) -> String {
        format!("{}/v1{path}", self.base)
    }

    /// L'adresse est en `https`.
    pub fn is_secure(&self) -> bool {
        self.base.starts_with("https:")
    }

    /// Le serveur est sur cette machine : ni HTTPS exigé, ni proxy.
    pub fn is_loopback(&self) -> bool {
        self.loopback
    }
}

impl fmt::Display for ServerAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.base)
    }
}

fn is_loopback(host: Host<&str>) -> bool {
    match host {
        Host::Domain(name) => name == "localhost",
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => ip.is_loopback(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_is_reserved_to_this_machine() {
        for local in [
            "http://localhost:8787",
            "http://127.0.0.1:8787",
            "http://[::1]:1",
        ] {
            assert!(
                ServerAddress::parse(local).unwrap().is_loopback(),
                "{local}"
            );
        }
        for remote in [
            "http://notes.example.org",
            "http://192.168.1.10",
            "http://localhost.example.org",
        ] {
            assert_eq!(ServerAddress::parse(remote), Err(AddressError::Insecure));
        }
    }

    #[test]
    fn surprising_addresses_are_refused() {
        for bad in [
            "",
            "notes.example.org",
            "ftp://notes.example.org",
            "https://user:pw@notes.example.org",
            "https://notes.example.org?x=1",
            "https://notes.example.org#x",
        ] {
            assert_eq!(
                ServerAddress::parse(bad),
                Err(AddressError::Invalid),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_trailing_slash_changes_nothing() {
        let with = ServerAddress::parse(" https://notes.example.org/ ").unwrap();
        let without = ServerAddress::parse("https://notes.example.org").unwrap();
        assert_eq!(with, without);
        assert_eq!(with.route("/info"), "https://notes.example.org/v1/info");
    }
}
