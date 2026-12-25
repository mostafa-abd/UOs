//! Wi-Fi, Bluetooth and mobile internet together, for airplane mode. The page remembers what was on
//! before. NetworkManager keeps its two switches over a restart by itself. Bluetooth would come back
//! with every start, so its adapter is blocked in the kernel, which systemd also remembers.

use crate::device;
use crate::run::Answer;
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

const DEVICE: &str = "/dev/rfkill";
/// From linux/rfkill.h
const BLUETOOTH: u8 = 2;
const CHANGE: u8 = 2;
const CHANGE_ALL: u8 = 3;
const NO_INPUT: libc::c_ulong = 0x5201;
/// An adapter that was blocked needs a moment until it can be used.
const TRIES: u32 = 8;

/// While this is open, the kernel leaves the keys for radios to us.
static KEYS: OnceLock<File> = OnceLock::new();

/// Without this the kernel turns the radios off by itself, and nothing knows what was on.
pub fn take_keys() {
    let Ok(file) = File::open(DEVICE) else { return };
    if unsafe { libc::ioctl(file.as_raw_fd(), NO_INPUT as _) } == 0 {
        let _ = KEYS.set(file);
    }
}

/// Whether a key for radios was already obeyed by the kernel.
pub fn kernel_did(name: &str) -> bool {
    matches!(name, "airplane" | "wifi-key" | "bluetooth-key") && KEYS.get().is_none()
}

/// What the kernel wants to read: a number of an adapter, the kind, what to do, and off or on.
fn order(index: u32, kind: u8, what: u8, block: bool) -> [u8; 8] {
    let [a, b, c, d] = index.to_ne_bytes();
    [a, b, c, d, kind, what, block.into(), 0]
}

/// The switches of the adapters themselves. Some laptops have one more, which would unplug the
/// adapter, and then nobody could turn it on in Settings.
fn adapters(folder: &Path) -> Vec<u32> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let read = |path: &Path, file: &str| fs::read_to_string(path.join(file)).unwrap_or_default().trim().to_owned();
    let mut found: Vec<u32> = entries
        .map(|entry| entry.path())
        .filter(|path| read(path, "type") == "bluetooth" && read(path, "name").starts_with("hci"))
        .filter_map(|path| read(&path, "index").parse().ok())
        .collect();
    found.sort_unstable();
    found
}

fn tell_kernel(orders: &[[u8; 8]]) {
    // Without the right to do this, the page turns Bluetooth off again after a start.
    let Ok(mut file) = OpenOptions::new().write(true).open(DEVICE) else { return };
    for order in orders {
        let _ = file.write_all(order);
    }
}

fn block_bluetooth() {
    let all = adapters(Path::new("/sys/class/rfkill"));
    tell_kernel(&all.into_iter().map(|index| order(index, BLUETOOTH, CHANGE, true)).collect::<Vec<_>>());
}

/// Also after somebody else blocked it, such as the kernel by a key on the login screen.
pub fn allow_bluetooth() {
    tell_kernel(&[order(0, BLUETOOTH, CHANGE_ALL, false)]);
}

fn set_bluetooth(on: bool) -> Answer<Value> {
    if !on {
        let result = device::set_bluetooth(false);
        block_bluetooth();
        return result;
    }
    let mut result = device::set_bluetooth(true);
    for _ in 1..TRIES {
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(700));
        result = device::set_bluetooth(true);
    }
    result
}

/// Which radios to turn on or off. What is not named stays as it is.
fn wanted(value: &Value) -> Answer<[Option<bool>; 3]> {
    let all = value.as_object().ok_or("Unknown request")?;
    if all.iter().any(|(name, on)| !["wifi", "bluetooth", "mobile"].contains(&name.as_str()) || !on.is_boolean()) {
        return Err("Unknown request".into());
    }
    Ok(["wifi", "bluetooth", "mobile"].map(|name| all.get(name).and_then(Value::as_bool)))
}

pub fn set(value: &Value) -> Answer<Value> {
    let [wifi, bluetooth, mobile] = wanted(value)?;
    std::thread::scope(|scope| {
        let work = [
            wifi.map(|on| scope.spawn(move || device::set_wifi(on))),
            bluetooth.map(|on| scope.spawn(move || set_bluetooth(on))),
            mobile.map(|on| scope.spawn(move || device::set_mobile(on))),
        ];
        // All of them are tried, and the first reason is told.
        let results: Vec<_> = work.into_iter().flatten().map(|one| one.join().unwrap_or_else(|_| Err("It did not work".into()))).collect();
        results.into_iter().collect::<Answer<Vec<_>>>().map(|_| Value::Null)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_radios_can_be_named() {
        assert_eq!(wanted(&json!({ "wifi": false, "mobile": true })), Ok([Some(false), None, Some(true)]));
        assert_eq!(wanted(&json!({})), Ok([None; 3]));
        for bad in [json!(null), json!({ "wifi": "off" }), json!({ "gps": true })] {
            assert!(wanted(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_order_has_the_shape_of_the_kernel() {
        assert_eq!(order(0, BLUETOOTH, CHANGE_ALL, false), [0, 0, 0, 0, 2, 3, 0, 0]);
        assert_eq!(order(5, BLUETOOTH, CHANGE, true)[4..], [2, 2, 1, 0]);
        assert_eq!(order(5, BLUETOOTH, CHANGE, true)[..4], 5u32.to_ne_bytes());
    }

    #[test]
    fn only_the_adapter_itself_is_blocked() {
        let root = std::env::temp_dir().join(format!("uos-radios-{}", std::process::id()));
        for (index, kind, name) in [("0", "bluetooth", "tpacpi_bluetooth_sw"), ("1", "wlan", "phy0"), ("3", "bluetooth", "hci0")] {
            let folder = root.join(format!("rfkill{index}"));
            fs::create_dir_all(&folder).unwrap();
            for (file, text) in [("type", kind), ("name", name), ("index", index)] {
                fs::write(folder.join(file), format!("{text}\n")).unwrap();
            }
        }
        let found = adapters(&root);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, [3]);
        assert!(adapters(&root).is_empty());
    }
}
