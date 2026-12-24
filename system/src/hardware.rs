//! What is in the computer, as the kernel tells it: each device, the driver that runs it and what
//! it gives to the system. See drivers.rs for what is made of this.

use crate::run::words_of;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Written by the root part ("keeper --hardware"), because only root may read the kernel log.
pub const NOTES: &str = "run/universal-os/hardware.json";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// "pci:0000:02:00.0", "usb:1-4", "input:AT Translated Set 2 keyboard"
    pub id: String,
    /// What drivers are found by. A USB device has one name for each of its parts.
    pub names: Vec<String>,
    pub name: String,
    pub driver: Option<String>,
    /// Of the driver, if it has one of its own.
    pub version: Option<String>,
    /// What the device gives to the system now, such as "wifi" or "sound".
    pub roles: Vec<String>,
}

/// What the kernel wrote about drivers since the start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes {
    /// The device, as the kernel calls it, and the firmware file that it did not find.
    pub missing: Vec<(String, String)>,
    /// Secure Boot kept a driver out.
    pub refused: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Computer {
    pub devices: Vec<Device>,
    pub notes: Notes,
    /// Kinds of radio that are off, and whether it was a switch of the computer that did it.
    pub blocked: Vec<(String, bool)>,
    /// The names that the drivers of this kernel answer to.
    pub aliases: String,
    pub kernel: String,
    root: PathBuf,
    /// Only in tests. Else the files of the computer tell what is installed.
    packages: Vec<String>,
}

fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

/// In the order of their names, so that everything has its place on the page.
fn children(folder: impl AsRef<Path>) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    all.sort();
    all
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn target_name(link: PathBuf) -> Option<String> {
    fs::read_link(link).ok().map(|target| name_of(&target))
}

/// A line such as "E:ID_MODEL_FROM_DATABASE=Wireless 8265" in the notes of udev.
fn udev_word(notes: &str, key: &str) -> Option<String> {
    notes.lines().find_map(|line| line.strip_prefix("E:")?.strip_prefix(key)?.strip_prefix('=')).map(str::to_owned)
}

/// The maker and the model, without saying the maker twice.
fn full_name(maker: Option<String>, model: Option<String>) -> String {
    let short = |maker: String| {
        let ends = [", Inc.", " Co., Ltd.", " Corporation", " Corp.", " Inc.", " Inc", " Limited", " Technology", " Semiconductor"];
        ends.iter().fold(maker, |name, end| name.trim_end_matches(end).trim_end_matches(',').to_owned())
    };
    match (maker.map(short), model) {
        (Some(maker), Some(model)) if model.to_lowercase().starts_with(&maker.to_lowercase()) => model,
        (Some(maker), Some(model)) => format!("{maker} {model}"),
        (maker, model) => model.or(maker).unwrap_or_default(),
    }
}

impl Computer {
    pub fn look(root: &Path) -> Self {
        let kernel = read(root.join("proc/sys/kernel/osrelease")).unwrap_or_default();
        let mut found = Self {
            aliases: fs::read_to_string(root.join(format!("usr/lib/modules/{kernel}/modules.alias"))).unwrap_or_default(),
            notes: Notes::read(&read(root.join(NOTES)).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()),
            root: root.to_owned(),
            kernel,
            ..Self::default()
        };
        let mut places = Vec::new();
        for bus in ["pci", "usb", "sdio", "i2c"] {
            for path in children(root.join("sys/bus").join(bus).join("devices")) {
                if let Some(device) = found.device(bus, &path) {
                    places.push(fs::canonicalize(&path).unwrap_or(path));
                    found.devices.push(device);
                }
            }
        }
        for (class, role) in [("net", "wired"), ("bluetooth", "bluetooth"), ("sound", "sound"), ("video4linux", "camera"), ("drm", "graphics")] {
            for node in children(root.join("sys/class").join(class)) {
                let name = name_of(&node);
                if (class == "sound" || class == "drm") && !name.strip_prefix("card").is_some_and(|rest| rest.parse::<u8>().is_ok()) {
                    continue;
                }
                let Ok(place) = fs::canonicalize(node.join("device")) else { continue };
                // The one that is nearest: a camera is below the USB port, and that below its PCI device.
                let near = (0..places.len()).filter(|&at| place.starts_with(&places[at])).max_by_key(|&at| places[at].as_os_str().len());
                let role = if node.join("phy80211").exists() || node.join("wireless").exists() { "wifi" } else { role };
                if let Some(device) = near.map(|at| &mut found.devices[at]).filter(|device| !device.roles.iter().any(|other| other == role)) {
                    device.roles.push(role.into());
                }
            }
        }
        found.find_inputs();
        for radio in children(root.join("sys/class/rfkill")) {
            let is_on = |file: &str| read(radio.join(file)).as_deref() == Some("1");
            if let Some(kind) = read(radio.join("type")).filter(|_| is_on("hard") || is_on("soft")) {
                found.blocked.push((if kind == "wlan" { "wifi".into() } else { kind }, is_on("hard")));
            }
        }
        found
    }

