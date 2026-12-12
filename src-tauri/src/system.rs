//! System metrics, sampled on demand: the System widget polls only while visible.

use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};
use tauri::State;

/// Disks change rarely; re-enumerate them at most this often.
const DISK_REFRESH: Duration = Duration::from_secs(30);

/// Created lazily on the first sample so an app without a System widget pays nothing.
#[derive(Default)]
pub struct SysMonitor(Mutex<Option<Inner>>);

struct Inner {
    sys: System,
    disks: Disks,
    disks_at: Instant,
    nets: Networks,
    nets_at: Option<Instant>,
}

impl Inner {
    fn new() -> Result<Self, sysinfo::Error> {
        Ok(Self {
            sys: System::new()?,
            disks: Disks::new_with_refreshed_list()?,
            disks_at: Instant::now(),
            nets: Networks::new_with_refreshed_list()?,
            nets_at: None,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub available: u64,
    pub removable: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    pub plugged: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Global CPU usage in percent (0 on the very first sample).
    pub cpu: f32,
    pub cpu_count: usize,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<DiskInfo>,
    /// Bytes per second since the previous sample.
    pub net_rx: f64,
    pub net_tx: f64,
    pub battery: Option<Battery>,
    pub uptime: u64,
}

#[tauri::command]
pub fn system_snapshot(monitor: State<'_, SysMonitor>) -> Result<Snapshot, String> {
    let mut guard = monitor.0.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(Inner::new().map_err(|e| e.to_string())?);
    }
    let Some(g) = guard.as_mut() else {
        return Err("system monitor unavailable".into());
    };
    g.sys.refresh_cpu_usage();
    g.sys.refresh_memory();

    let now = Instant::now();
    if now.duration_since(g.disks_at) > DISK_REFRESH {
        g.disks.refresh(true);
        g.disks_at = now;
    }

    g.nets.refresh(true);
    let (rx, tx) = g
        .nets
        .iter()
        .filter(|(name, _)| {
            !name
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("loopback")
        })
        .fold((0u64, 0u64), |acc, (_, d)| {
            (acc.0 + d.received(), acc.1 + d.transmitted())
        });
    let (net_rx, net_tx) = match g.nets_at {
        Some(prev) => {
            let secs = now.duration_since(prev).as_secs_f64().max(0.001);
            (rx as f64 / secs, tx as f64 / secs)
        }
        None => (0.0, 0.0),
    };
    g.nets_at = Some(now);

    let disks = g
        .disks
        .iter()
        .filter(|d| d.total_space() > 0)
        .map(|d| DiskInfo {
            name: d.name().to_string_lossy().into_owned(),
            mount: d.mount_point().to_string_lossy().into_owned(),
            total: d.total_space(),
            available: d.available_space(),
            removable: d.is_removable(),
        })
        .collect();

    Ok(Snapshot {
        cpu: g.sys.global_cpu_usage(),
        cpu_count: g.sys.cpus().len(),
        mem_used: g.sys.used_memory(),
        mem_total: g.sys.total_memory(),
        disks,
        net_rx,
        net_tx,
        battery: battery(),
        uptime: System::uptime().unwrap_or_default(),
    })
}

#[cfg(windows)]
pub fn battery() -> Option<Battery> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: GetSystemPowerStatus only writes into the provided struct.
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    const CHARGING: u8 = 8;
    if s.BatteryFlag == UNKNOWN || s.BatteryFlag & NO_BATTERY != 0 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some(Battery {
        percent: s.BatteryLifePercent,
        charging: s.BatteryFlag & CHARGING != 0,
        plugged: s.ACLineStatus == 1,
    })
}

#[cfg(not(windows))]
pub fn battery() -> Option<Battery> {
    None
}
