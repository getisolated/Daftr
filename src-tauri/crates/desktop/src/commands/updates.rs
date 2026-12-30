//! Commandes des mises à jour.

use app::Refusal;
#[cfg(desktop)]
use presentation::IpcError;
use presentation::IpcResult;
use presentation::dto::UpdateInfoDto;
#[cfg(desktop)]
use tauri::AppHandle;

#[cfg(desktop)]
use crate::updater;

#[cfg(desktop)]
#[tauri::command]
pub async fn update_get_info(app: AppHandle) -> Option<UpdateInfoDto> {
    updater::info(&app)
}

/// Télécharge (si besoin) et installe la mise à jour ; l'app se ferme et se relance.
#[cfg(desktop)]
#[tauri::command]
pub async fn update_apply(app: AppHandle) -> IpcResult<()> {
    if updater::info(&app).is_none() {
        return Err(Refusal::NoUpdate.into());
    }
    updater::apply(&app)
        .await
        .map_err(|error| IpcError::invalid_input(format!("{error:#}")))
}

/// Pas de mise à jour intégrée sur mobile.
#[cfg(mobile)]
#[tauri::command]
pub async fn update_get_info() -> Option<UpdateInfoDto> {
    None
}

#[cfg(mobile)]
#[tauri::command]
pub async fn update_apply() -> IpcResult<()> {
    Err(Refusal::NoUpdate.into())
}
