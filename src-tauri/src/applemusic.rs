//! Start Apple Music on demand and play an album, so the music widget can offer something to
//! listen to even when the player is closed.
//!
//! Apple Music for Windows has no playback API: links (`musics://music.apple.com/...`) only open
//! a page, and media keys do nothing while its queue is empty. We open the album page, then press
//! its "Play" button through UI Automation (the accessibility API, a supported way to drive an
//! app's UI), and finally minimise the window if we were the ones who opened it.

use serde::Deserialize;

/// Apple Music's packaged app id.
#[cfg(windows)]
const AUMID: &str = "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    #[serde(default)]
    pub collection_name: String,
    #[serde(default)]
    pub artist_name: String,
    #[serde(default)]
    pub collection_view_url: String,
}

#[derive(Debug, Deserialize)]
pub struct SearchResponse {
    #[serde(default)]
    pub results: Vec<SearchResult>,
}

fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Pick the catalogue album matching what Apple Music reported: exact album and artist first,
/// then the album name alone, then the first result. Only Apple Music page URLs are accepted.
pub fn pick_album<'a>(
    results: &'a [SearchResult],
    album: &str,
    artist: &str,
) -> Option<&'a SearchResult> {
    let valid: Vec<&SearchResult> = results
        .iter()
        .filter(|r| {
            r.collection_view_url
                .starts_with("https://music.apple.com/")
        })
        .collect();
    let (album, artist) = (norm(album), norm(artist));
    valid
        .iter()
        .find(|r| norm(&r.collection_name) == album && norm(&r.artist_name) == artist)
        .or_else(|| valid.iter().find(|r| norm(&r.collection_name) == album))
        .or_else(|| valid.first())
        .copied()
}

/// `https://music.apple.com/...` -> `musics://music.apple.com/...` (opens in the app, not the
/// browser). The query string is dropped: explorer ignores links that carry one. Anything that
/// is not a plain Apple Music path is refused.
pub fn app_link(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://music.apple.com/")?;
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let plain = !path.is_empty()
        && path
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '/' | '-' | '_' | '.' | '%'));
    plain.then(|| format!("musics://music.apple.com/{path}"))
}

/// Two-letter store country for the catalogue search, from the Windows region.
pub fn store_country() -> String {
    #[cfg(windows)]
    {
        if let Ok(region) =
            windows::System::UserProfile::GlobalizationPreferences::HomeGeographicRegion()
        {
            let r = region.to_string_lossy().to_lowercase();
            if r.len() == 2 && r.chars().all(|c| c.is_ascii_alphabetic()) {
                return r;
            }
        }
    }
    "us".into()
}

/// Launch Apple Music without playing anything.
#[cfg(windows)]
pub fn open_app() -> Result<(), String> {
    win::shell_open(&format!("shell:AppsFolder\\{AUMID}"))
}

#[cfg(not(windows))]
pub fn open_app() -> Result<(), String> {
    Err("Apple Music n'est disponible que sous Windows".into())
}

/// Open `link` (an app link from [`app_link`]) in Apple Music and press Play on the page whose
/// title is `page_title`, until `started` reports that the album is playing. Blocking: run it
/// off the async runtime.
#[cfg(windows)]
pub fn open_and_play(
    link: &str,
    page_title: &str,
    minimize: bool,
    started: &dyn Fn() -> bool,
) -> Result<(), String> {
    win::open_and_play(link, page_title, minimize, started)
}

#[cfg(not(windows))]
pub fn open_and_play(
    _link: &str,
    _page_title: &str,
    _minimize: bool,
    _started: &dyn Fn() -> bool,
) -> Result<(), String> {
    Err("Apple Music n'est disponible que sous Windows".into())
}

#[cfg(windows)]
mod win {
    use std::time::{Duration, Instant};
    use windows::core::{w, BOOL, BSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CLASSES_ROOT, KEY_READ,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, TreeScope_Descendants,
        UIA_AutomationIdPropertyId, UIA_InvokePatternId, UIA_NamePropertyId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        ShowWindow, SW_MINIMIZE,
    };

    const PLAY_BUTTON: &str = "PlayButtonElement";
    const WINDOW_CLASS: &str = "WinUIDesktopWin32WindowClass";
    /// How long Apple Music gets to start, load the page and start playing.
    const TIMEOUT: Duration = Duration::from_secs(40);
    /// How long playback gets to start after pressing Play before we press again.
    const PLAY_CHECK: Duration = Duration::from_secs(4);
    /// After this, press Play even if the page title was not found (it may be worded differently).
    const TITLE_GRACE: Duration = Duration::from_secs(10);

    /// Hand `target` (a `musics:` link or a `shell:AppsFolder` path) to the Windows shell.
    ///
    /// Goes through explorer.exe rather than ShellExecute: Windows refuses to start a packaged
    /// app such as Apple Music from an elevated process, and explorer launches it as the user.
    pub fn shell_open(target: &str) -> Result<(), String> {
        if !protocol_registered() {
            return Err("Apple Music n'est pas installé".into());
        }
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        std::process::Command::new(std::path::Path::new(&root).join("explorer.exe"))
            .arg(target)
            .spawn()
            .map(drop)
            .map_err(|e| format!("Apple Music n'a pas pu être ouvert : {e}"))
    }

    /// Apple Music registers the `musics:` protocol when it is installed.
    fn protocol_registered() -> bool {
        let mut key = HKEY::default();
        unsafe {
            let ok =
                RegOpenKeyExW(HKEY_CLASSES_ROOT, w!("musics"), None, KEY_READ, &mut key).is_ok();
            if ok {
                let _ = RegCloseKey(key);
            }
            ok
        }
    }

