mod actions;
mod commands;
mod config;
mod layout;
mod logger;
mod media;
mod platform;
mod state;
mod store;
mod system;
mod tray;
mod weather;
mod wm;

use state::{AppState, Paths};
use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const EDIT_SHORTCUT: &str = "ctrl+alt+e";

pub(crate) fn set_autostart(app: &AppHandle, enabled: bool) {
    let launcher = app.autolaunch();
    let current = launcher.is_enabled().unwrap_or(false);
    if current == enabled {
        return;
    }
    let res = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    if let Err(e) = res {
        log::error!("autostart update failed: {e}");
    }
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
    app.manage(wm::GeometryTracker::default());
    app.manage(system::SysMonitor::default());
    app.manage(media::MediaService::default());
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
    wm::sync_windows(&handle);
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
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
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
        .on_window_event(wm::on_window_event)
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
            media::media_get,
            media::media_control,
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
