//! État partagé de l'application, géré par Tauri (`app.state::<DesktopState>()`).

#[cfg(desktop)]
use std::sync::atomic::{AtomicBool, Ordering};

use presentation::Services;
use tauri::{AppHandle, Manager};

use crate::mcp::McpState;
#[cfg(desktop)]
use crate::shortcut::ShortcutState;
use crate::sync::SyncState;
#[cfg(desktop)]
use crate::updater::UpdateState;
#[cfg(desktop)]
use crate::windows::overlay::OverlayState;

/// Services et état des fenêtres.
pub struct DesktopState {
    /// Cas d'usage.
    pub services: Services,
    /// Fermer la fenêtre la cache dans le tray ; seul un vrai « Quitter » ferme l'app.
    #[cfg(desktop)]
    quitting: AtomicBool,
    /// Les fichiers passés au lancement ne s'ouvrent qu'au premier chargement de la fenêtre.
    #[cfg(desktop)]
    launch_files_opened: AtomicBool,
    /// Overlay de note rapide.
    #[cfg(desktop)]
    pub overlay: OverlayState,
    /// Raccourci global enregistré.
    #[cfg(desktop)]
    pub shortcut: ShortcutState,
    /// Mise à jour trouvée / téléchargée.
    #[cfg(desktop)]
    pub updates: UpdateState,
    /// Serveur MCP.
    pub mcp: McpState,
    /// Synchronisation entre appareils.
    pub sync: SyncState,
}

impl DesktopState {
    /// État initial.
    pub fn new(services: Services, sync: SyncState) -> Self {
        Self {
            services,
            #[cfg(desktop)]
            quitting: AtomicBool::new(false),
            #[cfg(desktop)]
            launch_files_opened: AtomicBool::new(false),
            #[cfg(desktop)]
            overlay: OverlayState::default(),
            #[cfg(desktop)]
            shortcut: ShortcutState::default(),
            #[cfg(desktop)]
            updates: UpdateState::default(),
            mcp: McpState::default(),
            sync,
        }
    }

    /// L'application est en train de quitter.
    #[cfg(desktop)]
    pub fn is_quitting(&self) -> bool {
        self.quitting.load(Ordering::Relaxed)
    }

    /// Marque l'application comme quittant : les fenêtres se ferment vraiment.
    #[cfg(desktop)]
    pub fn set_quitting(&self) {
        self.quitting.store(true, Ordering::Relaxed);
    }

    /// `true` la première fois seulement.
    #[cfg(desktop)]
    pub fn take_launch_files(&self) -> bool {
        !self.launch_files_opened.swap(true, Ordering::Relaxed)
    }
}

/// L'état de l'application (géré dès `setup`).
pub fn desktop(app: &AppHandle) -> tauri::State<'_, DesktopState> {
    app.state::<DesktopState>()
}