    fn is_apple_music(hwnd: HWND) -> bool {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return false;
            }
            let mut class = [0u16; 64];
            let n = GetClassNameW(hwnd, &mut class) as usize;
            if String::from_utf16_lossy(&class[..n]) != WINDOW_CLASS {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(process);
            ok && String::from_utf16_lossy(&buf[..len as usize])
                .to_lowercase()
                .ends_with("\\applemusic.exe")
        }
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let found = &mut *(lparam.0 as *mut Option<HWND>);
        if is_apple_music(hwnd) {
            *found = Some(hwnd);
            return false.into();
        }
        true.into()
    }

    fn find_window() -> Option<HWND> {
        let mut found: Option<HWND> = None;
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut found as *mut _ as isize));
        }
        found
    }

    struct Com;
    impl Com {
        fn init() -> Result<Self, String> {
            // UI Automation client calls need COM on this thread.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }
                .ok()
                .map_err(|e| e.message())?;
            Ok(Com)
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    /// Press the page's Play button if it is ready. `Ok(true)` once pressed.
    fn try_play(
        uia: &IUIAutomation,
        hwnd: HWND,
        page_title: &str,
        force: bool,
    ) -> windows::core::Result<bool> {
        unsafe {
            let root = uia.ElementFromHandle(hwnd)?;
            if !force && !page_title.is_empty() {
                let title = uia.CreatePropertyCondition(
                    UIA_NamePropertyId,
                    &VARIANT::from(BSTR::from(page_title)),
                )?;
                if root.FindFirst(TreeScope_Descendants, &title).is_err() {
                    return Ok(false);
                }
            }
            let cond = uia.CreatePropertyCondition(
                UIA_AutomationIdPropertyId,
                &VARIANT::from(BSTR::from(PLAY_BUTTON)),
            )?;
            let Ok(button) = root.FindFirst(TreeScope_Descendants, &cond) else {
                return Ok(false);
            };
            let invoke: IUIAutomationInvokePattern =
                button.GetCurrentPatternAs(UIA_InvokePatternId)?;
            invoke.Invoke()?;
            Ok(true)
        }
    }

    pub fn open_and_play(
        link: &str,
        page_title: &str,
        minimize: bool,
        started: &dyn Fn() -> bool,
    ) -> Result<(), String> {
        // Minimise afterwards only if the window was not already in use on screen.
        let before = find_window();
        let hide_after = minimize && before.is_none_or(|h| unsafe { IsIconic(h).as_bool() });

        let _com = Com::init()?;
        shell_open(link)?;

        let uia: IUIAutomation =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
                .map_err(|e| e.message())?;
        let start = Instant::now();
        // Opening a link in an already running Apple Music leaves the previous page in place for
        // a moment: give the new page time to replace it before looking at it.
        std::thread::sleep(Duration::from_millis(800));
        while start.elapsed() < TIMEOUT {
            if let Some(hwnd) = find_window() {
                let force = start.elapsed() > TITLE_GRACE;
                if let Ok(true) = try_play(&uia, hwnd, page_title, force) {
                    // Right after launch Apple Music is still signing in and ignores the button:
                    // check that playback really started, otherwise press again.
                    let pressed = Instant::now();
                    while pressed.elapsed() < PLAY_CHECK {
                        if started() {
                            if hide_after {
                                unsafe {
                                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                                }
                            }
                            return Ok(());
                        }
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    continue;
                }
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        Err("Apple Music n'a pas pu lancer la lecture".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(album: &str, artist: &str, url: &str) -> SearchResult {
        SearchResult {
            collection_name: album.into(),
            artist_name: artist.into(),
            collection_view_url: url.into(),
        }
    }

    #[test]
    fn picks_matching_album() {
        let results = vec![
            r(
                "Best Of (Live)",
                "Téléphone",
                "https://music.apple.com/fr/album/a/1",
            ),
            r("best of", "Other", "https://music.apple.com/fr/album/b/2"),
            r(
                "Best Of",
                "Téléphone",
                "https://music.apple.com/fr/album/c/3",
            ),
        ];
        let pick =
            |a: &str, b: &str| pick_album(&results, a, b).map(|r| r.collection_view_url.as_str());
        assert_eq!(
            pick("Best Of", "téléphone"),
            Some("https://music.apple.com/fr/album/c/3")
        );
        assert_eq!(
            pick("Best of", "Nobody"),
            Some("https://music.apple.com/fr/album/b/2")
        );
        assert_eq!(
            pick("Unknown", "Nobody"),
            Some("https://music.apple.com/fr/album/a/1")
        );
        assert!(pick_album(&[], "x", "y").is_none());
        // Never follow a URL that is not an Apple Music page.
        let evil = vec![r("Best Of", "Téléphone", "https://example.com/x")];
        assert!(pick_album(&evil, "Best Of", "Téléphone").is_none());
    }

    #[test]
    fn builds_app_links() {
        assert_eq!(
            app_link("https://music.apple.com/fr/album/best-of/695544290?uo=4").as_deref(),
            Some("musics://music.apple.com/fr/album/best-of/695544290")
        );
        assert_eq!(
            app_link("https://music.apple.com/fr/album/caf%C3%A9-%C3%A9t%C3%A9/12#x").as_deref(),
            Some("musics://music.apple.com/fr/album/caf%C3%A9-%C3%A9t%C3%A9/12")
        );
        // Nothing that could be read as an extra command-line argument.
        assert_eq!(app_link("https://music.apple.com/a b"), None);
        assert_eq!(app_link("https://music.apple.com/a\"x"), None);
        assert_eq!(app_link("https://music.apple.com/"), None);
        assert_eq!(app_link("https://evil.example/music.apple.com/"), None);
        assert_eq!(app_link("musics://music.apple.com/x"), None);
    }
}
