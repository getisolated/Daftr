//! Ce que la plateforme permet.

use presentation::dto::AppCapabilitiesDto;

#[tauri::command]
pub async fn app_capabilities() -> AppCapabilitiesDto {
    if cfg!(desktop) {
        AppCapabilitiesDto::DESKTOP
    } else {
        AppCapabilitiesDto::MOBILE
    }
}
