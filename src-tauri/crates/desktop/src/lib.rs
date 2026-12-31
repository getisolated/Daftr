//! Application Daftr (bureau et mobile) : assemble les adaptateurs, les fenêtres, le
//! tray (et le menu d'application sur macOS) et les commandes IPC.

mod commands;
mod data_dir;
mod events;
mod file_protocol;
mod lifecycle;
mod mcp;
#[cfg(target_os = "macos")]
mod menu;
#[cfg(desktop)]
mod open_args;
mod profiles;
mod settings_effects;
mod setup;
#[cfg(desktop)]
mod shortcut;
#[cfg(desktop)]
mod startup;
mod state;
mod sync;
#[cfg(desktop)]
mod tray;
#[cfg(desktop)]
mod updater;
mod windows;

/// Lance l'application ; rend la main à la sortie.
#[cfg(desktop)]
pub fn run() -> anyhow::Result<()> {
    use tauri_plugin_autostart::MacosLauncher;

    platform::logging::init_logging("info").map_err(|error| anyhow::anyhow!(error))?;

    let app = tauri::Builder::default()
        // En premier : un second lancement ne doit rien initialiser
        .plugin(tauri_plugin_single_instance::init(
            open_args::on_second_instance,
        ))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![startup::HIDDEN_ARG]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol(file_protocol::SCHEME, file_protocol::handle)
        .setup(|app| setup::run(app).map_err(Into::into))
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!())?;

    app.run(lifecycle::on_run_event);
    Ok(())
}

/// Lance l'application mobile : ni tray, ni raccourci global, ni mise à jour intégrée.
#[cfg(mobile)]
pub fn run() -> anyhow::Result<()> {
    platform::logging::init_logging("info").map_err(|error| anyhow::anyhow!(error))?;

    tauri::Builder::default()
        .plugin(tauri_plugin_barcode_scanner::init())
        // Pour les exports, depuis Rust : la page n'a aucune permission sur les fichiers
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_asynchronous_uri_scheme_protocol(file_protocol::SCHEME, file_protocol::handle)
        .setup(|app| setup::run(app).map_err(Into::into))
        .invoke_handler(commands::handler())
        .build(tauri::generate_context!())?
        .run(lifecycle::on_run_event);
    Ok(())
}

/// Point d'entrée appelé par l'activité Android ou l'application iOS.
#[cfg(mobile)]
#[allow(unsafe_code, missing_docs)]
mod entry {
    #[tauri::mobile_entry_point]
    fn start() {
        if let Err(error) = super::run() {
            tracing::error!(error = format!("{error:#}"), "lancement impossible");
        }
    }
}