    fn device(&self, bus: &str, path: &Path) -> Option<Device> {
        let slot = name_of(path);
        let mut parts = vec![path.to_owned()];
        if bus == "usb" {
            // "1-4:1.0" is a part of the device "1-4", and only parts have drivers.
            if slot.contains(':') || slot.starts_with("usb") {
                return None;
            }
            let start = format!("{slot}:");
            parts = children(path).into_iter().filter(|part| name_of(part).starts_with(&start)).collect();
        }
        let names: Vec<String> = parts.iter().filter_map(|part| read(part.join("modalias"))).collect();
        let driver = parts.iter().filter_map(|part| Some((part, target_name(part.join("driver"))?))).find(|(_, name)| name != "usbfs");
        let version = driver.as_ref().and_then(|(part, _)| read(part.join("driver/module/version")));
        let notes = match bus {
            "usb" => read(path.join("dev")).and_then(|number| read(self.root.join(format!("run/udev/data/c{number}")))),
            _ => read(self.root.join(format!("run/udev/data/+{bus}:{slot}"))),
        };
        let notes = notes.unwrap_or_default();
        let name = full_name(
            read(path.join("manufacturer")).or_else(|| udev_word(&notes, "ID_VENDOR_FROM_DATABASE")),
            read(path.join("product")).or_else(|| udev_word(&notes, "ID_MODEL_FROM_DATABASE")),
        );
        Some(Device { id: format!("{bus}:{slot}"), names, name, driver: driver.map(|(_, name)| name), version, roles: Vec::new() })
    }

    /// Mice, keyboards and the like. One device can appear several times, and is shown once.
    fn find_inputs(&mut self) {
        let kinds = [
            ("ID_INPUT_TOUCHPAD", "touchpad"), ("ID_INPUT_TOUCHSCREEN", "touchscreen"), ("ID_INPUT_TABLET", "tablet"),
            ("ID_INPUT_JOYSTICK", "gamepad"), ("ID_INPUT_MOUSE", "mouse"), ("ID_INPUT_KEYBOARD", "keyboard"),
        ];
        for node in children(self.root.join("sys/class/input")) {
            let is_virtual = fs::canonicalize(&node).is_ok_and(|place| place.to_string_lossy().contains("/devices/virtual/"));
            let Some(number) = read(node.join("dev")).filter(|_| !is_virtual && name_of(&node).starts_with("event")) else { continue };
            let notes = read(self.root.join(format!("run/udev/data/c{number}"))).unwrap_or_default();
            let Some((_, role)) = kinds.iter().find(|(key, _)| udev_word(&notes, key).as_deref() == Some("1")) else { continue };
            let name = read(node.join("device/name")).unwrap_or_default();
            let id = format!("input:{name}");
            if self.devices.iter().any(|device| device.id == id) {
                continue;
            }
            let driver = target_name(node.join("device/device/driver"));
            self.devices.push(Device { id, name, driver, roles: vec![(*role).into()], ..Device::default() });
        }
    }

    pub fn has_package(&self, name: &str) -> bool {
        self.packages.iter().any(|package| package == name)
            || (!self.root.as_os_str().is_empty() && self.root.join(format!("var/lib/dpkg/info/{name}.list")).exists())
    }

    /// A computer that was written down. For tests.
    #[cfg(test)]
    pub fn from_notes(about: &Value) -> Self {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let texts = |value: &Value| value.as_array().into_iter().flatten().filter_map(text).collect::<Vec<_>>();
        let devices = about["devices"].as_array().into_iter().flatten().map(|device| Device {
            id: text(&device["id"]).unwrap(),
            names: texts(&device["names"]),
            name: text(&device["name"]).unwrap_or_default(),
            driver: text(&device["driver"]),
            version: None,
            roles: texts(&device["roles"]),
        });
        Self {
            devices: devices.collect(),
            notes: Notes::from_log(&texts(&about["log"]).join("\n")),
            blocked: texts(&about["blocked"]).into_iter().map(|kind| (kind, false)).collect(),
            aliases: texts(&about["aliases"]).join("\n"),
            kernel: text(&about["kernel"]).unwrap_or_else(|| "6.12.0-amd64".into()),
            packages: texts(&about["packages"]),
            root: PathBuf::new(),
        }
    }
}

