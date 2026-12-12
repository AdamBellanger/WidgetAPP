//! Window manager: one transparent window per widget instance plus the manager window.

use crate::config::{GlobalSettings, Instance};
use crate::layout::{self, MonitorGeom, Rect};
use crate::platform;
use crate::state::{self, AppState};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Window, WindowEvent,
};

pub const MANAGER: &str = "manager";
const WIDGET_PREFIX: &str = "w-";
/// Quiet time after the last move/resize event before snapping and saving.
const SETTLE: Duration = Duration::from_millis(350);

pub fn label_for(id: &str) -> String {
    format!("{WIDGET_PREFIX}{id}")
}

pub fn instance_id(label: &str) -> Option<&str> {
    label.strip_prefix(WIDGET_PREFIX)
}

/// Debug aid for screenshots: keep widgets above other windows instead of below.
fn debug_topmost() -> bool {
    cfg!(debug_assertions) && std::env::var_os("DESKWIDGETS_DEBUG_TOPMOST").is_some()
}

pub fn monitors(app: &AppHandle) -> Vec<MonitorGeom> {
    app.available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let p = m.position();
            let s = m.size();
            let wa = m.work_area();
            MonitorGeom {
                name: m.name().cloned().unwrap_or_default(),
                bounds: Rect::new(p.x as f64, p.y as f64, s.width as f64, s.height as f64),
                work: Rect::new(
                    wa.position.x as f64,
                    wa.position.y as f64,
                    wa.size.width as f64,
                    wa.size.height as f64,
                ),
                scale: m.scale_factor(),
            }
        })
        .collect()
}

fn primary_name(app: &AppHandle) -> Option<String> {
    app.primary_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned())
}

/// The saved monitor if it is still connected, else the primary one, else any.
pub fn resolve_monitor<'a>(
    app: &AppHandle,
    mons: &'a [MonitorGeom],
    name: Option<&str>,
) -> Option<&'a MonitorGeom> {
    name.and_then(|n| mons.iter().find(|m| m.name == n))
        .or_else(|| {
            let p = primary_name(app)?;
            mons.iter().find(|m| m.name == p)
        })
        .or(mons.first())
}

/// Debug aid for automated UI tests: expose the WebView2 DevTools protocol on port 9222.
/// Every window must get the same arguments, otherwise WebView2 refuses to share the environment.
fn with_debug_args<R: tauri::Runtime, M: Manager<R>>(
    b: WebviewWindowBuilder<'_, R, M>,
) -> WebviewWindowBuilder<'_, R, M> {
    if cfg!(debug_assertions) && std::env::var_os("DESKWIDGETS_DEBUG_CDP").is_some() {
        b.additional_browser_args(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port=9222",
        )
    } else {
        b
    }
}

fn acrylic() -> tauri::utils::config::WindowEffectsConfig {
    use tauri::window::{Effect, EffectsBuilder};
    EffectsBuilder::new().effect(Effect::Acrylic).build()
}

pub fn spawn_widget(
    app: &AppHandle,
    inst: &Instance,
    global: &GlobalSettings,
) -> tauri::Result<()> {
    let label = label_for(&inst.id);
    if app.get_webview_window(&label).is_some() {
        return Ok(());
    }
    let url = WebviewUrl::App(format!("index.html?instance={}", inst.id).into());
    let topmost = debug_topmost();
    let mut builder = with_debug_args(WebviewWindowBuilder::new(app, &label, url))
        .title("DeskWidgets")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_bottom(!topmost)
        .always_on_top(topmost)
        .resizable(true)
        .maximizable(false)
        .minimizable(false)
        .focused(false)
        .visible(false);
    if global.experimental_acrylic {
        builder = builder.effects(acrylic());
    }
    let win = builder.build()?;
    platform::style_widget_window(&win);
    place(app, &win, inst);
    if global.pin_to_desktop {
        platform::pin_to_desktop(&win, true);
    }
    if app.state::<AppState>().runtime().widgets_visible() {
        win.show()?;
    }
    Ok(())
}

