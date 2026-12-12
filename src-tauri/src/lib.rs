mod platform;

use tauri::{WebviewUrl, WebviewWindowBuilder};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let topmost = cfg!(debug_assertions) && std::env::var_os("DESKWIDGETS_DEBUG_TOPMOST").is_some();
            let win = WebviewWindowBuilder::new(app, "w-test", WebviewUrl::App("index.html?instance=test".into()))
                .title("DeskWidgets test")
                .inner_size(320.0, 200.0)
                .position(200.0, 200.0)
                .transparent(true)
                .decorations(false)
                .skip_taskbar(true)
                .always_on_bottom(!topmost)
                .always_on_top(topmost)
                .shadow(false)
                .resizable(false)
                .visible(false)
                .build()?;
            platform::style_widget_window(&win);
            win.show()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
