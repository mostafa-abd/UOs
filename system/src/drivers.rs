//! Judges the parts of the computer: which work, and what would help the others. The answers are
//! short words, and the page makes sentences of them. The bridge shows them, and the keeper installs
//! nothing that this file does not suggest for the computer it runs on.

use crate::driver_tables::{holder_of, known_by, module_for, size_of};
use crate::hardware::{Computer, Device};
use serde_json::{json, Value};

/// How well a part does its work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Works,
    /// It works, and something would make it better.
    Better,
    /// It does not work, and there is something that helps.
    Needs,
    /// It does not work, and nothing is known that helps.
    None,
}

/// What can be done. The word for each is the same in the page, here and in the notes of the keeper.
#[derive(Clone, Debug, PartialEq)]
pub enum Remedy {
    /// A firmware package of Debian 13. "newer" takes the one from backports.
    Firmware { package: String, newer: bool },
    /// A newer kernel, for computers that are newer than Debian 13.
    Kernel,
    /// The driver of Broadcom itself.
    Broadcom,
    /// Firmware for older Broadcom parts, which only their owners may download.
    B43 { legacy: bool },
    Nvidia,
    /// Cameras of laptops with Intel's newer chips.
    Camera,
    Printing,
    WifiOn,
    BluetoothOn,
}

impl Remedy {
    pub fn word(&self) -> String {
        match self {
            Remedy::Firmware { package, newer: false } => format!("firmware:{package}"),
            Remedy::Firmware { package, newer: true } => format!("newer:{package}"),
            Remedy::Kernel => "kernel".into(),
            Remedy::Broadcom => "broadcom".into(),
            Remedy::B43 { legacy: false } => "b43".into(),
            Remedy::B43 { legacy: true } => "b43legacy".into(),
            Remedy::Nvidia => "nvidia".into(),
            Remedy::Camera => "camera".into(),
            Remedy::Printing => "printing".into(),
            Remedy::WifiOn => "wifi-on".into(),
            Remedy::BluetoothOn => "bluetooth-on".into(),
        }
    }

    pub fn read(word: &str) -> Option<Self> {
        Some(match word {
            "kernel" => Remedy::Kernel,
            "broadcom" => Remedy::Broadcom,
            "b43" => Remedy::B43 { legacy: false },
            "b43legacy" => Remedy::B43 { legacy: true },
            "nvidia" => Remedy::Nvidia,
            "camera" => Remedy::Camera,
            "printing" => Remedy::Printing,
            "wifi-on" => Remedy::WifiOn,
            "bluetooth-on" => Remedy::BluetoothOn,
            _ => {
                let (kind, package) = word.split_once(':')?;
                let newer = match kind {
                    "firmware" => false,
                    "newer" => true,
                    _ => return None,
                };
                // Only names that are in the table, so nothing else can ever be installed this way.
                size_of(package, newer)?;
                Remedy::Firmware { package: package.into(), newer }
            }
        })
    }

    /// The user decides about programs that are not free, once.
    pub fn asks(&self) -> bool {
        matches!(self, Remedy::Broadcom | Remedy::B43 { .. } | Remedy::Nvidia | Remedy::Printing)
    }

    /// What the user can do without the keeper.
    pub fn is_switch(&self) -> bool {
        matches!(self, Remedy::WifiOn | Remedy::BluetoothOn)
    }

    /// About how many MB are downloaded, as Debian says.
    pub fn megabytes(&self) -> u32 {
        match self {
            Remedy::Firmware { package, newer } => size_of(package, *newer).unwrap_or(1),
            Remedy::Kernel => 125,
            Remedy::Broadcom => 75,
            Remedy::B43 { .. } => 15,
            Remedy::Nvidia => 270,
            Remedy::Camera => 2,
            Remedy::Printing => 12,
            Remedy::WifiOn | Remedy::BluetoothOn => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub id: String,
    pub kind: &'static str,
    pub name: String,
    pub state: State,
    /// Why it is so, for the page.
    pub why: &'static str,
    pub remedy: Option<Remedy>,
    pub driver: Option<String>,
    pub version: Option<String>,
}

const KINDS: [&str; 16] = [
    "graphics", "wifi", "wired", "bluetooth", "sound", "camera", "touchpad", "touchscreen", "mouse", "keyboard", "tablet", "gamepad",
    "fingerprint", "printer", "card", "storage",
];

/// Two letters after this key in the name of a PCI device or of a part of a USB device.
fn code<'a>(name: &'a str, key: &str) -> &'a str {
    // The keys stand in this order behind the numbers of maker and model, which hold no small letters.
    name.rfind(key).and_then(|at| name.get(at + key.len()..at + key.len() + 2)).unwrap_or_default()
}

