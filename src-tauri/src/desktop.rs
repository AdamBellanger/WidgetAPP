//! Desktop integration, driven by one foreground WinEvent hook:
//! - keep widgets visible through "Show desktop" (Win+D);
//! - game mode: hide and suspend widgets while a fullscreen app is in the foreground.
//!
//! Widgets live at the bottom of the z-order. Win+D brings the shell's desktop window
//! (Progman / WorkerW) above every app window, which would cover them. A WinEvent hook watches
//! foreground changes: when the desktop becomes foreground with no app window left above it
//! (i.e. the desktop is really being shown), widgets are raised above it without activation;
//! as soon as another app takes the foreground they go back to the bottom.
//!
//! Owning the widgets by Progman was tried first and rejected: Windows then hands Progman's
//! activation to its last active owned window (a widget), which ends "Show desktop" and
//! breaks the second Win+D (see docs/DECISIONS.md).

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::AppHandle;

/// Whether widgets are currently raised above the shown desktop.
static RAISED: AtomicBool = AtomicBool::new(false);

/// Put widgets back at the bottom of the z-order if they were raised.
pub fn lower(app: &AppHandle) {
    if !RAISED.swap(false, Ordering::SeqCst) {
        return;
    }
    for w in crate::wm::widget_windows(app) {
        let win = w.clone();
        let _ = w.run_on_main_thread(move || {
            // tao re-applies HWND_BOTTOM when the flag is set again.
            let _ = win.set_always_on_bottom(true);
        });
    }
}

#[cfg(windows)]
pub fn start(app: &AppHandle) {
    win::start(app.clone());
}

#[cfg(not(windows))]
pub fn start(_app: &AppHandle) {}

