//! Images touchées par un changement sur le disque : l'aperçu recharge les siennes, même
//! quand le texte qui les cite ne change pas.

use std::path::{Path, PathBuf};

use domain::collection::{image_mime, relative_path};
use notify::EventKind;
use notify::event::ModifyKind;

/// Ce qu'un événement du système a touché.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChangeKind {
    /// Entrées créées, supprimées ou renommées.
    Entries,
    /// Contenu écrit.
    Content,
    /// Lecture ou métadonnées seules : recharger sur une lecture bouclerait sans fin.
    Untouched,
    /// Événements perdus (rafale trop forte) : tout peut avoir changé.
    Lost,
}

/// Un événement de surveillance, réduit à ce que le thread des collections en lit.
pub(super) struct DiskChange {
    pub(super) paths: Vec<PathBuf>,
    pub(super) kind: ChangeKind,
}

impl From<notify::Result<notify::Event>> for DiskChange {
    fn from(event: notify::Result<notify::Event>) -> Self {
        let Ok(event) = event else {
            return Self {
                paths: Vec::new(),
                kind: ChangeKind::Lost,
            };
        };
        let kind = if event.need_rescan() {
            ChangeKind::Lost
        } else {
            change_kind(event.kind)
        };
        Self {
            paths: event.paths,
            kind,
        }
    }
}

fn change_kind(kind: EventKind) -> ChangeKind {
    match kind {
        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) => {
            ChangeKind::Entries
        }
        EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(_)) => ChangeKind::Untouched,
        EventKind::Modify(_) | EventKind::Any | EventKind::Other => ChangeKind::Content,
    }
}

/// Chemins relatifs (images, ou dossiers qui peuvent en contenir) dont les images affichées
/// sont à recharger ; un chemin vide désigne toute la collection.
pub(super) fn changed_images(root: &Path, change: &DiskChange, excludes: &[String]) -> Vec<String> {
    match change.kind {
        ChangeKind::Lost => vec![String::new()],
        ChangeKind::Untouched => Vec::new(),
        ChangeKind::Entries | ChangeKind::Content => change
            .paths
            .iter()
            .filter_map(|path| changed_image(root, path, change.kind))
            .filter(|relative| !is_ignored(relative, excludes))
            .collect(),
    }
}

fn changed_image(root: &Path, path: &Path, kind: ChangeKind) -> Option<String> {
    let relative = relative_path(root, path).filter(|relative| !relative.is_empty())?;
    // Un dossier déplacé ou supprimé emporte ses images sans les signaler une à une
    let is_folder = kind == ChangeKind::Entries && may_be_folder(path);

    (image_mime(&relative).is_some() || is_folder).then_some(relative)
}

/// Un dossier, ou une entrée disparue sans extension (ce qu'elle était ne se lit plus).
fn may_be_folder(path: &Path) -> bool {
    path.is_dir() || (path.extension().is_none() && !path.exists())
}

/// Sous un dossier exclu des collections ou sous `.git`. Les autres dossiers cachés comptent :
/// des images y sont rangées (`.attachments` des wikis).
fn is_ignored(relative: &str, excludes: &[String]) -> bool {
    relative.split('/').any(|segment| {
        segment.eq_ignore_ascii_case(".git")
            || excludes
                .iter()
                .any(|exclude| exclude.eq_ignore_ascii_case(segment))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn images(kind: ChangeKind, names: &[&str]) -> Vec<String> {
        let root = Path::new("missing-root");
        let change = DiskChange {
            paths: names.iter().map(|name| root.join(name)).collect(),
            kind,
        };
        changed_images(root, &change, &["node_modules".to_owned()])
    }

    #[test]
    fn keeps_the_images_outside_of_the_excluded_folders() {
        let names = [
            "a.md",
            "b.tmp",
            "c.JPG",
            "node_modules/d.png",
            ".git/e.png",
            ".attachments/f.png",
        ];

        assert_eq!(
            images(ChangeKind::Content, &names),
            ["c.JPG", ".attachments/f.png"]
        );
    }

    #[test]
    fn a_vanished_entry_without_extension_may_be_a_folder() {
        assert_eq!(images(ChangeKind::Entries, &["img", "a.md"]), ["img"]);
        assert!(images(ChangeKind::Content, &["img"]).is_empty());
    }

    #[test]
    fn reading_reloads_nothing_and_lost_events_reload_everything() {
        assert!(images(ChangeKind::Untouched, &["a.png"]).is_empty());
        assert_eq!(images(ChangeKind::Lost, &[]), [""]);
    }
}
