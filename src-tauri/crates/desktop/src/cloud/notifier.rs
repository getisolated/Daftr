//! Événements du cloud vers les fenêtres.

use app::ports::cloud::CloudApplied;
use domain::profile::ProfileId;
use domain::sync::DeviceName;
use presentation::dto::{CloudAdoptedDto, NotesSyncedDto};
use presentation::events::{
    CLOUD_ADOPTED, CLOUD_CHANGED, CLOUD_NOTES_LEFT, NOTES_CHANGED, SYNC_NOTES_SYNCED,
};
use tauri::AppHandle;

use super::CloudNotifier;
use crate::events::emit_all;
use crate::state::desktop;

/// Notifications envoyées à toutes les fenêtres.
pub struct WindowCloudNotifier {
    app: AppHandle,
}

impl WindowCloudNotifier {
    /// Destinataire branché sur l'application.
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }

    fn is_active(&self, profile: &ProfileId) -> bool {
        desktop(&self.app).services.data.profile() == *profile
    }
}

impl CloudNotifier for WindowCloudNotifier {
    fn changed(&self, profile: &ProfileId) {
        if self.is_active(profile) {
            emit_all(&self.app, CLOUD_CHANGED, ());
        }
    }

    /// Même événement que pour le LAN : la note ouverte et les listes se mettent à jour.
    fn applied(&self, profile: &ProfileId, applied: &CloudApplied) {
        let active = self.is_active(profile);
        let synced = NotesSyncedDto {
            profile_id: profile.as_str().to_owned(),
            active,
            uuids: applied.notes.iter().map(ToString::to_string).collect(),
            folders: applied.folders,
            device_name: None,
        };
        emit_all(&self.app, SYNC_NOTES_SYNCED, synced);
        if active {
            // Avant la relecture des listes : la fenêtre y cherche encore ces notes
            if !applied.removed.is_empty() {
                let left: Vec<String> = applied.removed.iter().map(ToString::to_string).collect();
                emit_all(&self.app, CLOUD_NOTES_LEFT, left);
            }
            emit_all(&self.app, NOTES_CHANGED, ());
        }
    }

    fn adopted(&self, profile: &ProfileId, from: &DeviceName, reason: Option<&'static str>) {
        let profiles = &desktop(&self.app).services.profiles;
        let adopted = CloudAdoptedDto {
            profile_name: profiles.get(profile).ok().and_then(|profile| profile.name),
            device_name: from.as_str().to_owned(),
            reason: reason.map(str::to_owned),
        };
        emit_all(&self.app, CLOUD_ADOPTED, adopted);
        // Le dossier Cloud vient d'apparaître
        if self.is_active(profile) {
            emit_all(&self.app, NOTES_CHANGED, ());
        }
    }
}
