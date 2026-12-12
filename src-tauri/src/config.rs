//! Versioned application configuration: parsing, migrations and atomic persistence.
//!
//! `config.json` is the single source of truth for widget instances and global settings.
//! It is read once at startup, mutated in memory, and written back with a debounce
//! (see [`crate::persist::Debouncer`]) using an atomic tmp + rename.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::io::Write;
use std::path::Path;

/// Current on-disk schema version. Bump it and add a step to [`migrate`] when the format changes.
pub const SCHEMA_VERSION: u64 = 4;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub schema_version: u64,
    #[serde(default)]
    pub global: GlobalSettings,
    #[serde(default)]
    pub instances: Vec<Instance>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            global: GlobalSettings::default(),
            instances: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GlobalSettings {
    pub theme: ThemeMode,
    /// Accent color as `#rrggbb`.
    pub accent: String,
    pub autostart: bool,
    /// Hide and suspend widgets while a fullscreen app is in the foreground.
    pub game_mode: bool,
    /// Keep widgets visible through "Show desktop" (Win+D).
    pub pin_to_desktop: bool,
    /// Translucent glass: blurred backdrop behind widgets (Windows composition).
    pub translucent: bool,
    /// Snap grid in logical pixels when moving or resizing; 0 places widgets freely.
    pub grid_size: u32,
    /// Whether the first-run sample layout was created.
    pub onboarded: bool,
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            accent: "#0a84ff".into(),
            autostart: false,
            game_mode: true,
            pin_to_desktop: true,
            translucent: true,
            grid_size: 0,
            onboarded: false,
        }
    }
}

/// One widget on screen. Coordinates are logical pixels relative to the top-left corner
/// of `monitor`; `scale` is the monitor DPI factor when the position was saved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub monitor: Option<String>,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default = "one")]
    pub scale: f64,
    #[serde(default)]
    pub settings: Map<String, Value>,
}

fn one() -> f64 {
    1.0
}

#[derive(Debug)]
pub enum LoadOutcome {
    /// File missing: fresh defaults.
    Fresh(Config),
    /// Parsed (possibly migrated). `migrated` tells whether it should be written back.
    Loaded { config: Config, migrated: bool },
    /// File unreadable or invalid: it was moved aside and defaults are used.
    Recovered { config: Config, backup: String },
}

impl LoadOutcome {
    pub fn into_config(self) -> Config {
        match self {
            LoadOutcome::Fresh(c) => c,
            LoadOutcome::Loaded { config, .. } => config,
            LoadOutcome::Recovered { config, .. } => config,
        }
    }
}

/// Parse a config document of any known version into the current format.
///
/// Instances that fail to parse are dropped individually instead of failing the whole file.
pub fn parse(text: &str) -> Result<(Config, bool), String> {
    let raw: Value = serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
    if !raw.is_object() {
        return Err("config root must be an object".into());
    }
    let from = raw
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if from > SCHEMA_VERSION {
        return Err(format!(
            "config schemaVersion {from} is newer than supported ({SCHEMA_VERSION})"
        ));
    }
    let migrated = migrate(raw, from)?;
    let obj = migrated.as_object().cloned().unwrap_or_default();

    let global = obj
        .get("global")
        .cloned()
        .map(|g| serde_json::from_value::<GlobalSettings>(g).unwrap_or_default())
        .unwrap_or_default();
    let instances = obj
        .get("instances")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| serde_json::from_value::<Instance>(v.clone()).ok())
                .filter(|i| !i.id.is_empty() && i.w > 0.0 && i.h > 0.0)
                .collect()
        })
        .unwrap_or_default();
    Ok((
        Config {
            schema_version: SCHEMA_VERSION,
            global,
            instances,
        },
        from != SCHEMA_VERSION,
    ))
}

/// Apply every migration step from `from` up to [`SCHEMA_VERSION`].
pub fn migrate(mut doc: Value, from: u64) -> Result<Value, String> {
    let mut version = from;
    while version < SCHEMA_VERSION {
        doc = match version {
            0 => migrate_v0_to_v1(doc),
            1 => migrate_v1_to_v2(doc),
            2 => migrate_v2_to_v3(doc),
            3 => migrate_v3_to_v4(doc),
            v => return Err(format!("no migration from version {v}")),
        };
        version += 1;
    }
    if let Some(obj) = doc.as_object_mut() {
        obj.insert("schemaVersion".into(), Value::from(SCHEMA_VERSION));
    }
    Ok(doc)
}

