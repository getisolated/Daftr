//! Branchement du cloud sur l'application : démarrage, réglages, profil supprimé, liaisons
//! suivies par les fenêtres, fermeture.

use adapter_cloud::engine::{JoinState, LinkState};
use domain::profile::ProfileId;
use presentation::events::{CLOUD_JOIN, CLOUD_LINK, NOTES_CHANGED};
use tauri::{AppHandle, Manager, async_runtime};
use tokio::sync::watch;

use super::{join_dto, link_dto};
use crate::events::emit_all;
use crate::state::{DesktopState, desktop};

/// Démarre les profils branchés, en tâche de fond (après l'ouverture de la fenêtre).
pub fn start(app: &AppHandle) {
    on_settings_changed(app);
    let app = app.clone();
    async_runtime::spawn(async move {
        if let Err(error) = desktop(&app).cloud.engine.start().await {
            tracing::warn!(%error, "synchronisation cloud non démarrée");
        }
    });
}

/// La pause est commune au LAN et au cloud.
pub fn on_settings_changed(app: &AppHandle) {
    let state = desktop(app);
    let paused = state.services.settings.current().sync_paused;
    state.cloud.engine.set_paused(paused);
}

/// Un profil a été supprimé : sa tâche s'arrête et ses secrets sont effacés.
pub fn on_profile_deleted(app: &AppHandle, profile: ProfileId) {
    let app = app.clone();
    async_runtime::spawn(async move {
        let cloud = &desktop(&app).cloud;
        cloud.forget_requests(&profile);
        if let Err(error) = cloud.engine.forget_profile(&profile).await {
            tracing::warn!(%error, "secrets du profil supprimé non effacés");
        }
    });
}

/// Relaie aux fenêtres les étapes de « Lier un appareil ».
pub fn forward_link(app: &AppHandle, mut state: watch::Receiver<LinkState>) {
    let app = app.clone();
    let number = desktop(&app).cloud.watch();
    async_runtime::spawn(async move {
        while state.changed().await.is_ok() {
            let step = link_dto(&state.borrow_and_update());
            if !desktop(&app).cloud.is_watched(number) {
                return;
            }
            emit_all(&app, CLOUD_LINK, step);
        }
    });
}

/// Relaie aux fenêtres les étapes de « Rejoindre un cloud existant ».
pub fn forward_join(app: &AppHandle, profile: ProfileId, mut state: watch::Receiver<JoinState>) {
    let app = app.clone();
    let number = desktop(&app).cloud.watch();
    async_runtime::spawn(async move {
        while state.changed().await.is_ok() {
            let step = state.borrow_and_update().clone();
            let cloud = &desktop(&app).cloud;
            if step == JoinState::Joined {
                cloud.joined(&profile);
                emit_all(&app, NOTES_CHANGED, ());
            }
            if cloud.is_watched(number) {
                emit_all(&app, CLOUD_JOIN, join_dto(&step));
            }
        }
    });
}

/// Fermeture : ce qui n'est pas envoyé le sera au prochain lancement.
pub fn shutdown(app: &AppHandle) {
    if let Some(state) = app.try_state::<DesktopState>() {
        state.cloud.engine.shutdown();
    }
}
