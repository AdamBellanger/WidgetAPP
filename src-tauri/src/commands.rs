//! Typed commands for configuration, instances and app-level actions.

use crate::config::{Config, GlobalSettings, Instance};
use crate::state::{self, AppState, Runtime};
use crate::{actions, store, wm};
use serde_json::{Map, Value};
use tauri::{AppHandle, Manager, State};

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> Config {
    state.config().clone()
}

#[tauri::command]
pub fn get_runtime(state: State<'_, AppState>) -> Runtime {
    state.runtime()
}

#[tauri::command]
pub fn set_edit_mode(app: AppHandle, enabled: bool) {
    actions::set_edit_mode(&app, enabled);
}

#[tauri::command]
pub fn set_hidden(app: AppHandle, hidden: bool) {
    actions::set_hidden(&app, hidden);
}

fn validate_size(w: f64, h: f64) -> CmdResult<()> {
    if !(40.0..=4000.0).contains(&w) || !(40.0..=4000.0).contains(&h) {
        return Err("invalid widget size".into());
    }
    Ok(())
}

fn validate_kind(kind: &str) -> CmdResult<()> {
    let ok = !kind.is_empty()
        && kind.len() <= 40
        && kind
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    ok.then_some(()).ok_or_else(|| "invalid widget type".into())
}

// Commands that create windows must be async: sync commands run on the main thread and
// creating a webview from there deadlocks on Windows.
#[tauri::command]
pub async fn add_instance(
    app: AppHandle,
    kind: String,
    w: f64,
    h: f64,
    settings: Option<Map<String, Value>>,
) -> CmdResult<Instance> {
    validate_kind(&kind)?;
    validate_size(w, h)?;
    let (monitor, slot, scale) = wm::new_slot(&app, w, h);
    let inst = Instance {
        id: state::new_id(),
        kind,
        monitor,
        x: slot.x,
        y: slot.y,
        w,
        h,
        scale,
        settings: settings.unwrap_or_default(),
    };
    insert_and_spawn(&app, inst.clone())?;
    Ok(inst)
}

fn insert_and_spawn(app: &AppHandle, inst: Instance) -> CmdResult<()> {
    let st = app.state::<AppState>();
    let global = {
        let mut cfg = st.config();
        cfg.instances.push(inst.clone());
        cfg.global.clone()
    };
    st.schedule_save();
    state::emit_config(app);
    wm::spawn_widget(app, &inst, &global).map_err(err)
}

#[tauri::command]
pub async fn duplicate_instance(app: AppHandle, id: String) -> CmdResult<Instance> {
    let src = {
        let st = app.state::<AppState>();
        let cfg = st.config();
        cfg.instances
            .iter()
            .find(|i| i.id == id)
            .cloned()
            .ok_or("unknown instance")?
    };
    let (monitor, slot, scale) = wm::new_slot(&app, src.w, src.h);
    let copy = Instance {
        id: state::new_id(),
        monitor,
        x: slot.x,
        y: slot.y,
        scale,
        ..src
    };
    insert_and_spawn(&app, copy.clone())?;
    Ok(copy)
}

#[tauri::command]
pub fn remove_instance(app: AppHandle, id: String) -> CmdResult<()> {
    let st = app.state::<AppState>();
    let removed = {
        let mut cfg = st.config();
        let before = cfg.instances.len();
        cfg.instances.retain(|i| i.id != id);
        cfg.instances.len() != before
    };
    if !removed {
        return Err("unknown instance".into());
    }
    store::remove_scope(&st, &id);
    st.schedule_save();
    state::emit_config(&app);
    if let Some(w) = app.get_webview_window(&wm::label_for(&id)) {
        w.destroy().map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn update_instance_settings(
    app: AppHandle,
    id: String,
    settings: Map<String, Value>,
) -> CmdResult<()> {
    let st = app.state::<AppState>();
    {
        let mut cfg = st.config();
        let inst = cfg
            .instances
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or("unknown instance")?;
        inst.settings = settings;
    }
    st.schedule_save();
    state::emit_config(&app);
    Ok(())
}

#[tauri::command]
pub fn update_global(app: AppHandle, global: GlobalSettings) -> CmdResult<()> {
    if global.grid_size == 0 || global.grid_size > 200 {
        return Err("invalid grid size".into());
    }
    let st = app.state::<AppState>();
    let before = {
        let mut cfg = st.config();
        std::mem::replace(&mut cfg.global, global.clone())
    };
    if before.autostart != global.autostart {
        crate::set_autostart(&app, global.autostart);
    }
    if before.experimental_acrylic != global.experimental_acrylic {
        wm::apply_acrylic(&app, global.experimental_acrylic);
    }
    if before.pin_to_desktop != global.pin_to_desktop {
        wm::apply_pin(&app, global.pin_to_desktop);
    }
    if before.game_mode && !global.game_mode {
        actions::set_suspended(&app, false);
    }
    st.schedule_save();
    state::emit_config(&app);
    Ok(())
}

#[tauri::command]
pub async fn open_manager(
    app: AppHandle,
    tab: Option<String>,
    focus: Option<String>,
) -> CmdResult<()> {
    wm::open_manager(&app, tab.as_deref(), focus.as_deref()).map_err(err)
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}