/// v0 (unversioned prototype): `widgets: [{ id, kind, x, y, width, height, options }]`
/// with absolute virtual-screen coordinates.
fn migrate_v0_to_v1(doc: Value) -> Value {
    let mut obj = doc.as_object().cloned().unwrap_or_default();
    let widgets = obj.remove("widgets").unwrap_or(Value::Array(vec![]));
    let instances: Vec<Value> = widgets
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|w| {
                    let w = w.as_object()?;
                    let mut out = Map::new();
                    out.insert("id".into(), w.get("id")?.clone());
                    out.insert("type".into(), w.get("kind").or(w.get("type"))?.clone());
                    out.insert("x".into(), w.get("x").cloned().unwrap_or(Value::from(0)));
                    out.insert("y".into(), w.get("y").cloned().unwrap_or(Value::from(0)));
                    out.insert(
                        "w".into(),
                        w.get("width").cloned().unwrap_or(Value::from(200)),
                    );
                    out.insert(
                        "h".into(),
                        w.get("height").cloned().unwrap_or(Value::from(200)),
                    );
                    out.insert(
                        "settings".into(),
                        w.get("options")
                            .cloned()
                            .unwrap_or(Value::Object(Map::new())),
                    );
                    Some(Value::Object(out))
                })
                .collect()
        })
        .unwrap_or_default();
    obj.insert("instances".into(), Value::Array(instances));
    obj.insert("schemaVersion".into(), Value::from(1));
    Value::Object(obj)
}

/// v1 -> v2: positions become monitor-relative (`monitor` + `scale`). v1 positions were
/// absolute logical coordinates, which equal primary-monitor-relative ones: keep the numbers,
/// leave `monitor` empty (= primary) and assume scale 1.
fn migrate_v1_to_v2(doc: Value) -> Value {
    let mut obj = doc.as_object().cloned().unwrap_or_default();
    if let Some(Value::Array(instances)) = obj.get_mut("instances") {
        for inst in instances.iter_mut() {
            if let Some(o) = inst.as_object_mut() {
                o.entry("monitor").or_insert(Value::Null);
                o.entry("scale").or_insert(Value::from(1.0));
            }
        }
    }
    obj.insert("schemaVersion".into(), Value::from(2));
    Value::Object(obj)
}

/// v2 -> v3: "pin to desktop" (survive Win+D) becomes the default. Up to v2 the setting
/// existed but had no effect, so a stored `false` was never a real choice: turn it on.
fn migrate_v2_to_v3(doc: Value) -> Value {
    let mut obj = doc.as_object().cloned().unwrap_or_default();
    if let Some(Value::Object(global)) = obj.get_mut("global") {
        global.insert("pinToDesktop".into(), Value::Bool(true));
    }
    obj.insert("schemaVersion".into(), Value::from(3));
    Value::Object(obj)
}

/// v3 -> v4: the experimental acrylic effect becomes the default translucent glass, and
/// widgets move freely (the old 20 px default grid is dropped; a custom grid is kept).
fn migrate_v3_to_v4(doc: Value) -> Value {
    let mut obj = doc.as_object().cloned().unwrap_or_default();
    if let Some(Value::Object(global)) = obj.get_mut("global") {
        global.remove("experimentalAcrylic");
        global.insert("translucent".into(), Value::Bool(true));
        if global.get("gridSize").and_then(Value::as_u64) == Some(20) {
            global.insert("gridSize".into(), Value::from(0));
        }
    }
    obj.insert("schemaVersion".into(), Value::from(4));
    Value::Object(obj)
}

/// Load the config file, recovering from a corrupt or too-new file by moving it aside.
pub fn load(path: &Path) -> LoadOutcome {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return LoadOutcome::Fresh(Config::default())
        }
        Err(e) => {
            log::error!("cannot read {}: {e}", path.display());
            return recover(path);
        }
    };
    match parse(&text) {
        Ok((config, migrated)) => LoadOutcome::Loaded { config, migrated },
        Err(e) => {
            log::error!("invalid config {}: {e}", path.display());
            recover(path)
        }
    }
}

fn recover(path: &Path) -> LoadOutcome {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let backup = path.with_extension(format!("json.bad-{stamp}"));
    let _ = fs::rename(path, &backup);
    LoadOutcome::Recovered {
        config: Config::default(),
        backup: backup.display().to_string(),
    }
}

/// Write `bytes` to `path` atomically: write a sibling tmp file, fsync it, then rename over.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    // On Windows std::fs::rename uses MoveFileExW(MOVEFILE_REPLACE_EXISTING).
    fs::rename(&tmp, path)
}

