//! Effets d'un changement de réglages hors du renderer.

use app::settings::SettingsChange;
use tauri::AppHandle;

use crate::state::desktop;
use crate::windows::main_window;
#[cfg(desktop)]
use crate::windows::overlay;
use crate::{mcp, sync};
#[cfg(desktop)]
use crate::{startup, tray, updater};

/// Applique ce que le changement implique (le raccourci global est déjà enregistré par
/// l'appelant, avant d'accepter le changement).
pub fn apply(app: &AppHandle, change: &SettingsChange) {
    #[cfg(desktop)]
    if change.overlay_size_changed() {
        overlay::apply_size(app, change);
    }
    #[cfg(desktop)]
    if change.zoom_changed() {
        main_window::apply_zoom(app, &change.after);
    }
    #[cfg(mobile)]
    if change.text_size_changed() {
        main_window::apply_text_size(app, &change.after);
    }
    #[cfg(desktop)]
    if change.launch_at_startup_changed() {
        startup::apply(app, change.after.launch_at_startup);
    }
    #[cfg(target_os = "macos")]
    if change.menu_bar_icon_changed() {
        tray::set_visible(app, change.after.show_menu_bar_icon);
    }
    #[cfg(desktop)]
    if change.language_changed() {
        tray::set_language(app, change.after.language);
        #[cfg(target_os = "macos")]
        crate::menu::set_language(app, change.after.language);
    }
    #[cfg(desktop)]
    if change.auto_update_changed() {
        updater::on_auto_update_changed(app);
    }
    if change.mcp_changed() {
        mcp::sync(app);
    }
    if change.sync_changed() {
        sync::on_settings_changed(app);
    }
    // Un profil verrouillé n'a pas de surveillance : il prendra les réglages à son ouverture
    if change.collections_exclude_changed()
        && let Some(data) = desktop(app).services.data.current()
    {
        data.collections
            .set_excludes(&change.after.collections_exclude);
    }
}
