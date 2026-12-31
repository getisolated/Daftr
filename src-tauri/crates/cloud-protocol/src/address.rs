//! Adresse d'un serveur, telle que l'utilisateur la saisit.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};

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
    local_name: Option<String>,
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
        let host = url.host().ok_or(AddressError::Invalid)?;
        let loopback = is_loopback(&host);
        let local_name = local_name(&host);
        match url.scheme() {
            _ if !plain => Err(AddressError::Invalid),
            "http" if !loopback => Err(AddressError::Insecure),
            "http" | "https" => Ok(Self {
                base: url.as_str().trim_end_matches('/').to_owned(),
                loopback,
                local_name,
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

    /// Nom en `.localhost` (`daftr.localhost`) et adresses à lui associer. Le client doit les
    /// imposer : le système ne connaît pas toujours ces noms, et un serveur DNS pourrait les
    /// envoyer vers une autre machine.
    pub fn pinned_name(&self) -> Option<(&str, [SocketAddr; 2])> {
        // Le port est celui de l'adresse du serveur, pas celui-ci
        let addresses = [
            SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            SocketAddr::from((Ipv6Addr::LOCALHOST, 0)),
        ];
        self.local_name.as_deref().map(|name| (name, addresses))
    }
}

impl fmt::Display for ServerAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.base)
    }
}

fn is_loopback(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => *name == "localhost" || local_name(host).is_some(),
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => ip.is_loopback(),
    }
}

/// `*.localhost`, réservé à la machine locale par la RFC 6761.
fn local_name(host: &Host<&str>) -> Option<String> {
    match host {
        Host::Domain(name) if name.ends_with(".localhost") => Some((*name).to_owned()),
        _ => None,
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
            "http://daftr.localhost/cloud",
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
            "http://notlocalhost",
        ] {
            assert_eq!(ServerAddress::parse(remote), Err(AddressError::Insecure));
        }
    }

    #[test]
    fn local_names_never_rely_on_dns() {
        let local = ServerAddress::parse("http://daftr.localhost:8080").unwrap();
        let (name, addresses) = local.pinned_name().unwrap();
        assert_eq!(name, "daftr.localhost");
        assert!(addresses.iter().all(|address| address.ip().is_loopback()));
        for other in ["http://localhost", "https://notes.example.org"] {
            assert!(ServerAddress::parse(other).unwrap().pinned_name().is_none());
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
