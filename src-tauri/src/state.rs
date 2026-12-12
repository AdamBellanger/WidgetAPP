//! Shared application state, event names and debounced persistence.

use crate::config::{self, Config};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;

pub const EV_CONFIG: &str = "config://changed";
pub const EV_RUNTIME: &str = "runtime://changed";

/// Volatile state, never persisted.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Runtime {
    pub edit_mode: bool,
    /// Hidden by the user from the tray.
    pub hidden: bool,
    /// Hidden and paused because a fullscreen app is in the foreground.
    pub suspended: bool,
}

impl Runtime {
    pub fn widgets_visible(&self) -> bool {
        !self.hidden && !self.suspended
    }
}

pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
}

pub struct AppState {
    pub paths: Paths,
    config: Mutex<Config>,
    runtime: Mutex<Runtime>,
    saver: OnceLock<Debouncer>,
}

impl AppState {
    pub fn new(paths: Paths, config: Config) -> Self {
        Self {
            paths,
            config: Mutex::new(config),
            runtime: Mutex::new(Runtime::default()),
            saver: OnceLock::new(),
        }
    }

    pub fn config(&self) -> MutexGuard<'_, Config> {
        self.config.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn runtime(&self) -> Runtime {
        *self.runtime.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Update the runtime flags; returns the new value if it changed.
    pub fn update_runtime(&self, f: impl FnOnce(&mut Runtime)) -> Option<Runtime> {
        let mut rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
        let before = *rt;
        f(&mut rt);
        (*rt != before).then_some(*rt)
    }

    pub fn init_saver(&self, app: &AppHandle) {
        let app = app.clone();
        let _ = self
            .saver
            .set(Debouncer::spawn(Duration::from_millis(400), move || {
                app.state::<AppState>().save_now();
            }));
    }

    /// Schedule a debounced write of the config.
    pub fn schedule_save(&self) {
        if let Some(s) = self.saver.get() {
            s.trigger();
        } else {
            self.save_now();
        }
    }

    pub fn save_now(&self) {
        let snapshot = self.config().clone();
        if let Err(e) = config::save(&self.paths.config, &snapshot) {
            log::error!("saving config failed: {e}");
        }
    }
}

/// Collapses bursts of triggers into one call made `delay` after the last trigger.
pub struct Debouncer {
    tx: mpsc::UnboundedSender<()>,
}

impl Debouncer {
    pub fn spawn(delay: Duration, flush: impl Fn() + Send + 'static) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<()>();
        tauri::async_runtime::spawn(async move {
            while rx.recv().await.is_some() {
                loop {
                    match tokio::time::timeout(delay, rx.recv()).await {
                        Ok(Some(())) => continue,
                        Ok(None) => {
                            flush();
                            return;
                        }
                        Err(_) => break,
                    }
                }
                flush();
            }
        });
        Self { tx }
    }

    pub fn trigger(&self) {
        let _ = self.tx.send(());
    }
}

pub fn emit_config(app: &AppHandle) {
    let snapshot = app.state::<AppState>().config().clone();
    let _ = app.emit(EV_CONFIG, snapshot);
}

pub fn emit_runtime(app: &AppHandle, rt: Runtime) {
    let _ = app.emit(EV_RUNTIME, rt);
}

/// Short unique id (time + counter, base 36). Good enough for local instance/reminder ids.
pub fn new_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or_default();
    let n = nanos
        .wrapping_mul(31)
        .wrapping_add(COUNTER.fetch_add(1, Ordering::Relaxed));
    to_base36(n)
}

fn to_base36(mut n: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    loop {
        out.push(DIGITS[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_safe() {
        let ids: std::collections::HashSet<_> = (0..1000).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 1000);
        assert!(ids
            .iter()
            .all(|id| id.chars().all(|c| c.is_ascii_alphanumeric())));
    }

    #[test]
    fn base36() {
        assert_eq!(to_base36(0), "0");
        assert_eq!(to_base36(35), "z");
        assert_eq!(to_base36(36), "10");
    }
}
