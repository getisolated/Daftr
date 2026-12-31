//! États du moteur préparés pour le renderer.

use adapter_cloud::engine::{CloudDevice, CloudState, CloudStatus, JoinState, LinkState};
use presentation::dto::{
    CloudDeviceDto, CloudJoinDto, CloudLinkDto, CloudStatusDto, CloudStatusKind,
};

/// L'état d'un profil.
pub fn status_dto(status: &CloudStatus) -> CloudStatusDto {
    CloudStatusDto {
        state: match status.state {
            CloudState::Syncing => CloudStatusKind::Syncing,
            CloudState::UpToDate => CloudStatusKind::UpToDate,
            CloudState::Paused => CloudStatusKind::Paused,
            CloudState::Offline => CloudStatusKind::Offline,
            CloudState::QuotaFull => CloudStatusKind::QuotaFull,
            CloudState::Error => CloudStatusKind::Error,
        },
        reason: status.reason.map(str::to_owned),
        too_large: u32::try_from(status.too_large).unwrap_or(u32::MAX),
        unreadable: status.unreadable,
    }
}

/// Un appareil du compte.
pub fn device_dto(device: CloudDevice) -> CloudDeviceDto {
    CloudDeviceDto {
        id: device.id.to_string(),
        name: device.name,
        created_at: device.created_at.saturating_mul(1000),
        current: device.current,
    }
}

/// Étape de « Lier un appareil ».
pub fn link_dto(state: &LinkState) -> CloudLinkDto {
    match state {
        LinkState::Opening => CloudLinkDto::Opening,
        LinkState::Waiting {
            uri,
            qr_svg,
            replaced,
        } => CloudLinkDto::Waiting {
            uri: uri.clone(),
            qr_svg: qr_svg.clone(),
            replaced: *replaced,
        },
        LinkState::Requested { name, code } => CloudLinkDto::Requested {
            name: name.clone(),
            code: code.clone(),
        },
        LinkState::Linked { name } => CloudLinkDto::Linked { name: name.clone() },
        LinkState::Failed { reason } => CloudLinkDto::Failed {
            reason: (*reason).to_owned(),
        },
    }
}

/// Étape de « Rejoindre un cloud existant ».
pub fn join_dto(state: &JoinState) -> CloudJoinDto {
    match state {
        JoinState::Opening => CloudJoinDto::Opening,
        JoinState::Comparing { code } => CloudJoinDto::Comparing { code: code.clone() },
        JoinState::Joined => CloudJoinDto::Joined,
        JoinState::Failed { reason } => CloudJoinDto::Failed {
            reason: (*reason).to_owned(),
        },
    }
}
