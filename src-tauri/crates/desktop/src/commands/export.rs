//! Commande d'export.

use app::AppError;
use app::export::{ExportPayload, ExportProgress};
use domain::export::ExportKind;
#[cfg(desktop)]
use domain::i18n::{MessageKey, message};
use presentation::dto::ExportProgressDto;
use presentation::events::EXPORT_PROGRESS;
use presentation::{IpcError, IpcResult, export};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
#[cfg(mobile)]
use tauri_plugin_fs::{FsExt, OpenOptions};

use crate::events::emit_to;
use crate::state::desktop;

/// Où l'utilisateur enregistre : un chemin sur un ordinateur, une URI sur Android.
#[cfg(desktop)]
type Destination = std::path::PathBuf;
#[cfg(mobile)]
type Destination = tauri_plugin_fs::FilePath;

/// Fichier temporaire d'un export, dans le cache de l'app.
#[cfg(mobile)]
const DRAFT_FILE: &str = "export.tmp";

/// Demande où enregistrer, puis écrit l'export ; rend le chemin écrit, `null` si annulé.
/// Le rendu des PDF (long, il attend la fenêtre d'impression) se fait hors des threads de
/// l'IPC ; son avancement est envoyé à la fenêtre appelante (`export:progress`).
#[tauri::command]
pub async fn export_save(
    app: AppHandle,
    window: WebviewWindow,
    kind: String,
    suggested_name: String,
    payload: serde_json::Value,
) -> IpcResult<Option<String>> {
    let kind = export::kind(&kind)?;
    let payload = export::payload(kind, payload)?;
    let Some(destination) = ask_destination(&app, &window, kind, &suggested_name) else {
        return Ok(None);
    };
    let label = window.label().to_owned();

    tauri::async_runtime::spawn_blocking(move || {
        let mut progress = |index, total| {
            emit_to(
                &app,
                &label,
                EXPORT_PROGRESS,
                ExportProgressDto { index, total },
            );
        };
        write_export(&app, kind, destination, payload, &mut progress).map(Some)
    })
    .await
    .map_err(|error| IpcError::from(AppError::file_system(error)))?
}

/// Le système propose l'emplacement et le nom : sans filtre, il garde l'extension donnée.
#[cfg(mobile)]
fn ask_destination(
    app: &AppHandle,
    _window: &WebviewWindow,
    kind: ExportKind,
    title: &str,
) -> Option<Destination> {
    app.dialog()
        .file()
        .set_file_name(export::suggested_file_name(kind, title))
        .blocking_save_file()
}

/// Écrit l'export dans un fichier temporaire, puis le recopie : Android ne rend pas un chemin
/// mais une URI, que seul le système sait ouvrir.
#[cfg(mobile)]
fn write_export(
    app: &AppHandle,
    kind: ExportKind,
    destination: Destination,
    payload: ExportPayload,
    progress: ExportProgress<'_>,
) -> IpcResult<String> {
    let failed = |error: &dyn std::fmt::Display| IpcError::from(AppError::file_system(error));
    let folder = app.path().app_cache_dir().map_err(|error| failed(&error))?;
    std::fs::create_dir_all(&folder).map_err(|error| failed(&error))?;
    let draft = folder.join(DRAFT_FILE);
    let written = export::save(
        &desktop(app).services.export,
        kind,
        &draft,
        payload,
        progress,
    )
    .and_then(|_| copy_to(app, &draft, destination).map_err(|error| failed(&error)));

    // Une note exportée ne reste pas dans le cache, même après un échec
    if let Err(error) = std::fs::remove_file(&draft) {
        tracing::warn!(%error, "fichier temporaire d'export non supprimé");
    }
    written
}

#[cfg(mobile)]
fn copy_to(
    app: &AppHandle,
    draft: &std::path::Path,
    destination: Destination,
) -> std::io::Result<String> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let name = destination.to_string();
    let mut target = app.fs().open(destination, options)?;

    std::io::copy(&mut std::fs::File::open(draft)?, &mut target)?;
    target.sync_all()?;
    Ok(name)
}

#[cfg(desktop)]
fn write_export(
    app: &AppHandle,
    kind: ExportKind,
    destination: Destination,
    payload: ExportPayload,
    progress: ExportProgress<'_>,
) -> IpcResult<String> {
    export::save(
        &desktop(app).services.export,
        kind,
        &destination,
        payload,
        progress,
    )
}

#[cfg(desktop)]
fn ask_destination(
    app: &AppHandle,
    window: &WebviewWindow,
    kind: ExportKind,
    title: &str,
) -> Option<Destination> {
    let language = desktop(app).services.settings.current().language;
    let filter = match kind {
        ExportKind::Markdown => MessageKey::FilterMarkdown,
        ExportKind::Html => MessageKey::FilterHtml,
        ExportKind::Pdf => MessageKey::FilterPdf,
        ExportKind::Zip | ExportKind::PdfZip => MessageKey::FilterZip,
    };
    let mut dialog = app
        .dialog()
        .file()
        .set_parent(window)
        .set_file_name(export::suggested_file_name(kind, title))
        .add_filter(message(language, filter), &[kind.extension()]);
    if let Ok(documents) = app.path().document_dir() {
        dialog = dialog.set_directory(documents);
    }
    dialog.blocking_save_file()?.into_path().ok()
}
