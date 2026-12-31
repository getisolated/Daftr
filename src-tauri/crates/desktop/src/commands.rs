//! Commandes IPC appelées par le renderer (`invoke('notes_get_all')`…).
//!
//! Toutes sont asynchrones : elles tournent hors du thread principal, qui garde la main sur
//! les fenêtres (les dialogues bloquants en dépendent).

mod clipboard;
mod cloud;
mod collection_sync;
mod collections;
mod export;
mod folders;
mod mcp;
mod notes;
mod profiles;
mod settings;
mod shell;
mod sync;
mod updates;

use tauri::ipc::Invoke;

/// Le routeur des commandes.
pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        notes::notes_get_all,
        notes::notes_get_by_id,
        notes::notes_create,
        notes::notes_update,
        notes::notes_move,
        notes::notes_place,
        notes::notes_delete,
        notes::notes_restore,
        notes::notes_set_color,
        notes::notes_search,
        notes::notes_by_tag,
        notes::notes_all_tags,
        folders::folders_get_all,
        folders::folders_create,
        folders::folders_rename,
        folders::folders_move,
        folders::folders_place,
        folders::folders_delete,
        folders::folders_empty,
        folders::folders_set_color,
        collections::collections_list,
        collections::collections_pick,
        collections::collections_remove,
        collections::collections_rename,
        collections::collections_relocate,
        collections::collections_load,
        collections::collections_read,
        collections::collections_write,
        collections::collections_create_file,
        collections::collections_rename_path,
        collections::collections_move_path,
        collections::collections_trash,
        collections::collections_reveal,
        collections::collections_search,
        collections::collections_cancel_search,
        collections::collections_graph,
        collection_sync::collection_sync_state,
        collection_sync::collection_sync_summary,
        collection_sync::collection_sync_inspect_folder,
        collection_sync::collection_sync_share,
        collection_sync::collection_sync_stop,
        collection_sync::collection_sync_set_device,
        collection_sync::collection_sync_activate,
        collection_sync::collection_sync_ignore,
        collection_sync::collection_sync_relink,
        collection_sync::collection_sync_pick_folder,
        collection_sync::collection_conflict_resolve,
        profiles::profiles_state,
        profiles::profiles_unlock,
        profiles::profiles_switch,
        profiles::profiles_create,
        profiles::profiles_rename,
        profiles::profiles_set_icon,
        profiles::profiles_remove_icon,
        profiles::profiles_icon,
        profiles::profiles_set_password,
        profiles::profiles_delete,
        profiles::profiles_transfer,
        settings::settings_get,
        settings::settings_set,
        settings::overlay_hide,
        mcp::mcp_status,
        mcp::mcp_regenerate_token,
        export::export_save,
        updates::update_get_info,
        updates::update_apply,
        shell::shell_open_external,
        clipboard::clipboard_read_text,
        sync::sync_state,
        sync::sync_devices,
        sync::sync_profile,
        sync::sync_start_pairing,
        sync::sync_stop_pairing,
        sync::sync_pair,
        sync::sync_profile_shares,
        sync::sync_set_profile_shared,
        sync::sync_profile_offers,
        sync::sync_answer_profile_offer,
        sync::sync_remove_device,
        sync::sync_now,
        sync::sync_set_paused,
        sync::sync_set_device_name,
        sync::sync_set_port,
        cloud::cloud_state,
        cloud::cloud_connect,
        cloud::cloud_disconnect,
        cloud::cloud_recovery_key,
        cloud::cloud_devices,
        cloud::cloud_revoke_device,
        cloud::cloud_start_link,
        cloud::cloud_answer_link,
        cloud::cloud_stop_link,
        cloud::cloud_start_join,
        cloud::cloud_stop_join,
        cloud::cloud_answer_request,
        cloud::cloud_sync_now,
    ]
}