impl Notes {
    /// Reads lines such as "iwlwifi 0000:02:00.0: Direct firmware load for iwlwifi-8265-36.ucode
    /// failed with error -2" and "b43-phy0 ERROR: Firmware file "b43/ucode5.fw" not found".
    pub fn from_log(log: &str) -> Self {
        let mut notes = Self::default();
        for line in log.lines() {
            // The time in front, if there is one.
            let line = line.strip_prefix('[').and_then(|rest| rest.split_once("] ")).map_or(line, |(_, rest)| rest);
            if line.contains("module") && line.contains("is rejected") {
                notes.refused = true;
            }
            let file = [("Direct firmware load for ", " failed"), ("firmware: failed to load ", " ("), ("Firmware file \"", "\" not found")]
                .iter()
                .find_map(|(before, after)| Some((line.split_once(before)?.0, line.split_once(before)?.1.split_once(after)?.0)));
            let Some((start, file)) = file.filter(|(_, file)| is_file_name(file)) else { continue };
            let device = start.trim_end_matches([':', ' ']).split(' ').take(2).last().unwrap_or_default().trim_end_matches(':');
            let entry = (device.to_owned(), file.to_owned());
            // The first is about radio rules and the second for the makers of the driver. Both are
            // asked for in every computer.
            if !["regulatory.db", "iwl-debug-yoyo.bin"].contains(&file) && !file.ends_with(".p7s") && !notes.missing.contains(&entry) {
                notes.missing.push(entry);
            }
        }
        notes
    }

    pub fn from_kernel() -> Self {
        let mut log = words_of("journalctl", &["--dmesg", "--boot", "--output=cat", "--no-pager"], 30);
        if log.is_empty() {
            log = words_of("dmesg", &["--kernel"], 10);
        }
        Self::from_log(&log)
    }

    pub fn read(notes: &Value) -> Self {
        let pair = |entry: &Value| Some((entry[0].as_str()?.to_owned(), entry[1].as_str()?.to_owned()));
        Self { missing: notes["missing"].as_array().into_iter().flatten().filter_map(pair).collect(), refused: notes["refused"] == true }
    }

    pub fn write(&self) -> Value {
        json!({ "missing": self.missing, "refused": self.refused })
    }
}

fn is_file_name(text: &str) -> bool {
    !text.is_empty() && text.len() < 200 && text.bytes().all(|sign| sign.is_ascii_alphanumeric() || b"-_./+,:".contains(&sign))
}

