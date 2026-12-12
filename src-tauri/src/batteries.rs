//! Battery levels: the PC itself and connected Bluetooth devices (AirPods, headsets, mice…).
//!
//! Windows publishes the level that Bluetooth devices report (hands-free profile or the LE
//! battery service) as a device property. We read it with the Configuration Manager API, which
//! is local, fast and needs no permission. Devices only appear while they are connected.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceBattery {
    pub name: String,
    pub percent: u8,
    /// "headphones", "mouse", "keyboard", "phone", "controller" or "other", for the icon.
    pub kind: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Batteries {
    pub pc: Option<crate::system::Battery>,
    pub devices: Vec<DeviceBattery>,
}

/// Guess the kind of device from its name, for the icon only.
pub fn kind_of(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&[
        "airpods",
        "buds",
        "headphone",
        "headset",
        "casque",
        "écouteur",
        "ecouteur",
        "earbud",
        "beats",
        "wh-",
        "wf-",
        "jabra",
        "bose",
        "pods",
    ]) {
        "headphones"
    } else if has(&["mouse", "souris", "mx master", "trackpad"]) {
        "mouse"
    } else if has(&["keyboard", "clavier", "keys"]) {
        "keyboard"
    } else if has(&["iphone", "phone", "galaxy", "pixel", "téléphone"]) {
        "phone"
    } else if has(&["controller", "manette", "gamepad", "dualsense", "xbox"]) {
        "controller"
    } else {
        "other"
    }
}

/// Drop the profile suffixes Windows appends to Bluetooth node names.
pub fn clean_name(name: &str) -> String {
    const NOISE: [&str; 6] = [
        "Hands-Free AG",
        "Hands-Free HF",
        "Hands-Free",
        "A2DP SNK",
        "Avrcp Transport",
        "Stereo",
    ];
    let mut n = name
        .trim()
        .trim_start_matches("Transport Avrcp")
        .trim()
        .to_string();
    for suffix in NOISE {
        if let Some(stripped) = n.strip_suffix(suffix) {
            n = stripped.trim().to_string();
        }
    }
    n
}

