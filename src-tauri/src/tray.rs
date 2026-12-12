//! System tray icon and menu.

use crate::state::Runtime;
use crate::{actions, wm};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

pub struct TrayHandles {
    edit: CheckMenuItem<Wry>,
    hide: MenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let edit =
        CheckMenuItem::with_id(app, "edit", "Mode édition", true, false, Some("Ctrl+Alt+E"))?;
    let gallery = MenuItem::with_id(app, "gallery", "Galerie…", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Réglages…", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", "Tout masquer", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter DeskWidgets", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &edit,
            &gallery,
            &settings,
            &PredefinedMenuItem::separator(app)?,
            &hide,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("DeskWidgets")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "edit" => actions::toggle_edit_mode(app),
            "gallery" => log_err(wm::open_manager(app, Some("gallery"), None)),
            "settings" => log_err(wm::open_manager(app, Some("settings"), None)),
            "hide" => actions::toggle_hidden(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                log_err(wm::open_manager(tray.app_handle(), None, None));
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    app.manage(TrayHandles { edit, hide });
    Ok(())
}

/// Reflect runtime flags in the menu.
pub fn sync(app: &AppHandle, rt: Runtime) {
    if let Some(h) = app.try_state::<TrayHandles>() {
        let _ = h.edit.set_checked(rt.edit_mode);
        let _ = h.hide.set_text(if rt.hidden {
            "Tout afficher"
        } else {
            "Tout masquer"
        });
    }
}

fn log_err(r: tauri::Result<()>) {
    if let Err(e) = r {
        log::error!("tray action failed: {e}");
    }
}