/// Whether the firmware of the computer starts only what is signed.
pub fn has_secure_boot() -> bool {
    let file = "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";
    fs::read(file).is_ok_and(|bytes| bytes.last() == Some(&1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn missing_firmware_is_read_from_the_kernel_log() {
        let log = "[    4.1] iwlwifi 0000:02:00.0: Direct firmware load for iwlwifi-8265-36.ucode failed with error -2\n\
                   iwlwifi 0000:02:00.0: firmware: failed to load iwlwifi-8265-36.ucode (-2)\n\
                   usb 1-4: firmware: failed to load ath9k_htc/htc_9271-1.4.0.fw (-2)\n\
                   platform regulatory.0: Direct firmware load for regulatory.db failed with error -2\n\
                   b43-phy0 ERROR: Firmware file \"b43/ucode16_mimo.fw\" not found\n\
                   usb 1-5: Direct firmware load for ../../x y failed with error -2\n\
                   Loading of module with unavailable key is rejected\n";
        let notes = Notes::from_log(log);
        let missing: Vec<(&str, &str)> = notes.missing.iter().map(|(device, file)| (device.as_str(), file.as_str())).collect();
        assert_eq!(missing, [
            ("0000:02:00.0", "iwlwifi-8265-36.ucode"), ("1-4", "ath9k_htc/htc_9271-1.4.0.fw"), ("ERROR", "b43/ucode16_mimo.fw"),
        ]);
        assert!(notes.refused);
        assert_eq!(Notes::read(&notes.write()), notes);
        assert_eq!(Notes::read(&Value::Null), Notes::default());
    }

    #[test]
    fn devices_are_found_in_sys() {
        let root = std::env::temp_dir().join(format!("uos-hardware-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let link = |to: &str, path: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            symlink(root.join(to), path).unwrap();
        };
        let port = "sys/devices/pci0000:00/0000:00:14.0";
        write(&format!("{port}/modalias"), "pci:v00008086d00009D2Fsv00001028sd000007A0bc0Csc03i30\n");
        link("sys/bus/pci/drivers/xhci_hcd", &format!("{port}/driver"));
        link(port, "sys/bus/pci/devices/0000:00:14.0");
        let camera = format!("{port}/usb1/1-5");
        write(&format!("{camera}/manufacturer"), "Chicony\n");
        write(&format!("{camera}/product"), "Integrated Webcam\n");
        write(&format!("{camera}/1-5:1.0/modalias"), "usb:v04F2pB57Ed0100dcEFdsc02dp01ic0Eisc01ip00in00\n");
        write("sys/bus/usb/drivers/uvcvideo/module/version", "1.1.1\n");
        link("sys/bus/usb/drivers/uvcvideo", &format!("{camera}/1-5:1.0/driver"));
        write(&format!("{camera}/1-5:1.0/video4linux/video0/dev"), "81:0\n");
        link(&format!("{camera}/1-5:1.0"), &format!("{camera}/1-5:1.0/video4linux/video0/device"));
        link(&format!("{camera}/1-5:1.0/video4linux/video0"), "sys/class/video4linux/video0");
        link(&camera, "sys/bus/usb/devices/1-5");
        link(&format!("{camera}/1-5:1.0"), "sys/bus/usb/devices/1-5:1.0");
        write("sys/devices/platform/i8042/serio0/input/input3/event3/dev", "13:67\n");
        write("sys/devices/platform/i8042/serio0/input/input3/name", "AT Translated Set 2 keyboard\n");
        link("sys/devices/platform/i8042/serio0/input/input3", "sys/devices/platform/i8042/serio0/input/input3/event3/device");
        link("sys/devices/platform/i8042/serio0/input/input3/event3", "sys/class/input/event3");
        write("run/udev/data/c13:67", "E:ID_INPUT=1\nE:ID_INPUT_KEY=1\nE:ID_INPUT_KEYBOARD=1\n");
        write("run/udev/data/+pci:0000:00:14.0", "E:ID_VENDOR_FROM_DATABASE=Intel Corporation\nE:ID_MODEL_FROM_DATABASE=Sunrise Point-LP USB 3.0\n");
        write("sys/class/rfkill/rfkill0/type", "wlan\n");
        write("sys/class/rfkill/rfkill0/soft", "0\n");
        write("sys/class/rfkill/rfkill0/hard", "1\n");
        write("var/lib/dpkg/info/firmware-iwlwifi.list", "/.\n");

        let found = Computer::look(&root);
        let [usb, webcam, keyboard] = &found.devices[..] else { panic!("{:?}", found.devices) };
        assert_eq!((usb.name.as_str(), usb.driver.as_deref(), usb.roles.len()), ("Intel Sunrise Point-LP USB 3.0", Some("xhci_hcd"), 0));
        assert_eq!((webcam.id.as_str(), webcam.name.as_str()), ("usb:1-5", "Chicony Integrated Webcam"));
        assert_eq!((webcam.driver.as_deref(), webcam.version.as_deref()), (Some("uvcvideo"), Some("1.1.1")));
        assert_eq!(webcam.roles, ["camera"]);
        assert_eq!((keyboard.name.as_str(), &keyboard.roles[..]), ("AT Translated Set 2 keyboard", &["keyboard".to_owned()][..]));
        assert_eq!(found.blocked, [("wifi".to_owned(), true)]);
        assert!(found.has_package("firmware-iwlwifi") && !found.has_package("firmware-libertas"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn makers_are_not_named_twice() {
        let name = |maker: &str, model: &str| full_name(Some(maker.into()), Some(model.into()));
        assert_eq!(name("Intel Corporation", "Wireless 8265 / 8275"), "Intel Wireless 8265 / 8275");
        assert_eq!(name("Logitech", "Logitech BRIO"), "Logitech BRIO");
        assert_eq!(name("Realtek Semiconductor Co., Ltd.", "RTL8822CE"), "Realtek RTL8822CE");
        assert_eq!(full_name(None, None), "");
    }
}
