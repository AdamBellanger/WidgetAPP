//! Small JSON key-value store for widget data (notes, to-dos, favorites…).
//! Files live in `%APPDATA%/<app>/data/<scope>/<key>.json` and are written atomically.

use crate::config::write_atomic;
use crate::state::AppState;
use serde_json::Value;
use std::path::PathBuf;
use tauri::State;

const MAX_BYTES: usize = 4 * 1024 * 1024;

fn valid_segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn path_for(state: &AppState, scope: &str, key: &str) -> Result<PathBuf, String> {
    if !valid_segment(scope) || !valid_segment(key) {
        return Err("invalid store scope or key".into());
    }
    Ok(state.paths.data.join(scope).join(format!("{key}.json")))
}

#[tauri::command]
pub fn store_get(
    state: State<'_, AppState>,
    scope: String,
    key: String,
) -> Result<Option<Value>, String> {
    let path = path_for(&state, &scope, &key)?;
    match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("corrupt store entry: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub fn store_set(
    state: State<'_, AppState>,
    scope: String,
    key: String,
    value: Value,
) -> Result<(), String> {
    let path = path_for(&state, &scope, &key)?;
    let bytes = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err("value too large".into());
    }
    write_atomic(&path, &bytes).map_err(|e| e.to_string())
}

/// Delete all data of one scope (called when a widget instance is removed).
pub fn remove_scope(state: &AppState, scope: &str) {
    if valid_segment(scope) {
        let _ = std::fs::remove_dir_all(state.paths.data.join(scope));
    }
}

#[cfg(test)]
mod tests {
    use super::valid_segment;

    #[test]
    fn rejects_path_traversal() {
        assert!(valid_segment("abc-12_x"));
        assert!(!valid_segment(""));
        assert!(!valid_segment(".."));
        assert!(!valid_segment("a/b"));
        assert!(!valid_segment("a\\b"));
        assert!(!valid_segment("C:"));
        assert!(!valid_segment(&"x".repeat(65)));
    }
}
