//! Commandes des collections.

use std::path::PathBuf;

use domain::collection::CollectionKind;
use domain::i18n::Language;
#[cfg(desktop)]
use domain::i18n::{DEFAULT_LANGUAGE, MessageKey, message};
use presentation::dto::CollectionDto;
use presentation::{IpcError, IpcResult, collections};
use tauri::{AppHandle, WebviewWindow};
#[cfg(desktop)]
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use tauri_plugin_opener::OpenerExt;

use crate::state::desktop;

#[tauri::command]
pub async fn collections_list(app: AppHandle) -> IpcResult<Vec<CollectionDto>> {
    collections::list(&desktop(&app).services.data.get()?.collections)
}

/// Demande des dossiers (ou des fichiers markdown) à ouvrir comme collections.
#[tauri::command]
pub async fn collections_pick(
    app: AppHandle,
    window: WebviewWindow,
    kind: String,
) -> IpcResult<Vec<CollectionDto>> {
    let kind = if kind == "file" {
        CollectionKind::File
    } else {
        CollectionKind::Folder
    };
    let language = desktop(&app).services.settings.current().language;
    let paths = pick(&app, &window, kind, Some(language), true);

    collections::add_all(&desktop(&app).services.data.get()?.collections, &paths)
}

/// Retire une collection de la liste ; sa synchronisation s'arrête d'abord (les fichiers
/// restent des deux côtés).
#[tauri::command]
pub async fn collections_remove(app: AppHandle, root: String) -> IpcResult<bool> {
    let state = desktop(&app);
    let data = state.services.data.get()?;
    let profile = state.services.data.profile();
    match state.sync.share_of(&profile, root.clone()).await {
        Ok(Some(share)) => {
            if let Err(error) = state.sync.stop_collection(profile, share.sync_id).await {
                tracing::warn!(?error, "synchronisation de la collection non arrêtée");
            }
        }
        Ok(None) => {}
        Err(error) => tracing::warn!(?error, "partage de la collection non lu"),
    }
    collections::remove(&data.collections, &root)
}

#[tauri::command]
pub async fn collections_rename(
    app: AppHandle,
    root: String,
    name: Option<String>,
) -> IpcResult<Option<CollectionDto>> {
    collections::rename(
        &desktop(&app).services.data.get()?.collections,
        &root,
        name.as_deref(),
    )
}

/// Le dossier a été déplacé sur le disque : l'utilisateur montre son nouvel emplacement.
#[tauri::command]
pub async fn collections_relocate(
    app: AppHandle,
    window: WebviewWindow,
    root: String,
) -> IpcResult<Option<CollectionDto>> {
    let data = desktop(&app).services.data.get()?;
    let service = &data.collections;
    let kind = service
        .list()?
        .into_iter()
        .find(|c| c.path == root)
        .map_or(CollectionKind::Folder, |c| c.kind);
    let picked = pick(&app, &window, kind, None, false).into_iter().next();
    let state = desktop(&app);
    let profile = state.services.data.profile();
    let share = state
        .sync
        .share_of(&profile, root.clone())
        .await
        .ok()
        .flatten();

    let relocated = collections::relocate(service, &root, picked)?;
    if let (Some(_), Some(share)) = (&relocated, share) {
        // Le dossier d'une collection partagée change : l'historique des échanges est oublié
        state.sync.relinked(&profile, share.sync_id).await?;
    }
    Ok(relocated)
}

#[tauri::command]
pub async fn collections_load(app: AppHandle, root: String) -> IpcResult<bool> {
    collections::load(&desktop(&app).services.data.get()?.collections, &root)
}

#[tauri::command]
pub async fn collections_read(app: AppHandle, root: String, path: String) -> IpcResult<String> {
    collections::read(
        &desktop(&app).services.data.get()?.collections,
        &root,
        &path,
    )
}

#[tauri::command]
pub async fn collections_write(
    app: AppHandle,
    root: String,
    path: String,
    content: String,
) -> IpcResult<bool> {
    collections::write(
        &desktop(&app).services.data.get()?.collections,
        &root,
        &path,
        &content,
    )
}

#[tauri::command]
pub async fn collections_create_file(
    app: AppHandle,
    root: String,
    folder: String,
    name: String,
) -> IpcResult<String> {
    collections::create_file(
        &desktop(&app).services.data.get()?.collections,
        &root,
        &folder,
        &name,
    )
}