pub fn save(path: &Path, config: &Config) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(config).map_err(std::io::Error::other)?;
    write_atomic(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_round_trip() {
        let c = Config::default();
        let text = serde_json::to_string(&c).unwrap();
        let (parsed, migrated) = parse(&text).unwrap();
        assert_eq!(parsed, c);
        assert!(!migrated);
    }

    #[test]
    fn current_version_parses_instances() {
        let text = json!({
            "schemaVersion": SCHEMA_VERSION,
            "global": { "theme": "dark", "accent": "#ff375f" },
            "instances": [{
                "id": "a1", "type": "clock", "monitor": "\\\\.\\DISPLAY2",
                "x": 20, "y": 40, "w": 200, "h": 200, "scale": 1.5,
                "settings": { "mode": "analog" }
            }]
        })
        .to_string();
        let (c, migrated) = parse(&text).unwrap();
        assert!(!migrated);
        assert_eq!(c.global.theme, ThemeMode::Dark);
        assert_eq!(c.global.accent, "#ff375f");
        // Missing global fields fall back to defaults.
        assert_eq!(c.global.grid_size, 0);
        assert_eq!(c.instances.len(), 1);
        let i = &c.instances[0];
        assert_eq!(i.kind, "clock");
        assert_eq!(i.monitor.as_deref(), Some("\\\\.\\DISPLAY2"));
        assert_eq!(i.scale, 1.5);
        assert_eq!(i.settings["mode"], "analog");
    }

    #[test]
    fn migrates_v0_document() {
        let text = json!({
            "widgets": [
                { "id": "c", "kind": "clock", "x": 10, "y": 20, "width": 180, "height": 180,
                  "options": { "seconds": true } },
                { "kind": "broken-without-id" }
            ]
        })
        .to_string();
        let (c, migrated) = parse(&text).unwrap();
        assert!(migrated);
        assert_eq!(c.schema_version, SCHEMA_VERSION);
        assert_eq!(c.instances.len(), 1);
        let i = &c.instances[0];
        assert_eq!((i.x, i.y, i.w, i.h), (10.0, 20.0, 180.0, 180.0));
        assert_eq!(i.monitor, None);
        assert_eq!(i.scale, 1.0);
        assert_eq!(i.settings["seconds"], true);
    }

    #[test]
    fn migrates_v1_document() {
        let text = json!({
            "schemaVersion": 1,
            "instances": [{ "id": "n", "type": "notes", "x": 0, "y": 0, "w": 240, "h": 240 }]
        })
        .to_string();
        let (c, migrated) = parse(&text).unwrap();
        assert!(migrated);
        assert_eq!(c.instances[0].monitor, None);
        assert_eq!(c.instances[0].scale, 1.0);
    }

    #[test]
    fn migrates_v2_pin_default() {
        let text = json!({ "schemaVersion": 2, "global": { "pinToDesktop": false } }).to_string();
        let (c, migrated) = parse(&text).unwrap();
        assert!(migrated);
        assert!(c.global.pin_to_desktop);
        let v3 = json!({ "schemaVersion": 3, "global": { "pinToDesktop": false } }).to_string();
        assert!(!parse(&v3).unwrap().0.global.pin_to_desktop);
    }

    #[test]
    fn migrates_v3_glass_and_free_grid() {
        let v3 = json!({ "schemaVersion": 3, "global": { "experimentalAcrylic": false, "gridSize": 20 } });
        let (c, migrated) = parse(&v3.to_string()).unwrap();
        assert!(migrated && c.global.translucent);
        assert_eq!(c.global.grid_size, 0);
        let custom = json!({ "schemaVersion": 3, "global": { "gridSize": 40 } });
        assert_eq!(parse(&custom.to_string()).unwrap().0.global.grid_size, 40);
    }

    #[test]
    fn drops_invalid_instances_only() {
        let text = json!({
            "schemaVersion": SCHEMA_VERSION,
            "instances": [
                { "id": "ok", "type": "todo", "x": 0, "y": 0, "w": 100, "h": 100 },
                { "id": "", "type": "todo", "x": 0, "y": 0, "w": 100, "h": 100 },
                { "id": "zero", "type": "todo", "x": 0, "y": 0, "w": 0, "h": 100 },
                { "id": "nan", "type": "todo", "x": "left", "y": 0, "w": 100, "h": 100 }
            ]
        })
        .to_string();
        let (c, _) = parse(&text).unwrap();
        let ids: Vec<_> = c.instances.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["ok"]);
    }

    #[test]
    fn invalid_global_falls_back_to_defaults() {
        let text =
            json!({ "schemaVersion": SCHEMA_VERSION, "global": { "theme": 42 } }).to_string();
        let (c, _) = parse(&text).unwrap();
        assert_eq!(c.global, GlobalSettings::default());
    }

    #[test]
    fn rejects_garbage_and_future_versions() {
        assert!(parse("not json").is_err());
        assert!(parse("[]").is_err());
        let future = json!({ "schemaVersion": SCHEMA_VERSION + 1 }).to_string();
        assert!(parse(&future).is_err());
    }

    #[test]
    fn load_recovers_from_corrupt_file_and_save_is_atomic() {
        let dir = std::env::temp_dir().join(format!("dw-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");

        assert!(matches!(load(&path), LoadOutcome::Fresh(_)));

        fs::write(&path, "{ truncated").unwrap();
        match load(&path) {
            LoadOutcome::Recovered { config, backup } => {
                assert_eq!(config, Config::default());
                assert!(Path::new(&backup).exists());
            }
            other => panic!("expected recovery, got {other:?}"),
        }
        assert!(!path.exists());

        let mut c = Config::default();
        c.global.accent = "#30d158".into();
        save(&path, &c).unwrap();
        assert!(!path.with_extension("tmp").exists());
        match load(&path) {
            LoadOutcome::Loaded { config, migrated } => {
                assert_eq!(config, c);
                assert!(!migrated);
            }
            other => panic!("expected load, got {other:?}"),
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
