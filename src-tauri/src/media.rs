//! "Now playing" through Windows System Media Transport Controls (SMTC).
//!
//! Event driven: we subscribe to session changes and to the current session's media,
//! playback and timeline events, and push `media://changed` to the webviews. Nothing polls.

use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

pub const EV_MEDIA: &str = "media://changed";

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    /// A media session exists.
    pub available: bool,
    /// AppUserModelId of the player (e.g. "Spotify.exe").
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Artwork as a data: URL (allowed by the CSP's img-src).
    pub artwork: Option<String>,
    pub playing: bool,
    pub can_play_pause: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub position_ms: i64,
    pub duration_ms: i64,
    /// Unix ms at which `position_ms` was measured, to extrapolate progress client-side.
    pub updated_at_ms: i64,
}

/// Apple Music reports "Artist — Album" as the artist and no album: split it.
pub fn split_artist_album(artist: String, album: String) -> (String, String) {
    if album.is_empty() {
        if let Some((a, b)) = artist.split_once(" \u{2014} ") {
            return (a.trim().to_string(), b.trim().to_string());
        }
    }
    (artist, album)
}

/// WinRT DateTime ticks (100 ns since 1601-01-01) -> Unix milliseconds.
pub fn winrt_to_unix_ms(ticks: i64) -> i64 {
    const EPOCH_DIFF_TICKS: i64 = 116_444_736_000_000_000;
    (ticks - EPOCH_DIFF_TICKS) / 10_000
}

/// WinRT TimeSpan ticks (100 ns) -> milliseconds.
pub fn ticks_to_ms(ticks: i64) -> i64 {
    ticks / 10_000
}

#[derive(Default)]
pub struct MediaService {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    #[cfg(windows)]
    manager: Option<win::SessionManager>,
    #[cfg(windows)]
    session: Option<(win::Session, [i64; 3])>,
    state: MediaState,
    /// (title|artist|album) whose artwork is in `state.artwork`.
    art_key: String,
}

impl MediaService {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn state(&self) -> MediaState {
        self.lock().state.clone()
    }
}

#[tauri::command]
pub fn media_get(service: tauri::State<'_, MediaService>) -> MediaState {
    service.state()
}

#[tauri::command]
pub async fn media_control(app: AppHandle, action: String) -> Result<bool, String> {
    if !matches!(action.as_str(), "toggle" | "next" | "previous") {
        return Err("unknown action".into());
    }
    tauri::async_runtime::spawn_blocking(move || control(&app, &action))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(windows)]
fn control(app: &AppHandle, action: &str) -> Result<bool, String> {
    let session = {
        let svc = app.state::<MediaService>();
        let g = svc.lock();
        g.session.as_ref().map(|(s, _)| s.clone())
    };
    let Some(s) = session else {
        return Ok(false);
    };
    let op = match action {
        "toggle" => s.TryTogglePlayPauseAsync(),
        "next" => s.TrySkipNextAsync(),
        _ => s.TrySkipPreviousAsync(),
    };
    op.and_then(|o| o.join()).map_err(|e| e.message())
}

#[cfg(not(windows))]
fn control(_app: &AppHandle, _action: &str) -> Result<bool, String> {
    Ok(false)
}

/// Start listening on a background thread (the WinRT manager request blocks).
pub fn start(app: AppHandle) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        if let Err(e) = win::init(&app) {
            log::warn!("media controls unavailable: {e}");
        }
    });
    #[cfg(not(windows))]
    let _ = app;
}

