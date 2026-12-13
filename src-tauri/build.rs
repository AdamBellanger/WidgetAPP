const COMMANDS: &[&str] = &[
    "get_config",
    "get_runtime",
    "set_edit_mode",
    "set_hidden",
    "add_instance",
    "duplicate_instance",
    "remove_instance",
    "update_instance_settings",
    "update_global",
    "open_manager",
    "quit_app",
    "store_get",
    "store_set",
    "system_snapshot",
    "weather_get",
    "batteries_get",
    "calendar_events",
    "calendar_sync",
    "icloud_connect",
    "icloud_disconnect",
    "media_get",
    "media_control",
    "media_recent",
    "media_play_recent",
    "media_open_app",
    "reminders_list",
    "reminders_upsert",
    "reminders_delete",
    "reminders_snooze",
    "reminders_dismiss",
    "quick_call",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