#[cfg(windows)]
mod win {
    use super::RAISED;
    use crate::state::AppState;
    use std::sync::atomic::Ordering;
    use std::sync::OnceLock;
    use tauri::{AppHandle, Manager};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetClassNameW, GetForegroundWindow, GetMessageW, GetTopWindow, GetWindow,
        GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        IsZoomed, SetWindowPos, EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GW_HWNDNEXT, GW_OWNER,
        HWND_TOPMOST, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
        WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    };

    static APP: OnceLock<AppHandle> = OnceLock::new();

    pub fn start(app: AppHandle) {
        if APP.set(app).is_err() {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("desktop-watch".into())
            .spawn(|| {
                // SAFETY: the hook and the message loop live on this thread for the whole
                // process lifetime; the callback only touches thread-safe state.
                unsafe {
                    let hook = SetWinEventHook(
                        EVENT_SYSTEM_FOREGROUND,
                        EVENT_SYSTEM_FOREGROUND,
                        None,
                        Some(on_foreground),
                        0,
                        0,
                        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                    );
                    if hook.is_invalid() {
                        log::error!("desktop: SetWinEventHook failed, Win+D pinning disabled");
                        return;
                    }
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        DispatchMessageW(&msg);
                    }
                }
            });
        if let Err(e) = spawned {
            log::error!("desktop: cannot start watcher thread: {e}");
        }
    }

    unsafe extern "system" fn on_foreground(
        _hook: HWINEVENTHOOK,
        _event: u32,
        hwnd: HWND,
        id_object: i32,
        _id_child: i32,
        _thread: u32,
        _time: u32,
    ) {
        // OBJID_WINDOW == 0: the event is about the window itself.
        if id_object != 0 || hwnd.is_invalid() {
            return;
        }
        let Some(app) = APP.get() else { return };
        game_mode(app, hwnd);
        schedule_recheck();
        if is_desktop(hwnd) {
            let pin = app.state::<AppState>().config().global.pin_to_desktop;
            let covered = app_window_above(hwnd);
            log::debug!("desktop: foreground desktop, pin={pin} covered={covered}");
            if pin && !crate::wm::debug_topmost() {
                if covered {
                    recheck_covered(hwnd);
                } else {
                    raise(app);
                }
            }
        } else if RAISED.load(Ordering::SeqCst) {
            // Shell surfaces (taskbar, toasts, Start, flyouts) take the foreground without
            // ending "Show desktop": only a real app window sends widgets back down.
            if is_shell_surface(hwnd) {
                log::debug!("desktop: ignoring shell surface {}", class_of(hwnd));
            } else {
                log::debug!("desktop: {} took the foreground, lowering", class_of(hwnd));
                super::lower(app);
            }
        }
    }

    /// Suspend widgets while a fullscreen app owns the foreground (if game mode is on).
    fn game_mode(app: &AppHandle, hwnd: HWND) {
        let st = app.state::<AppState>();
        let enabled = st.config().global.game_mode;
        let fullscreen = enabled && is_fullscreen(hwnd);
        if fullscreen != st.runtime().suspended {
            log::info!(
                "game mode: {} ({})",
                if fullscreen {
                    "suspending widgets"
                } else {
                    "resuming widgets"
                },
                class_of(hwnd)
            );
            crate::actions::set_suspended(app, fullscreen);
        }
    }

    /// "Show desktop" lowers the other windows a moment after the desktop takes the
    /// foreground: a window that is not minimised (a borderless fullscreen game, for example)
    /// can still be above it when the event arrives. Look again shortly after.
    fn recheck_covered(desktop: HWND) {
        let raw = desktop.0 as isize;
        tauri::async_runtime::spawn(async move {
            for delay in [250u64, 750] {
                tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                let Some(app) = APP.get() else { return };
                let desktop = HWND(raw as *mut _);
                // SAFETY: plain query.
                if unsafe { GetForegroundWindow() } != desktop {
                    return;
                }
                if !app_window_above(desktop) {
                    log::debug!("desktop: no longer covered, raising");
                    raise(app);
                    return;
                }
            }
        });
    }

    /// Apps often switch to fullscreen just after taking the foreground (borderless resize,
    /// exclusive mode): look at the foreground window again a little later.
    fn schedule_recheck() {
        tauri::async_runtime::spawn(async {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let Some(app) = APP.get() else { return };
            // SAFETY: plain query; the handle is only used for read-only checks.
            let fg = unsafe { GetForegroundWindow() };
            let mut pid = 0u32;
            // SAFETY: as above.
            unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) };
            // SAFETY: as above.
            if !fg.is_invalid() && pid != unsafe { GetCurrentProcessId() } {
                game_mode(app, fg);
            }
        });
    }

    fn is_fullscreen(hwnd: HWND) -> bool {
        if hwnd.is_invalid() || is_desktop(hwnd) || is_shell_surface(hwnd) {
            return false;
        }
        // SAFETY: read-only queries on a window handle and its monitor.
        unsafe {
            // Exclusive D3D fullscreen and presentation mode are reported by the shell.
            if let Ok(state) = SHQueryUserNotificationState() {
                if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
                    return true;
                }
            }
            // Borderless fullscreen: a non-maximized window covering its whole monitor.
            if IsZoomed(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
                return false;
            }
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_err() {
                return false;
            }
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return false;
            }
            let m = mi.rcMonitor;
            r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
        }
    }

    fn is_shell_surface(hwnd: HWND) -> bool {
        // SAFETY: read-only style query.
        let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOPMOST.0) != 0 {
            return true;
        }
        matches!(
            class_of(hwnd).as_str(),
            "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "ApplicationManager_DesktopShellWindow"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
        )
    }

    fn class_of(hwnd: HWND) -> String {
        let mut buf = [0u16; 64];
        // SAFETY: buffer is valid for its length.
        let n = unsafe { GetClassNameW(hwnd, &mut buf) };
        String::from_utf16_lossy(&buf[..usize::try_from(n).unwrap_or(0)])
    }

    fn is_desktop(hwnd: HWND) -> bool {
        matches!(class_of(hwnd).as_str(), "Progman" | "WorkerW")
    }

    /// True when an app window (as Alt-Tab would list it) is visible above `desktop`:
    /// the user merely clicked the desktop, nothing was "shown".
    fn app_window_above(desktop: HWND) -> bool {
        // SAFETY: read-only queries on window handles; stale handles just fail.
        unsafe {
            let own = GetCurrentProcessId();
            let mut h = GetTopWindow(None).unwrap_or_default();
            let mut guard = 0;
            while !h.is_invalid() && h != desktop && guard < 4096 {
                guard += 1;
                if is_app_window(h, own) {
                    log::debug!(
                        "desktop: app window {:?} ({}) above the desktop",
                        h.0,
                        class_of(h)
                    );
                    return true;
                }
                h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
            }
            false
        }
    }

    /// # Safety
    /// `h` must be a window handle (may be stale).
    unsafe fn is_app_window(h: HWND, own_pid: u32) -> bool {
        unsafe {
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == own_pid {
                return false;
            }
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
                return false;
            }
            let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
            if owned && ex & WS_EX_APPWINDOW.0 == 0 {
                return false;
            }
            let mut cloaked = 0u32;
            let _ =
                DwmGetWindowAttribute(h, DWMWA_CLOAKED, std::ptr::from_mut(&mut cloaked).cast(), 4);
            if cloaked != 0 {
                return false;
            }
            let mut r = RECT::default();
            GetWindowRect(h, &mut r).is_ok() && r.right - r.left > 1 && r.bottom - r.top > 1
        }
    }

    fn raise(app: &AppHandle) {
        RAISED.store(true, Ordering::SeqCst);
        for w in crate::wm::widget_windows(app) {
            let win = w.clone();
            let _ = w.run_on_main_thread(move || {
                // Drop tao's bottom pin first, or it rewrites our z-order request. Topmost:
                // the shell keeps raising the desktop after it became foreground. Going back
                // to HWND_BOTTOM in `lower` clears the topmost state.
                let _ = win.set_always_on_bottom(false);
                if let Ok(hwnd) = win.hwnd() {
                    // SAFETY: z-order change on our own live window, without activation.
                    let _ = unsafe {
                        SetWindowPos(
                            hwnd,
                            Some(HWND_TOPMOST),
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                        )
                    };
                }
            });
        }
    }
}
