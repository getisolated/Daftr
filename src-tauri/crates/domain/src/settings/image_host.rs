//! Site de la liste blanche des images.

/// Longueur maximale d'un nom de domaine.
const MAX_HOST_LENGTH: usize = 253;
const MAX_LABEL_LENGTH: usize = 63;

/// `exemple.com`, `*.exemple.com` ou `hôte:port`, en minuscules ; l'adresse collée d'une image
/// est réduite à son site. `None` si ce n'est pas un site : la valeur finit dans une
/// Content-Security-Policy, où un espace ou un `;` ajouterait une source ou une directive.
pub(super) fn normalize_image_host(value: &str) -> Option<String> {
    let lower = value.trim().to_ascii_lowercase();
    let address = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let site = address.split(['/', '?', '#']).next()?;
    let (host, port) = match site.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (site, None),
    };

    (is_host(host) && port.is_none_or(is_port)).then(|| site.to_owned())
}

/// Un joker n'est accepté que devant un domaine d'au moins deux parties : `*` ou `*.com`
/// videraient la liste blanche de son sens.
fn is_host(host: &str) -> bool {
    let (domain, is_wildcard) = match host.strip_prefix("*.") {
        Some(domain) => (domain, true),
        None => (host, false),
    };
    domain.len() <= MAX_HOST_LENGTH
        && domain.split('.').all(is_label)
        && (!is_wildcard || domain.contains('.'))
}

fn is_label(label: &str) -> bool {
    (1..=MAX_LABEL_LENGTH).contains(&label.len())
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn is_port(port: &str) -> bool {
    port.bytes().all(|byte| byte.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|n| n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_site() {
        for site in [
            "example.com",
            "*.example.com",
            "localhost:8080",
            "192.168.1.10",
        ] {
            assert_eq!(normalize_image_host(site).as_deref(), Some(site));
        }
    }

    #[test]
    fn reduces_an_address_to_its_site() {
        let normalized = |value| normalize_image_host(value);

        assert_eq!(
            normalized(" https://IMG.Example.com/a/b.png?x=1 ").as_deref(),
            Some("img.example.com")
        );
        assert_eq!(
            normalized("http://localhost:3000#top").as_deref(),
            Some("localhost:3000")
        );
    }

    #[test]
    fn refuses_what_would_widen_or_break_the_policy() {
        for value in [
            "",
            "*",
            "*.com",
            "*.",
            "a.*.com",
            "example..com",
            "example.com; script-src *",
            "example.com *",
            "'self'",
            "data:",
            "file:///etc",
            "example.com:",
            "example.com:0",
            "example.com:99999",
            "example.com:*",
            "user@example.com",
            "exämple.com",
        ] {
            assert_eq!(normalize_image_host(value), None, "{value}");
        }
    }
}