fn is_nvidia(device: &Device) -> bool {
    device.names.iter().any(|name| name.starts_with("pci:v000010DE") && code(name, "bc") == "03")
}

fn has_word(name: &str, words: &[&str]) -> bool {
    let name = name.to_lowercase();
    words.iter().any(|word| name.contains(word))
}

/// The kind of part, or None for what nobody would call a part, such as a bridge inside the computer.
fn kind_of(device: &Device) -> Option<&'static str> {
    if let Some(kind) = KINDS.iter().find(|kind| device.roles.iter().any(|role| role == *kind)) {
        return Some(*kind);
    }
    let (bus, _) = device.id.split_once(':')?;
    if bus == "sdio" {
        return Some("wifi");
    }
    if bus == "i2c" {
        // With a driver, it is in the list as a touchpad already.
        let is_touch = device.names.iter().any(|name| name.contains("PNP0C50") || name.contains("ACPI0C50"));
        return (is_touch && device.driver.is_none()).then_some("touchpad");
    }
    if bus == "pci" {
        let name = device.names.first()?;
        return match (code(name, "bc"), code(name, "sc")) {
            ("03", _) => Some("graphics"),
            ("02", "80") => Some("wifi"),
            ("02", "00") => Some("wired"),
            ("04", "01" | "03") => Some("sound"),
            ("04", "80") => Some(if is_new_camera(device) { "camera" } else { "sound" }),
            ("0D", "11") => Some("bluetooth"),
            ("08", "05") => Some("card"),
            ("FF", _) if name.starts_with("pci:v000010ECd000052") => Some("card"),
            ("01", _) => Some("storage"),
            _ => None,
        };
    }
    let has = |class: &str| device.names.iter().any(|name| code(name, "ic") == class);
    if has("0E") {
        return Some("camera");
    }
    if device.names.iter().any(|name| name.contains("icE0isc01ip01")) {
        return Some("bluetooth");
    }
    if has("07") {
        return Some("printer");
    }
    if has("01") {
        return Some("sound");
    }
    if has("FF") {
        if has_word(&device.name, &["fingerprint"]) || known_by(&device.names).contains(&"libfprint-2-2") {
            return Some("fingerprint");
        }
        if has_word(&device.name, &["802.11", "wireless", "wlan", "wi-fi", "wifi"]) {
            return Some("wifi");
        }
    }
    None
}

/// The camera part of Intel processors since 2020. The picture is made by a program, not by the driver.
fn is_new_camera(device: &Device) -> bool {
    const IPU6: [&str; 6] = ["9A19", "4E19", "465D", "462E", "A75D", "7D19"];
    device.driver.as_deref() == Some("intel-ipu6")
        || device.names.iter().any(|name| IPU6.iter().any(|number| name.starts_with(&format!("pci:v00008086d0000{number}"))))
}

/// The kind of part that a firmware file is for, when the kernel does not name a device we know.
fn kind_of_file(file: &str) -> &'static str {
    let start = |starts: &[&str]| starts.iter().any(|start| file.starts_with(start));
    if start(&["intel/ibt", "rtl_bt/", "qca/", "ar3k/", "mediatek/BT", "mediatek/mt7", "brcm/BCM"]) && !file.contains("WIFI") {
        "bluetooth"
    } else if start(&["i915/", "xe/", "amdgpu/", "radeon/", "nvidia/"]) {
        "graphics"
    } else if start(&["intel/", "cirrus/", "amd/sof", "ti/", "TAS", "TIAS"]) {
        "sound"
    } else if start(&["rtl_nic/", "tigon/", "bnx2", "e100/"]) {
        "wired"
    } else {
        "wifi"
    }
}

fn is_same_device(device: &Device, name: &str) -> bool {
    let slot = device.id.split_once(':').map_or("", |(_, slot)| slot);
    // "1-4:1.0" is a part of the USB device "1-4".
    slot == name || (device.id.starts_with("usb:") && name.split(':').next() == Some(slot))
}

/// The firmware files that this part did not get.
fn missing<'a>(computer: &'a Computer, device: &Device, kind: &str) -> Vec<&'a str> {
    let ours = |name: &str, file: &str| {
        is_same_device(device, name)
            || (kind_of_file(file) == kind && !computer.devices.iter().any(|other| is_same_device(other, name)))
    };
    computer.notes.missing.iter().filter(|(name, file)| ours(name, file)).map(|(_, file)| file.as_str()).collect()
}

