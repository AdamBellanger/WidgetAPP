//! Thin Win32 helpers for widget windows.

/// Make a widget window behave like a desktop accessory:
/// hidden from Alt-Tab and the taskbar, no DWM rounded corners, no DWM border.
/// Runs on the main thread: subclassing only works from the thread that owns the window.
#[cfg(windows)]
pub fn style_widget_window(window: &tauri::WebviewWindow) {
    let w = window.clone();
    let _ = window.run_on_main_thread(move || style_on_owner_thread(&w));
}

#[cfg(windows)]
fn style_on_owner_thread(window: &tauri::WebviewWindow) {
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND,
    };
    use windows::Win32::UI::Shell::SetWindowSubclass;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };
    let Ok(hwnd) = window.hwnd() else { return };
    // SAFETY: hwnd is a live window owned by this process; all calls are plain Win32 setters.
    unsafe {
        // tao recomputes extended styles on show/resize and would bring WS_EX_APPWINDOW back
        // (making the widget appear in Alt-Tab): pin the bits we care about in a subclass.
        let _ = SetWindowSubclass(hwnd, Some(widget_subclass_proc), WIDGET_SUBCLASS_ID, 0);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new = (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new);
        let pref = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            std::ptr::from_ref(&pref).cast(),
            std::mem::size_of_val(&pref) as u32,
        );
        // DWMWA_COLOR_NONE: no 1px accent border on Windows 11.
        let none: u32 = 0xFFFF_FFFE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            std::ptr::from_ref(&none).cast(),
            4,
        );
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Turn the real translucent glass (blurred backdrop) on or off for a widget window.
#[cfg(windows)]
pub fn set_glass(window: &tauri::WebviewWindow, enabled: bool) {
    let w = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(hwnd) = w.hwnd() else { return };
        let res = if enabled {
            backdrop::attach(hwnd)
        } else {
            backdrop::detach(hwnd);
            Ok(())
        };
        if let Err(e) = res {
            log::warn!("glass backdrop unavailable: {e}");
        }
    });
}

#[cfg(not(windows))]
pub fn set_glass(_window: &tauri::WebviewWindow, _enabled: bool) {}

/// Real acrylic behind a widget: a Windows.UI.Composition visual painted with the host
/// backdrop brush (the blurred content behind the window, as WinUI acrylic uses), clipped to
/// an anti-aliased rounded rectangle matching the CSS radius and placed below the WebView.
/// DWM "system backdrops" fill the whole window rectangle, so they cannot give round corners.
#[cfg(windows)]
mod backdrop {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use windows::core::{Interface, Result};
    use windows::System::DispatcherQueueController;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH};
    use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE,
        DQTYPE_THREAD_CURRENT,
    };
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    use windows::UI::Composition::Desktop::DesktopWindowTarget;
    use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor};
    use windows_numerics::Vector2;

    /// CSS `--radius` of the glass surface, in logical pixels.
    const RADIUS: f32 = 22.0;

    struct Glass {
        _target: DesktopWindowTarget,
        geometry: CompositionRoundedRectangleGeometry,
    }

    struct Ui {
        _queue: DispatcherQueueController,
        compositor: Compositor,
        windows: HashMap<isize, Glass>,
    }

    thread_local! {
        // Composition objects are bound to the UI thread that created them.
        static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
    }

    fn ui_init() -> Result<Ui> {
        let options = DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        // SAFETY: called on the UI thread, which runs a message loop.
        let queue = unsafe { CreateDispatcherQueueController(options)? };
        Ok(Ui {
            _queue: queue,
            compositor: Compositor::new()?,
            windows: HashMap::new(),
        })
    }

    pub fn attach(hwnd: HWND) -> Result<()> {
        UI.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_none() {
                *slot = Some(ui_init()?);
            }
            let Some(ui) = slot.as_mut() else {
                return Ok(());
            };
            if ui.windows.contains_key(&(hwnd.0 as isize)) {
                return Ok(());
            }
            let on: i32 = 1;
            // SAFETY: valid hwnd, attribute takes a BOOL.
            unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_HOSTBACKDROPBRUSH,
                    std::ptr::from_ref(&on).cast(),
                    4,
                )?;
            }
            let c = &ui.compositor;
            let interop: ICompositorDesktopInterop = c.cast()?;
            // SAFETY: hwnd is a live top-level window of this thread.
            let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
            let visual = c.CreateSpriteVisual()?;
            visual.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            visual.SetBrush(&c.CreateHostBackdropBrush()?)?;
            let geometry = c.CreateRoundedRectangleGeometry()?;
            visual.SetClip(&c.CreateGeometricClipWithGeometry(&geometry)?)?;
            target.SetRoot(&visual)?;
            let glass = Glass {
                _target: target,
                geometry,
            };
            fit(hwnd, &glass)?;
            ui.windows.insert(hwnd.0 as isize, glass);
            Ok(())
        })
    }

    pub fn detach(hwnd: HWND) {
        UI.with(|cell| {
            if let Some(ui) = cell.borrow_mut().as_mut() {
                ui.windows.remove(&(hwnd.0 as isize));
            }
        });
    }

    /// Keep the rounded clip in step with the window size and DPI (called on WM_SIZE).
    pub fn resized(hwnd: HWND) {
        UI.with(|cell| {
            if let Some(ui) = cell.borrow().as_ref() {
                if let Some(g) = ui.windows.get(&(hwnd.0 as isize)) {
                    let _ = fit(hwnd, g);
                }
            }
        });
    }

    fn fit(hwnd: HWND, g: &Glass) -> Result<()> {
        let mut r = RECT::default();
        // SAFETY: plain queries on a live window.
        let dpi = unsafe {
            GetClientRect(hwnd, &mut r)?;
            GetDpiForWindow(hwnd)
        };
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let radius = RADIUS * scale;
        g.geometry.SetSize(Vector2 {
            X: (r.right - r.left) as f32,
            Y: (r.bottom - r.top) as f32,
        })?;
        g.geometry.SetCornerRadius(Vector2 {
            X: radius,
            Y: radius,
        })
    }
}

