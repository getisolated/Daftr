//! Commandes de la synchronisation cloud. Elles portent toutes sur le profil actif, déverrouillé.

use adapter_cloud::crypto::RecoveryKey;
use adapter_cloud::engine::{ConnectRequest, JoinRequest, LinkMode};
use adapter_cloud::protocol::{AccessToken, DeviceId, ServerAddress};
use app::ports::cloud::CloudStore;
use domain::profile::ProfileId;
use domain::sync::DeviceName;
use presentation::dto::{CloudDeviceDto, CloudOverviewDto, CloudRequestDto};
use presentation::events::NOTES_CHANGED;
use presentation::sync::parse_device_key;
use presentation::{IpcError, IpcResult};
use tauri::AppHandle;

use crate::cloud::{self, cloud_error, device_dto, status_dto};
use crate::events::emit_all;
use crate::state::desktop;

/// Le profil actif ; refusé tant qu'il est verrouillé.
fn active(app: &AppHandle) -> IpcResult<ProfileId> {
    let data = &desktop(app).services.data;
    data.get()?;
    Ok(data.profile())
}

/// Le profil actif, son mot de passe vérifié : ce qui suit montre ou donne ses clés.
fn active_with_password(app: &AppHandle, password: Option<&str>) -> IpcResult<ProfileId> {
    let profile = active(app)?;
    let profiles = &desktop(app).services.profiles;
    profiles.check_password(&profile, password)?;
    Ok(profile)
}

fn device_name(app: &AppHandle) -> DeviceName {
    let state = desktop(app);
    state.sync.device_name(&state.services.settings.current())
}

/// Le cloud du profil actif.
#[tauri::command]
pub async fn cloud_state(app: AppHandle) -> IpcResult<CloudOverviewDto> {
    let profile = active(&app)?;
    let state = desktop(&app);
    let vault = state.sync.profiles.store_of(&profile)?.cloud_vault()?;
    let protected = state.services.profiles.get(&profile)?.is_protected();
    let requests = state.cloud.requests(&profile).into_iter();
    Ok(CloudOverviewDto {
        server: vault.map(|vault| vault.server),
        status: state.cloud.engine.status(&profile).as_ref().map(status_dto),
        password_required: protected,
        requests: requests
            .map(|request| CloudRequestDto {
                device_key: request.device.to_string(),
                device_name: request.name.as_str().to_owned(),
            })
            .collect(),
    })
}

/// Branche le profil sur un serveur ; sans `recovery`, crée un nouveau cloud.
#[tauri::command]
pub async fn cloud_connect(
    app: AppHandle,
    server: String,
    token: String,
    recovery: Option<String>,
) -> IpcResult<()> {
    let profile = active(&app)?;
    let request = ConnectRequest {
        profile: profile.clone(),
        server: parse_server(&server)?,
        token: AccessToken::parse(token.trim())
            .ok_or_else(|| IpcError::invalid_input("invalid access token"))?,
        recovery: recovery.as_deref().map(parse_recovery).transpose()?,
        device_name: device_name(&app),
    };
    let cloud = &desktop(&app).cloud;
    cloud.engine.connect(request).await.map_err(cloud_error)?;
    cloud.joined(&profile);
    emit_all(&app, NOTES_CHANGED, ());
    Ok(())
}

/// Débranche le profil ; `erase` efface aussi ses données du serveur, pour tous les appareils.
#[tauri::command]
pub async fn cloud_disconnect(app: AppHandle, erase: bool) -> IpcResult<()> {
    let profile = active(&app)?;
    desktop(&app).cloud.disconnect(&profile, erase).await
}

/// La clé de récupération du profil.
#[tauri::command]
pub async fn cloud_recovery_key(app: AppHandle, password: Option<String>) -> IpcResult<String> {
    let profile = active_with_password(&app, password.as_deref())?;
    let key = desktop(&app).cloud.engine.recovery_key(&profile).await;
    key.map(|key| key.to_string()).map_err(cloud_error)
}

