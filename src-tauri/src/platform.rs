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

#[cfg(windows)]
const WIDGET_SUBCLASS_ID: usize = 0xD35C;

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
        GWL_EXSTYLE, STYLESTRUCT, WM_STYLECHANGING, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };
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

/// Desktop pinning, implemented in the desktop module (M6).
pub fn pin_to_desktop(_window: &tauri::WebviewWindow, _enabled: bool) {}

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