fn publish(app: &AppHandle, next: MediaState) {
    let changed = {
        let svc = app.state::<MediaService>();
        let mut g = svc.lock();
        let changed = g.state != next;
        g.state = next.clone();
        changed
    };
    if changed {
        let _ = app.emit(EV_MEDIA, next);
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use base64::Engine;
    use windows::Foundation::TypedEventHandler;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Storage::Streams::DataReader;

    pub type SessionManager = GlobalSystemMediaTransportControlsSessionManager;
    pub type Session = GlobalSystemMediaTransportControlsSession;

    const MAX_ART_BYTES: u64 = 3 * 1024 * 1024;

    pub fn init(app: &AppHandle) -> windows::core::Result<()> {
        let manager = SessionManager::RequestAsync()?.join()?;
        let handle = app.clone();
        manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            rebind(&handle);
            Ok(())
        }))?;
        app.state::<MediaService>().lock().manager = Some(manager);
        rebind(app);
        Ok(())
    }

    /// Follow the current session: drop the old subscriptions, subscribe to the new one.
    fn rebind(app: &AppHandle) {
        let svc = app.state::<MediaService>();
        let (manager, old) = {
            let mut g = svc.lock();
            (g.manager.clone(), g.session.take())
        };
        if let Some((s, [props, playback, timeline])) = old {
            let _ = s.RemoveMediaPropertiesChanged(props);
            let _ = s.RemovePlaybackInfoChanged(playback);
            let _ = s.RemoveTimelinePropertiesChanged(timeline);
        }
        let session = manager.and_then(|m| m.GetCurrentSession().ok());
        let Some(session) = session else {
            publish(app, MediaState::default());
            return;
        };
        let tokens = (|| -> windows::core::Result<[i64; 3]> {
            let (a, b, c) = (app.clone(), app.clone(), app.clone());
            Ok([
                session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    refresh(&a);
                    Ok(())
                }))?,
                session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                    refresh(&b);
                    Ok(())
                }))?,
                session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    refresh(&c);
                    Ok(())
                }))?,
            ])
        })();
        match tokens {
            Ok(t) => svc.lock().session = Some((session, t)),
            Err(e) => log::warn!("cannot subscribe to media session: {e}"),
        }
        refresh(app);
    }

    fn refresh(app: &AppHandle) {
        let svc = app.state::<MediaService>();
        let (session, prev) = {
            let g = svc.lock();
            (g.session.as_ref().map(|(s, _)| s.clone()), g.state.clone())
        };
        let Some(session) = session else {
            publish(app, MediaState::default());
            return;
        };
        match read_state(app, &session, &prev) {
            Ok(state) => publish(app, state),
            Err(e) => log::debug!("media refresh failed: {e}"),
        }
    }

    fn read_state(
        app: &AppHandle,
        s: &Session,
        prev: &MediaState,
    ) -> windows::core::Result<MediaState> {
        let props = s.TryGetMediaPropertiesAsync()?.join()?;
        let info = s.GetPlaybackInfo()?;
        let controls = info.Controls()?;
        let timeline = s.GetTimelineProperties()?;

        let title = props.Title()?.to_string_lossy();
        let (artist, album) = split_artist_album(
            props.Artist()?.to_string_lossy(),
            props.AlbumTitle()?.to_string_lossy(),
        );
        let key = format!("{title}|{artist}|{album}");

        // Players often send the text first and the artwork in a later event: only re-read the
        // thumbnail when the track changed or we do not have one yet.
        let svc = app.state::<MediaService>();
        let cached_key = svc.lock().art_key.clone();
        let artwork = if key == cached_key && prev.artwork.is_some() {
            prev.artwork.clone()
        } else {
            let art = read_artwork(&props).ok().flatten();
            if art.is_some() {
                svc.lock().art_key = key;
            }
            art
        };

        let start = ticks_to_ms(timeline.StartTime()?.Duration);
        let end = ticks_to_ms(timeline.EndTime()?.Duration);
        let updated = timeline.LastUpdatedTime()?.UniversalTime;
        Ok(MediaState {
            available: true,
            source: s.SourceAppUserModelId()?.to_string_lossy(),
            title,
            artist,
            album,
            artwork,
            playing: info.PlaybackStatus()? == Status::Playing,
            can_play_pause: controls.IsPlayPauseToggleEnabled()?,
            can_next: controls.IsNextEnabled()?,
            can_previous: controls.IsPreviousEnabled()?,
            position_ms: ticks_to_ms(timeline.Position()?.Duration) - start,
            duration_ms: (end - start).max(0),
            updated_at_ms: if updated > 0 {
                winrt_to_unix_ms(updated)
            } else {
                chrono::Utc::now().timestamp_millis()
            },
        })
    }

    fn read_artwork(
        props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
    ) -> windows::core::Result<Option<String>> {
        let Ok(reference) = props.Thumbnail() else {
            return Ok(None);
        };
        let stream = reference.OpenReadAsync()?.join()?;
        let size = stream.Size()?;
        if size == 0 || size > MAX_ART_BYTES {
            return Ok(None);
        }
        let content_type = stream.ContentType()?.to_string_lossy();
        let reader = DataReader::CreateDataReader(&stream)?;
        reader.LoadAsync(size as u32)?.join()?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes)?;
        // Some players report a list ("image/jpeg,image/jpe,image/jpg"): keep the first one.
        let first = content_type.split(',').next().unwrap_or_default().trim();
        let mime = if first.starts_with("image/") && first.len() < 40 {
            first.to_string()
        } else {
            sniff_mime(&bytes).to_string()
        };
        Ok(Some(format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        )))
    }

    fn sniff_mime(bytes: &[u8]) -> &'static str {
        match bytes {
            [0x89, b'P', b'N', b'G', ..] => "image/png",
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
            _ => "image/jpeg",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_combined_artist_album() {
        let s = |a: &str, b: &str| split_artist_album(a.into(), b.into());
        assert_eq!(
            s("Téléphone — Best Of", ""),
            ("Téléphone".into(), "Best Of".into())
        );
        assert_eq!(
            s("AC/DC", "Back in Black"),
            ("AC/DC".into(), "Back in Black".into())
        );
        // A real album wins over the heuristic.
        assert_eq!(s("A — B", "C"), ("A — B".into(), "C".into()));
        assert_eq!(s("Solo", ""), ("Solo".into(), String::new()));
    }

    #[test]
    fn converts_winrt_times() {
        // 2024-01-01T00:00:00Z
        assert_eq!(winrt_to_unix_ms(133_485_408_000_000_000), 1_704_067_200_000);
        assert_eq!(ticks_to_ms(1_850_000_000), 185_000);
    }
}