/// Move/resize a window to the instance's saved geometry (with monitor fallback).
pub fn place(app: &AppHandle, win: &WebviewWindow, inst: &Instance) {
    let mons = monitors(app);
    let Some(mon) = resolve_monitor(app, &mons, inst.monitor.as_deref()) else {
        return;
    };
    let phys = layout::to_physical(Rect::new(inst.x, inst.y, inst.w, inst.h), mon);
    // Position first: crossing into a monitor with another DPI rescales the window,
    // then the size is set in the target monitor's physical pixels.
    let _ = win.set_position(PhysicalPosition::new(phys.x as i32, phys.y as i32));
    let _ = win.set_size(PhysicalSize::new(phys.w as u32, phys.h as u32));
}

/// Create missing widget windows and close windows whose instance was removed.
pub fn sync_windows(app: &AppHandle) {
    let (instances, global) = {
        let st = app.state::<AppState>();
        let cfg = st.config();
        (cfg.instances.clone(), cfg.global.clone())
    };
    for inst in &instances {
        if let Err(e) = spawn_widget(app, inst, &global) {
            log::error!("cannot create widget window {}: {e}", inst.id);
        }
    }
    for (label, win) in app.webview_windows() {
        if let Some(id) = instance_id(&label) {
            if !instances.iter().any(|i| i.id == id) {
                let _ = win.destroy();
            }
        }
    }
}

pub fn widget_windows(app: &AppHandle) -> Vec<WebviewWindow> {
    app.webview_windows()
        .into_iter()
        .filter(|(l, _)| instance_id(l).is_some())
        .map(|(_, w)| w)
        .collect()
}

pub fn apply_visibility(app: &AppHandle) {
    let visible = app.state::<AppState>().runtime().widgets_visible();
    for w in widget_windows(app) {
        let _ = if visible { w.show() } else { w.hide() };
    }
}

pub fn apply_acrylic(app: &AppHandle, enabled: bool) {
    for w in widget_windows(app) {
        let _ = w.set_effects(enabled.then(acrylic));
    }
}

pub fn apply_pin(app: &AppHandle, enabled: bool) {
    for w in widget_windows(app) {
        platform::pin_to_desktop(&w, enabled);
    }
}

pub fn open_manager(app: &AppHandle, tab: Option<&str>, focus: Option<&str>) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window(MANAGER) {
        let _ = app.emit_to(
            MANAGER,
            "manager://navigate",
            json!({ "tab": tab, "focus": focus }),
        );
        let _ = w.unminimize();
        w.show()?;
        w.set_focus()?;
        return Ok(());
    }
    let mut url = String::from("index.html?view=manager");
    if let Some(t) = tab {
        url.push_str(&format!("&tab={t}"));
    }
    if let Some(f) = focus {
        url.push_str(&format!("&focus={f}"));
    }
    with_debug_args(WebviewWindowBuilder::new(
        app,
        MANAGER,
        WebviewUrl::App(url.into()),
    ))
    .title("DeskWidgets")
    .inner_size(1000.0, 700.0)
    .min_inner_size(780.0, 520.0)
    .center()
    .build()?;
    Ok(())
}

/// Monitor-relative slot for a new widget, on the monitor showing the manager (or primary).
pub fn new_slot(app: &AppHandle, w: f64, h: f64) -> (Option<String>, Rect, f64) {
    let mons = monitors(app);
    let near = app
        .get_webview_window(MANAGER)
        .and_then(|m| m.outer_position().ok())
        .and_then(|p| layout::pick_monitor(&mons, p.x as f64 + 50.0, p.y as f64 + 50.0))
        .and_then(|i| mons.get(i));
    let Some(mon) = near.or_else(|| resolve_monitor(app, &mons, None)) else {
        return (None, Rect::new(40.0, 40.0, w, h), 1.0);
    };
    let st = app.state::<AppState>();
    let cfg = st.config();
    let taken: Vec<Rect> = cfg
        .instances
        .iter()
        .filter(|i| {
            resolve_monitor(app, &mons, i.monitor.as_deref()).map(|m| &m.name) == Some(&mon.name)
        })
        .map(|i| Rect::new(i.x, i.y, i.w, i.h))
        .collect();
    let slot = layout::find_free_slot(mon, &taken, w, h, cfg.global.grid_size as f64);
    (Some(mon.name.clone()), slot, mon.scale)
}