/// The firmware package that helps, if there is one.
fn firmware(computer: &Computer, files: &[&str]) -> Option<Remedy> {
    let holders: Vec<_> = files.iter().filter_map(|file| holder_of(file)).collect();
    let new = holders.iter().find(|holder| !holder.newer && !computer.has_package(holder.package));
    let newer = || holders.iter().find(|holder| holder.newer);
    new.or_else(newer).map(|holder| Remedy::Firmware { package: holder.package.into(), newer: holder.newer })
}

/// The first two numbers of a kernel, such as 6 and 12.
fn numbers(kernel: &str) -> (u32, u32) {
    let mut parts = kernel.split(|sign: char| !sign.is_ascii_digit()).map(|part| part.parse().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

fn judge(computer: &Computer, device: &Device, kind: &'static str) -> (State, &'static str, Option<Remedy>) {
    let gives = device.roles.iter().any(|role| role == kind);
    let files = missing(computer, device, kind);
    let lists = known_by(&device.names);
    let old_kernel = lists.iter().filter_map(|list| list.strip_prefix("kernel ")).any(|newer| numbers(newer) > numbers(&computer.kernel));
    if let Some((_, by_hand)) = computer.blocked.iter().find(|(blocked, _)| blocked == kind) {
        let remedy = if kind == "wifi" { Remedy::WifiOn } else { Remedy::BluetoothOn };
        return if *by_hand { (State::Needs, "switch", None) } else { (State::Needs, "off", Some(remedy)) };
    }
    match kind {
        "graphics" if is_nvidia(device) && device.driver.as_deref() != Some("nvidia") => {
            return if computer.has_package("nvidia-kernel-dkms") {
                (State::Needs, if computer.notes.refused { "refused" } else { "restart" }, None)
            } else if lists.contains(&"nvidia-driver") {
                (State::Better, "nvidia", Some(Remedy::Nvidia))
            } else if lists.contains(&"nvidia-ended") {
                (State::Works, "nvidia-old", None)
            } else {
                (State::Works, "nvidia-new", None)
            };
        }
        "camera" if is_new_camera(device) => {
            if device.driver.is_some() {
                let has_program = computer.has_package("libspa-0.2-libcamera");
                return if has_program { (State::Works, "libcamera", None) } else { (State::Needs, "camera", Some(Remedy::Camera)) };
            }
        }
        "fingerprint" => return (State::Works, if lists.contains(&"libfprint-2-2") { "fingerprint" } else { "fingerprint-unknown" }, None),
        "printer" => {
            let ready = computer.has_package("cups-daemon");
            return if ready { (State::Works, "", None) } else { (State::Needs, "printing", Some(Remedy::Printing)) };
        }
        // Whatever has a driver here does its work. It has nothing to show for it.
        "storage" | "card" if device.driver.is_some() => return (State::Works, "", None),
        _ => {}
    }
    if gives {
        // Drivers ask for files that they can do without. Only what a package of Debian 13 would
        // bring is worth a word, and Bluetooth does nothing without its file.
        return match firmware(computer, &files) {
            Some(remedy @ Remedy::Firmware { newer: false, .. }) if kind == "bluetooth" => (State::Needs, "firmware", Some(remedy)),
            Some(remedy @ Remedy::Firmware { newer: false, .. }) => (State::Better, "firmware", Some(remedy)),
            _ => (State::Works, "", None),
        };
    }
    if let Some(remedy) = firmware(computer, &files) {
        return (State::Needs, "firmware", Some(remedy));
    }
    if let Some(file) = files.iter().find(|file| file.starts_with("b43")) {
        return (State::Needs, "b43", Some(Remedy::B43 { legacy: file.starts_with("b43legacy") }));
    }
    let is_broadcom = lists.contains(&"broadcom-sta-dkms");
    if is_broadcom && !computer.has_package("broadcom-sta-dkms") {
        return (State::Needs, "broadcom", Some(Remedy::Broadcom));
    }
    if computer.notes.refused && is_broadcom {
        return (State::Needs, "refused", None);
    }
    if old_kernel {
        return (State::Needs, "kernel", Some(Remedy::Kernel));
    }
    if !files.is_empty() {
        return (State::None, "no-firmware", None);
    }
    // There is a driver, but it did not make the part work. Often a start with the power off helps.
    let is_known = device.driver.is_some() || module_for(&computer.aliases, &device.names).is_some();
    (State::None, if is_known { "stuck" } else { "unknown" }, None)
}

pub fn parts(computer: &Computer) -> Vec<Part> {
    let mut all: Vec<Part> = Vec::new();
    for device in &computer.devices {
        let Some(kind) = kind_of(device) else { continue };
        let (state, why, remedy) = judge(computer, device, kind);
        // Nobody asks about a disk controller that works.
        if state == State::Works && ["storage", "card"].contains(&kind) {
            continue;
        }
        let (driver, version) = (device.driver.clone(), device.version.clone());
        all.push(Part { id: device.id.clone(), kind, name: device.name.clone(), state, why, remedy, driver, version });
    }
    // Firmware for something that is not a device of its own, such as the amplifier of the speakers.
    for (name, file) in &computer.notes.missing {
        let kind = kind_of_file(file);
        let is_ours = all.iter().any(|part| part.kind == kind) || computer.devices.iter().any(|device| is_same_device(device, name));
        if let Some(remedy) = firmware(computer, &[file]).filter(|_| !is_ours) {
            if !all.iter().any(|part| part.remedy.as_ref() == Some(&remedy)) {
                let id = format!("file:{file}");
                all.push(Part { id, kind, name: String::new(), state: State::Needs, why: "firmware", remedy: Some(remedy), driver: None, version: None });
            }
        }
    }
    all.sort_by_key(|part| KINDS.iter().position(|kind| *kind == part.kind));
    all
}

/// What would help, each thing once, and the most important first.
pub fn remedies(parts: &[Part]) -> Vec<Remedy> {
    let mut all: Vec<Remedy> = Vec::new();
    for state in [State::Needs, State::Better] {
        for remedy in parts.iter().filter(|part| part.state == state).filter_map(|part| part.remedy.clone()) {
            if !all.contains(&remedy) {
                all.push(remedy);
            }
        }
    }
    all
}

pub fn view(parts: &[Part]) -> Value {
    let part = |part: &Part| {
        json!({
            "id": part.id, "kind": part.kind, "name": part.name, "why": part.why,
            "state": match part.state { State::Works => "works", State::Better => "better", State::Needs => "needs", State::None => "none" },
            "driver": part.driver, "version": part.version,
            "remedy": part.remedy.as_ref().map(Remedy::word), "asks": part.remedy.as_ref().is_some_and(Remedy::asks),
            "megabytes": part.remedy.as_ref().map(Remedy::megabytes),
        })
    };
    parts.iter().map(part).collect::<Vec<_>>().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Computers as they are sold, written down from the public lists of Linux users.
    const COMPUTERS: &str = include_str!("../data/test-computers.json");

    #[test]
    fn real_computers_are_judged_well() {
        let computers: Value = serde_json::from_str(COMPUTERS).unwrap();
        for about in computers.as_array().unwrap() {
            let name = about["computer"].as_str().unwrap();
            let parts = parts(&Computer::from_notes(about));
            let seen: Vec<String> = parts
                .iter()
                .map(|part| {
                    let remedy = part.remedy.as_ref().map(|remedy| format!("-> {}", remedy.word())).unwrap_or_default();
                    let words = [format!("{}:", part.kind), format!("{:?}", part.state).to_lowercase(), part.why.into(), remedy];
                    words.into_iter().filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
                })
                .collect();
            let expected: Vec<&str> = about["expect"].as_array().unwrap().iter().map(|line| line.as_str().unwrap()).collect();
            assert_eq!(seen, expected, "{name}");
        }
    }

    #[test]
    fn every_remedy_has_one_word() {
        let firmware = |newer| Remedy::Firmware { package: "firmware-iwlwifi".into(), newer };
        let all = [
            firmware(false), firmware(true), Remedy::Kernel, Remedy::Broadcom, Remedy::B43 { legacy: false }, Remedy::B43 { legacy: true },
            Remedy::Nvidia, Remedy::Camera, Remedy::Printing, Remedy::WifiOn, Remedy::BluetoothOn,
        ];
        for remedy in all {
            assert_eq!(Remedy::read(&remedy.word()), Some(remedy));
        }
        for word in ["", "firmware:", "firmware:chromium", "firmware:firmware-iwlwifi -o x", "newer:firmware-zd1211", "nvidia; reboot"] {
            assert_eq!(Remedy::read(word), None, "{word}");
        }
    }

    #[test]
    fn codes_of_devices_are_read() {
        let name = "pci:v00008086d00009D2Fsv00001028sd000007A0bc0Csc03i30";
        assert_eq!((code(name, "bc"), code(name, "sc")), ("0C", "03"));
        assert_eq!(code("usb:v0BDAp5520d0001dcEFdsc02dp01ic0Eisc01ip00in00", "ic"), "0E");
        assert_eq!(code("acpi:PNP0C50:", "ic"), "");
    }
}
