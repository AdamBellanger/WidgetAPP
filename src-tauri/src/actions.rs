//! Runtime state transitions shared by the tray, the global shortcut and commands.

use crate::state::{self, AppState, Runtime};
use crate::{tray, wm};
use tauri::{AppHandle, Manager};

fn apply(app: &AppHandle, f: impl FnOnce(&mut Runtime)) {
    let Some(rt) = app.state::<AppState>().update_runtime(f) else {
        return;
    };
    wm::apply_visibility(app);
    tray::sync(app, rt);
    state::emit_runtime(app, rt);
}

pub fn set_edit_mode(app: &AppHandle, on: bool) {
    apply(app, |r| {
        r.edit_mode = on;
        if on {
            // Editing hidden widgets makes no sense.
            r.hidden = false;
        }
    });
}

pub fn toggle_edit_mode(app: &AppHandle) {
    let on = !app.state::<AppState>().runtime().edit_mode;
    set_edit_mode(app, on);
}

pub fn set_hidden(app: &AppHandle, hidden: bool) {
    apply(app, |r| {
        r.hidden = hidden;
        if hidden {
            r.edit_mode = false;
        }
    });
}

pub fn toggle_hidden(app: &AppHandle) {
    let hidden = !app.state::<AppState>().runtime().hidden;
    set_hidden(app, hidden);
}

pub fn set_suspended(app: &AppHandle, suspended: bool) {
    apply(app, |r| r.suspended = suspended);
}