/// Per-window generation counters used to debounce move/resize bursts.
#[derive(Default)]
pub struct GeometryTracker {
    gens: Mutex<HashMap<String, u64>>,
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if !matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
        return;
    }
    let Some(id) = instance_id(window.label()) else {
        return;
    };
    let app = window.app_handle().clone();
    // Geometry only changes on purpose in edit mode; other moves (DPI or display changes)
    // must not overwrite the saved layout.
    if !app.state::<AppState>().runtime().edit_mode {
        return;
    }
    let id = id.to_string();
    let gen = {
        let tracker = app.state::<GeometryTracker>();
        let mut gens = tracker.gens.lock().unwrap_or_else(|e| e.into_inner());
        let g = gens.entry(id.clone()).or_default();
        *g += 1;
        *g
    };
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SETTLE).await;
        let current = {
            let tracker = app.state::<GeometryTracker>();
            let gens = tracker.gens.lock().unwrap_or_else(|e| e.into_inner());
            gens.get(&id).copied()
        };
        if current == Some(gen) {
            settle(&app, &id);
        }
    });
}

/// Snap the window to the grid of the monitor it now sits on and persist its geometry.
fn settle(app: &AppHandle, id: &str) {
    let Some(win) = app.get_webview_window(&label_for(id)) else {
        return;
    };
    let (Ok(pos), Ok(size)) = (win.outer_position(), win.outer_size()) else {
        return;
    };
    let phys = Rect::new(
        pos.x as f64,
        pos.y as f64,
        size.width as f64,
        size.height as f64,
    );
    let mons = monitors(app);
    log::debug!("settle {id}: window {phys:?}, monitors {mons:?}");
    let (cx, cy) = phys.center();
    let Some(mon) = layout::pick_monitor(&mons, cx, cy).and_then(|i| mons.get(i)) else {
        return;
    };
    let st = app.state::<AppState>();
    let grid = st.config().global.grid_size as f64;
    let target = layout::to_physical(layout::snap_rect(layout::to_relative(phys, mon), grid), mon);
    if (target.x - phys.x).abs() >= 1.0 || (target.y - phys.y).abs() >= 1.0 {
        let _ = win.set_position(PhysicalPosition::new(target.x as i32, target.y as i32));
    }
    if (target.w - phys.w).abs() >= 1.0 || (target.h - phys.h).abs() >= 1.0 {
        let _ = win.set_size(PhysicalSize::new(target.w as u32, target.h as u32));
    }
    let rel = layout::to_relative(target, mon);
    let changed = {
        let mut cfg = st.config();
        match cfg.instances.iter_mut().find(|i| i.id == id) {
            Some(inst) => {
                let same = inst.monitor.as_deref() == Some(mon.name.as_str())
                    && (inst.x - rel.x).abs() < 0.5
                    && (inst.y - rel.y).abs() < 0.5
                    && (inst.w - rel.w).abs() < 0.5
                    && (inst.h - rel.h).abs() < 0.5;
                if !same {
                    inst.monitor = Some(mon.name.clone());
                    inst.x = rel.x;
                    inst.y = rel.y;
                    inst.w = rel.w;
                    inst.h = rel.h;
                    inst.scale = mon.scale;
                }
                !same
            }
            None => false,
        }
    };
    if changed {
        st.schedule_save();
        state::emit_config(app);
    }
}