#[cfg(windows)]
const WIDGET_SUBCLASS_ID: usize = 0xD35C;

type MoveEndHandler = Box<dyn Fn(isize) + Send + Sync>;
static MOVE_END: std::sync::OnceLock<MoveEndHandler> = std::sync::OnceLock::new();

/// Register the callback run when the user ends a move/resize loop on a widget window.
pub fn on_move_end(f: impl Fn(isize) + Send + Sync + 'static) {
    let _ = MOVE_END.set(Box::new(f));
}

#[cfg(windows)]
unsafe extern "system" fn widget_subclass_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _id: usize,
    _data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, STYLESTRUCT, WM_DPICHANGED, WM_EXITSIZEMOVE, WM_SIZE, WM_STYLECHANGING,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };
    if msg == WM_EXITSIZEMOVE {
        if let Some(f) = MOVE_END.get() {
            f(hwnd.0 as isize);
        }
    }
    if msg == WM_SIZE || msg == WM_DPICHANGED {
        backdrop::resized(hwnd);
    }
    if msg == WM_STYLECHANGING && wparam.0 as i32 == GWL_EXSTYLE.0 {
        // SAFETY: for WM_STYLECHANGING, lparam points to a writable STYLESTRUCT.
        let st = unsafe { &mut *(lparam.0 as *mut STYLESTRUCT) };
        st.styleNew = (st.styleNew | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0;
    }
    // SAFETY: forwarding the message unchanged to the next window procedure.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

#[cfg(not(windows))]
pub fn style_widget_window(_window: &tauri::WebviewWindow) {}

/// AppUserModelId used for toasts; equals the bundle identifier.
pub const AUMID: &str = "com.deskwidgets.app";

/// Register our AUMID for the current user so an unpackaged app can raise toasts with
/// actions (HKCU\Software\Classes\AppUserModelId\<AUMID>: DisplayName + IconUri).
#[cfg(windows)]
pub fn register_aumid(icon: &std::path::Path) -> windows::core::Result<()> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    fn wide(s: &str) -> Vec<u8> {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect()
    }
    let subkey = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{AUMID}"));
    let mut key = HKEY::default();
    // SAFETY: plain registry calls on a key we create and close here.
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &subkey,
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let name = RegSetValueExW(
            key,
            &HSTRING::from("DisplayName"),
            None,
            REG_SZ,
            Some(&wide("DeskWidgets")),
        );
        let icon = RegSetValueExW(
            key,
            &HSTRING::from("IconUri"),
            None,
            REG_SZ,
            Some(&wide(&icon.to_string_lossy())),
        );
        let _ = RegCloseKey(key);
        name.ok()?;
        icon.ok()
    }
}