#[tauri::command]
pub async fn collections_rename_path(
    app: AppHandle,
    root: String,
    path: String,
    name: String,
) -> IpcResult<String> {
    collections::rename_path(
        &desktop(&app).services.data.get()?.collections,
        &root,
        &path,
        &name,
    )
}

#[tauri::command]
pub async fn collections_move_path(
    app: AppHandle,
    root: String,
    path: String,
    folder: String,
) -> IpcResult<String> {
    collections::move_path(
        &desktop(&app).services.data.get()?.collections,
        &root,
        &path,
        &folder,
    )
}

#[tauri::command]
pub async fn collections_trash(app: AppHandle, root: String, path: String) -> IpcResult<bool> {
    collections::trash(
        &desktop(&app).services.data.get()?.collections,
        &root,
        &path,
    )
}

/// Montre le fichier (ou la collection) dans l'Explorateur.
#[tauri::command]
pub async fn collections_reveal(
    app: AppHandle,
    root: String,
    path: Option<String>,
) -> IpcResult<bool> {
    let target = collections::reveal_target(
        &desktop(&app).services.data.get()?.collections,
        &root,
        path.as_deref(),
    )?;

    app.opener()
        .reveal_item_in_dir(target)
        .map_err(|error| IpcError::invalid_input(error.to_string()))?;
    Ok(true)
}

#[tauri::command]
pub async fn collections_search(app: AppHandle, query: String) -> IpcResult<u64> {
    let data = desktop(&app).services.data.get()?;
    Ok(collections::search(&data.collections, &query))
}

#[tauri::command]
pub async fn collections_cancel_search(app: AppHandle, request_id: u64) -> IpcResult<bool> {
    let data = desktop(&app).services.data.get()?;
    Ok(collections::cancel_search(&data.collections, request_id))
}

#[tauri::command]
pub async fn collections_graph(app: AppHandle, root: String) -> IpcResult<bool> {
    collections::request_graph(&desktop(&app).services.data.get()?.collections, &root)
}

/// Dialogue de choix d'un dossier (nouvel emplacement d'une collection partagée).
pub(super) fn pick_folder(app: &AppHandle, window: &WebviewWindow) -> Option<PathBuf> {
    pick(app, window, CollectionKind::Folder, None, false)
        .into_iter()
        .next()
}

/// Pas de choix de dossier ni de fichier sur mobile : les collections y sont désactivées.
#[cfg(mobile)]
fn pick(
    _app: &AppHandle,
    _window: &WebviewWindow,
    _kind: CollectionKind,
    _language: Option<Language>,
    _multiple: bool,
) -> Vec<PathBuf> {
    Vec::new()
}

/// Dialogue d'ouverture de dossiers ou de fichiers markdown (titré si `language` est donné).
#[cfg(desktop)]
fn pick(
    app: &AppHandle,
    window: &WebviewWindow,
    kind: CollectionKind,
    language: Option<Language>,
    multiple: bool,
) -> Vec<PathBuf> {
    let markdown = message(
        language.unwrap_or(DEFAULT_LANGUAGE),
        MessageKey::FilterMarkdown,
    );
    let mut dialog: FileDialogBuilder<_> = app.dialog().file().set_parent(window);

    if let Some(language) = language {
        let title = match kind {
            CollectionKind::Folder => MessageKey::DialogOpenFolder,
            CollectionKind::File => MessageKey::DialogOpenFile,
        };
        dialog = dialog.set_title(message(language, title));
    }
    let picked = match (kind, multiple) {
        (CollectionKind::Folder, true) => dialog.blocking_pick_folders(),
        (CollectionKind::Folder, false) => dialog.blocking_pick_folder().map(|path| vec![path]),
        (CollectionKind::File, true) => dialog.add_filter(markdown, &["md"]).blocking_pick_files(),
        (CollectionKind::File, false) => dialog
            .add_filter(markdown, &["md"])
            .blocking_pick_file()
            .map(|path| vec![path]),
    };
    picked
        .unwrap_or_default()
        .into_iter()
        .filter_map(local_path)
        .collect()
}

#[cfg(desktop)]
fn local_path(path: FilePath) -> Option<PathBuf> {
    path.into_path().ok()
}