#[tauri::command]
pub async fn batteries_get() -> Result<Batteries, String> {
    tauri::async_runtime::spawn_blocking(|| Batteries {
        pc: crate::system::battery(),
        devices: devices(),
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn devices() -> Vec<DeviceBattery> {
    Vec::new()
}

#[cfg(windows)]
fn devices() -> Vec<DeviceBattery> {
    win::devices()
}

#[cfg(windows)]
mod win {
    use super::{clean_name, kind_of, DeviceBattery};
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_DevNode_PropertyW, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW,
        CM_Locate_DevNodeW, CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT,
        CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
    };
    use windows::Win32::Devices::Properties::{
        DEVPKEY_Device_ContainerId, DEVPKEY_Device_FriendlyName, DEVPROPTYPE, DEVPROP_TYPE_BOOLEAN,
        DEVPROP_TYPE_BYTE, DEVPROP_TYPE_GUID, DEVPROP_TYPE_STRING,
    };
    use windows::Win32::Foundation::DEVPROPKEY;

    /// Battery level reported over Bluetooth (0-100).
    const BATTERY_LEVEL: DEVPROPKEY = DEVPROPKEY {
        fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
        pid: 2,
    };
    /// Whether the device is currently connected.
    const IS_CONNECTED: DEVPROPKEY = DEVPROPKEY {
        fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29),
        pid: 15,
    };
    /// Bluetooth enumerators: classic (BR/EDR) profiles and Low Energy devices.
    const ENUMERATORS: [&str; 3] = ["BTHENUM", "BTHLE", "BTHLEDEVICE"];

    fn prop(inst: u32, key: &DEVPROPKEY) -> Option<(DEVPROPTYPE, Vec<u8>)> {
        let mut ty = DEVPROPTYPE(0);
        let mut size = 0u32;
        // SAFETY: a null buffer with size 0 only asks for the required size.
        unsafe { CM_Get_DevNode_PropertyW(inst, key, &mut ty, None, &mut size, 0) };
        if size == 0 || size > 4096 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        // SAFETY: `buf` holds `size` bytes, as the API asked for.
        let r = unsafe {
            CM_Get_DevNode_PropertyW(inst, key, &mut ty, Some(buf.as_mut_ptr()), &mut size, 0)
        };
        (r == CR_SUCCESS).then_some((ty, buf))
    }

    fn prop_string(inst: u32, key: &DEVPROPKEY) -> Option<String> {
        let (ty, buf) = prop(inst, key)?;
        if ty != DEVPROP_TYPE_STRING {
            return None;
        }
        let wide: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&c| c != 0)
            .collect();
        Some(String::from_utf16_lossy(&wide))
    }

    fn device_ids(enumerator: &str) -> Vec<String> {
        let filter: Vec<u16> = enumerator.encode_utf16().chain([0]).collect();
        let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
        let mut len = 0u32;
        // SAFETY: `filter` is NUL-terminated and outlives both calls.
        unsafe {
            if CM_Get_Device_ID_List_SizeW(&mut len, PCWSTR(filter.as_ptr()), flags) != CR_SUCCESS
                || len == 0
            {
                return Vec::new();
            }
            let mut buf = vec![0u16; len as usize];
            if CM_Get_Device_ID_ListW(PCWSTR(filter.as_ptr()), &mut buf, flags) != CR_SUCCESS {
                return Vec::new();
            }
            // A list of NUL-terminated strings, ended by an empty one.
            buf.split(|&c| c == 0)
                .filter(|s| !s.is_empty())
                .map(String::from_utf16_lossy)
                .collect()
        }
    }

    pub fn devices() -> Vec<DeviceBattery> {
        scan(true)
    }

    struct Node {
        id: String,
        inst: u32,
        container: Option<Vec<u8>>,
    }

    fn nodes() -> Vec<Node> {
        ENUMERATORS
            .iter()
            .flat_map(|e| device_ids(e))
            .filter_map(|id| {
                let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
                let mut inst = 0u32;
                // SAFETY: `wide` is a NUL-terminated device instance id.
                let r = unsafe {
                    CM_Locate_DevNodeW(&mut inst, PCWSTR(wide.as_ptr()), CM_LOCATE_DEVNODE_NORMAL)
                };
                (r == CR_SUCCESS).then(|| Node {
                    container: prop(inst, &DEVPKEY_Device_ContainerId)
                        .filter(|(t, _)| *t == DEVPROP_TYPE_GUID)
                        .map(|(_, v)| v),
                    id,
                    inst,
                })
            })
            .collect()
    }

    fn scan(connected_only: bool) -> Vec<DeviceBattery> {
        let nodes = nodes();
        // The device node itself ("BTHENUM\Dev_<address>") carries the name the user gave it;
        // profile nodes add suffixes such as "Hands-Free AG".
        let device_name = |container: &Option<Vec<u8>>| {
            nodes
                .iter()
                .filter(|n| n.container.is_some() && n.container == *container)
                .find(|n| n.id.contains("\\Dev_"))
                .and_then(|n| prop_string(n.inst, &DEVPKEY_Device_FriendlyName))
        };
        let mut out: Vec<(Option<Vec<u8>>, DeviceBattery)> = Vec::new();
        for node in &nodes {
            let Some((ty, level)) = prop(node.inst, &BATTERY_LEVEL) else {
                continue;
            };
            let percent = match (ty, level.first()) {
                (t, Some(&p)) if t == DEVPROP_TYPE_BYTE && p <= 100 => p,
                _ => continue,
            };
            // The last known level stays after a disconnection: only list connected devices.
            let connected = matches!(
                prop(node.inst, &IS_CONNECTED),
                Some((t, v)) if t == DEVPROP_TYPE_BOOLEAN && v.first().is_some_and(|&b| b != 0)
            );
            if connected_only && !connected {
                continue;
            }
            // One physical device exposes several nodes (one per profile): keep one per container.
            if node.container.is_some() && out.iter().any(|(c, _)| *c == node.container) {
                continue;
            }
            let name = device_name(&node.container)
                .or_else(|| prop_string(node.inst, &DEVPKEY_Device_FriendlyName))
                .map(|n| clean_name(&n))
                .unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            out.push((
                node.container.clone(),
                DeviceBattery {
                    kind: kind_of(&name),
                    name,
                    percent,
                },
            ));
        }
        let mut list: Vec<DeviceBattery> = out.into_iter().map(|(_, d)| d).collect();
        list.sort_by_key(|d| d.name.to_lowercase());
        list
    }

    #[cfg(test)]
    mod tests {
        /// Lists what this machine reports; run with `cargo test probe -- --ignored --nocapture`.
        #[test]
        #[ignore]
        fn probe() {
            for n in super::nodes() {
                let name = super::prop_string(n.inst, &super::DEVPKEY_Device_FriendlyName);
                let conn = super::prop(n.inst, &super::IS_CONNECTED);
                let batt = super::prop(n.inst, &super::BATTERY_LEVEL);
                println!("{name:?} conn={conn:?} batt={batt:?}");
            }
            for d in super::scan(false) {
                println!("{d:?}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{clean_name, kind_of};

    #[test]
    fn cleans_profile_names() {
        assert_eq!(clean_name("AirPods Pro Hands-Free AG"), "AirPods Pro");
        assert_eq!(clean_name("Transport Avrcp AirPods Pro "), "AirPods Pro");
        assert_eq!(clean_name("iPhone de Adam A2DP SNK"), "iPhone de Adam");
        assert_eq!(clean_name("R2 MOUSE-2"), "R2 MOUSE-2");
    }

    #[test]
    fn guesses_device_kinds() {
        assert_eq!(kind_of("AirPods Pro de Manon"), "headphones");
        assert_eq!(kind_of("WH-1000XM5"), "headphones");
        assert_eq!(kind_of("R2 MOUSE-2"), "mouse");
        assert_eq!(kind_of("Clavier Logitech"), "keyboard");
        assert_eq!(kind_of("iPhone de Adam"), "phone");
        assert_eq!(kind_of("Xbox Wireless Controller"), "controller");
        assert_eq!(kind_of("Thing"), "other");
    }
}