/// Les appareils qui ont accès au serveur.
#[tauri::command]
pub async fn cloud_devices(app: AppHandle) -> IpcResult<Vec<CloudDeviceDto>> {
    let profile = active(&app)?;
    let devices = desktop(&app).cloud.engine.devices(&profile).await;
    Ok(devices
        .map_err(cloud_error)?
        .into_iter()
        .map(device_dto)
        .collect())
}

/// Coupe l'accès d'un appareil au serveur.
#[tauri::command]
pub async fn cloud_revoke_device(app: AppHandle, id: String) -> IpcResult<()> {
    let profile = active(&app)?;
    let device =
        DeviceId::parse(&id).ok_or_else(|| IpcError::invalid_input("invalid cloud device"))?;
    let engine = &desktop(&app).cloud.engine;
    engine
        .revoke_device(&profile, device)
        .await
        .map_err(cloud_error)
}

/// « Lier un appareil » par QR code, ou par un lien à copier (`copy`). Les étapes arrivent par
/// `cloud:link`.
#[tauri::command]
pub async fn cloud_start_link(
    app: AppHandle,
    copy: bool,
    password: Option<String>,
) -> IpcResult<()> {
    let profile = active_with_password(&app, password.as_deref())?;
    let mode = if copy { LinkMode::Copy } else { LinkMode::Qr };
    let engine = &desktop(&app).cloud.engine;
    let state = engine
        .start_link(&profile, mode)
        .await
        .map_err(cloud_error)?;
    cloud::forward_link(&app, state);
    Ok(())
}

/// Autorise ou refuse l'appareil affiché.
#[tauri::command]
pub async fn cloud_answer_link(app: AppHandle, accept: bool) {
    desktop(&app).cloud.engine.answer_link(accept);
}

/// Ferme la liaison.
#[tauri::command]
pub async fn cloud_stop_link(app: AppHandle) {
    desktop(&app).cloud.engine.stop_link();
}

/// « Rejoindre un cloud existant » par un lien collé. Les étapes arrivent par `cloud:join`.
#[tauri::command]
pub async fn cloud_start_join(app: AppHandle, uri: String) -> IpcResult<()> {
    let profile = active(&app)?;
    let request = JoinRequest {
        profile: profile.clone(),
        uri: uri.trim().to_owned(),
        device_name: device_name(&app),
    };
    let engine = &desktop(&app).cloud.engine;
    let state = engine.start_join(request).await.map_err(cloud_error)?;
    cloud::forward_join(&app, profile, state);
    Ok(())
}

/// Abandonne la demande.
#[tauri::command]
pub async fn cloud_stop_join(app: AppHandle) {
    desktop(&app).cloud.engine.stop_join();
}

/// Donne ou refuse l'accès au cloud à un appareil du réseau local.
#[tauri::command]
pub async fn cloud_answer_request(
    app: AppHandle,
    device_key: String,
    accept: bool,
    password: Option<String>,
) -> IpcResult<()> {
    let device = parse_device_key(&device_key)?;
    let profile = if accept {
        active_with_password(&app, password.as_deref())?
    } else {
        active(&app)?
    };
    desktop(&app).cloud.answer(&profile, device, accept).await
}

/// « Synchroniser maintenant », même après une erreur.
#[tauri::command]
pub async fn cloud_sync_now(app: AppHandle) {
    desktop(&app).cloud.engine.sync_now();
}

/// L'adresse saisie, en `https` si rien n'est précisé.
fn parse_server(text: &str) -> IpcResult<ServerAddress> {
    let text = text.trim();
    let parsed = if text.contains("://") {
        ServerAddress::parse(text)
    } else {
        ServerAddress::parse(&format!("https://{text}"))
    };
    parsed.map_err(|_| IpcError::invalid_input("invalid server address"))
}

fn parse_recovery(text: &str) -> IpcResult<RecoveryKey> {
    RecoveryKey::parse(text).ok_or_else(|| IpcError::invalid_input("invalid recovery key"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_address_defaults_to_https() {
        let address = parse_server(" notes.example.org/cloud/ ").unwrap();
        assert_eq!(address.to_string(), "https://notes.example.org/cloud");
        assert!(parse_server("http://notes.example.org").is_err());
        assert!(parse_server("").is_err());
    }
}
