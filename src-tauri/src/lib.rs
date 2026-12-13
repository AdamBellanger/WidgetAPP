mod actions;
mod applemusic;
mod batteries;
mod calls;
mod commands;
mod config;
mod desktop;
mod icloud;
mod ics;
mod layout;
mod logger;
mod media;
mod platform;
mod reminders;
mod secrets;
mod state;
mod store;
mod system;
mod tray;
mod weather;
mod wm;

use state::{AppState, Paths};
use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const EDIT_SHORTCUT: &str = "ctrl+alt+e";

pub(crate) fn set_autostart(_app: &AppHandle, enabled: bool) {
    if let Err(e) = apply_autostart(enabled) {
        log::error!("autostart update failed: {e}");
    }
}

/// "Start with Windows" for the current user only (HKCU Run key). The autostart plugin
/// picks HKLM (all users) when the process is elevated, which a per-user app must not do.
fn apply_autostart(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_string_lossy();
    let launcher = auto_launch::AutoLaunchBuilder::new()
        .set_app_name("DeskWidgets")
        .set_app_path(exe.trim_start_matches(r"\\?\"))
        .set_args(&["--autostart"])
        .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser)
        .build()
        .map_err(|e| e.to_string())?;
    if launcher.is_enabled().unwrap_or(false) == enabled {
        return Ok(());
    }
    if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    }
    .map_err(|e| e.to_string())
}

/// Toasts need a registered AppUserModelId with an icon file on disk.
fn register_toasts(root: &std::path::Path) {
    #[cfg(windows)]
    {
        let icon = root.join("icon.png");
        if !icon.exists() {
            let _ = std::fs::write(&icon, include_bytes!("../icons/128x128.png"));
        }
        if let Err(e) = platform::register_aumid(&icon) {
            log::warn!("AUMID registration failed, toasts will use the fallback: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = root;
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let root = app.path().app_config_dir()?;
    logger::init(root.join("deskwidgets.log"));
    let paths = Paths {
        config: root.join("config.json"),
        data: root.join("data"),
    };
    let outcome = config::load(&paths.config);
    let write_back = match &outcome {
        config::LoadOutcome::Fresh(_) => true,
        config::LoadOutcome::Loaded { migrated, .. } => *migrated,
        config::LoadOutcome::Recovered { backup, .. } => {
            log::warn!("config was invalid, moved to {backup}");
            true
        }
    };
    let config = outcome.into_config();
    let onboarded = config.global.onboarded;
    let autostart = config.global.autostart;
    app.manage(AppState::new(paths, config));
    app.manage(system::SysMonitor::default());
    app.manage(media::MediaService::new(
        root.join("cache").join("media-recent.json"),
    ));
    app.manage(reminders::Reminders::load(root.join("reminders.json")));
    register_toasts(&root);
    app.manage(icloud::ICloud::new(root.join("cache").join("icloud.json")));
    app.manage(weather::WeatherService::new(
        root.join("cache").join("weather.json"),
    ));

    let handle = app.handle().clone();
    let st = app.state::<AppState>();
    st.init_saver(&handle);
    if write_back {
        st.save_now();
    }

    set_autostart(&handle, autostart);
    tray::create(&handle)?;
    if let Err(e) = handle.global_shortcut().register(EDIT_SHORTCUT) {
        log::warn!("cannot register {EDIT_SHORTCUT}: {e}");
    }
    media::start(handle.clone());
    reminders::start(handle.clone());
    icloud::start(handle.clone());
    wm::install_move_handler(&handle);
    wm::sync_windows(&handle);
    desktop::start(app.handle());
    if !onboarded {
        wm::open_manager(&handle, Some("gallery"), None)?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = wm::open_manager(app, None, None);
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        actions::toggle_edit_mode(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::get_runtime,
            commands::set_edit_mode,
            commands::set_hidden,
            commands::add_instance,
            commands::duplicate_instance,
            commands::remove_instance,
            commands::update_instance_settings,
            commands::update_global,
            commands::open_manager,
            commands::quit_app,
            store::store_get,
            store::store_set,
            system::system_snapshot,
            weather::weather_get,
            batteries::batteries_get,
            icloud::calendar_events,
            icloud::calendar_sync,
            icloud::icloud_connect,
            icloud::icloud_disconnect,
            media::media_get,
            media::media_control,
            media::media_recent,
            media::media_play_recent,
            media::media_open_app,
            reminders::reminders_list,
            reminders::reminders_upsert,
            reminders::reminders_delete,
            reminders::reminders_snooze,
            reminders::reminders_dismiss,
            calls::quick_call,
        ])
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app, event| match event {
        // Closing the last window (e.g. the manager with no widgets) must not quit:
        // the app lives in the tray. Explicit exits carry an exit code.
        RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
        RunEvent::Exit => app.state::<AppState>().save_now(),
        _ => {}
    });
}
