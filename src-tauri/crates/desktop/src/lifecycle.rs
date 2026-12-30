//! Cycle de vie : rester dans le tray et quitter pour de bon (bureau), revenir au premier
//! plan (mobile).

use tauri::{AppHandle, RunEvent};

#[cfg(desktop)]
use crate::state::desktop;
use crate::sync;
#[cfg(desktop)]
use crate::updater;
#[cfg(target_os = "macos")]
use crate::{open_args, windows::main_window};

/// Quitte pour de bon (menu du tray, menu d'application de macOS).
#[cfg(desktop)]
pub fn quit(app: &AppHandle) {
    desktop(app).set_quitting();
    app.exit(0);
}

/// Événements de la boucle principale. En arrière-plan, le système gèle l'app et ses connexions
/// tombent : au retour, l'appareil s'annonce de nouveau et rattrape son retard.
#[cfg(mobile)]
pub fn on_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        RunEvent::WindowEvent {
            event: tauri::WindowEvent::Resumed,
            ..
        } => sync::on_resumed(app),
        RunEvent::Exit => sync::shutdown(app),
        _ => {}
    }
}

/// Événements de la boucle principale.
#[cfg(desktop)]
pub fn on_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        // Sans fenêtre ouverte, l'app vit dans le tray : seule une sortie demandée (code
        // fourni par `exit`) la ferme
        RunEvent::ExitRequested {
            api, code: None, ..
        } => api.prevent_exit(),
        RunEvent::Exit => {
            sync::shutdown(app);
            updater::install_on_exit(app);
        }
        // Clic sur l'icône du Dock : la fenêtre cachée revient
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => main_window::show(app),
        // Fichiers ouverts depuis le Finder (double-clic, « Ouvrir avec », glisser sur le Dock)
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => open_args::open_from_urls(app, &urls),
        _ => {}
    }
}
