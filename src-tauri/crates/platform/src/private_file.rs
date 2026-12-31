//! Écriture d'un fichier lisible par l'utilisateur seul (clé privée, secret).
//!
//! Unix : mode `0600` dès la création. Windows : les ACL héritées sont retirées et seul
//! l'utilisateur courant garde l'accès (`icacls`, sans code natif) ; en cas d'échec, le
//! fichier garde les ACL du dossier de données (`%APPDATA%`, déjà propre à l'utilisateur).

use std::io;
use std::path::Path;

/// Écrit `bytes` dans un nouveau fichier `path` (remplacé s'il existe) accessible à
/// l'utilisateur seul.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    remove_if_exists(path)?;
    write_new(path, bytes)?;
    restrict(path);
    Ok(())
}

/// Comme [`write`], mais le contenu précédent reste intact tant que le nouveau n'est pas
/// entièrement écrit : une coupure ne perd jamais les deux.
pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = Path::new(&temporary);
    write(temporary, bytes)?;
    std::fs::rename(temporary, path)
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        Ok(()) | Err(_) => Ok(()),
    }
}

#[cfg(unix)]
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(not(unix))]
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    std::fs::write(path, bytes)
}

#[cfg(unix)]
fn restrict(_path: &Path) {}

/// `icacls <fichier> /inheritance:r /grant:r <domaine>\<utilisateur>:F` : un échec (nom
/// introuvable, outil absent) est journalisé, le fichier reste protégé par son dossier.
#[cfg(windows)]
fn restrict(path: &Path) {
    use std::os::windows::process::CommandExt;

    /// Pas de console qui clignote derrière l'application.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let Some(user) = current_user() else {
        return tracing::warn!("utilisateur courant inconnu : ACL du dossier gardées");
    };
    let status = std::process::Command::new("icacls")
        .arg(path)
        .args(["/inheritance:r", "/grant:r"])
        .arg(format!("{user}:F"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    match status {
        Ok(status) if status.success() => {}
        Ok(status) => tracing::warn!(%status, "icacls a échoué : ACL du dossier gardées"),
        Err(error) => tracing::warn!(%error, "icacls indisponible : ACL du dossier gardées"),
    }
}

#[cfg(windows)]
fn current_user() -> Option<String> {
    let user = std::env::var("USERNAME")
        .ok()
        .filter(|user| !user.is_empty())?;
    Some(match std::env::var("USERDOMAIN") {
        Ok(domain) if !domain.is_empty() => format!("{domain}\\{user}"),
        _ => user,
    })
}

#[cfg(not(any(unix, windows)))]
fn restrict(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_leaves_only_the_new_content() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("secret");
        replace(&path, b"one").unwrap();
        replace(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_the_file() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("secret");
        replace(&path, b"x").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
