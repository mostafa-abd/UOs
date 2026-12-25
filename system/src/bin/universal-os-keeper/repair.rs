//! Brings drivers and firmware that the computer needs. What may be installed is a fixed list here,
//! and only what drivers.rs suggests for this computer is taken from it. The version of now is kept
//! before, and a start that never shows the desktop is followed by a start of that version.

use crate::drivers::{parts, remedies, Part, Remedy, State};
use crate::hardware::{has_secure_boot, Computer, Notes, NOTES};
use crate::run::{run, run_with, words_of, Answer};
use crate::update::{self, Server};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

const STATE: &str = "/var/lib/universal-os/drivers.json";
const SOURCES: &str = "/etc/apt/sources.list.d/universal-os-drivers.sources";
const NVIDIA_OPTIONS: &str = "/etc/modprobe.d/universal-os-nvidia.conf";
const PINS: &str = "/etc/apt/preferences.d/universal-os-drivers.pref";
/// These two are seen by every version of the system. The first is there while new drivers have not
/// shown a desktop yet, and the second names those that never did.
const TRIAL: &str = "/boot/universal-os/trial";
const FAILED: &str = "/boot/universal-os/failed-drivers";
/// Read by /etc/grub.d/09_universal-os.
const MENU_NOTES: &str = "/boot/grub/grubenv";
/// dkms signs the drivers that it builds with this key.
const KEY: &str = "/var/lib/dkms/mok.pub";
pub const UNIT: &str = "universal-os-drivers.service";
const HOUR: u64 = 3600;
/// So long a new driver may need to show the desktop. A slow computer needs about one minute.
const PATIENCE: Duration = Duration::from_secs(4 * 60);

/* ---------- What is known ---------- */

fn read_state() -> Value {
    update::read_state_in(Path::new(STATE))
}

fn note(changes: Value) {
    if let Err(error) = update::note_in(Path::new(STATE), changes) {
        eprintln!("The state of the drivers was not saved: {error}");
    }
}

fn words(list: &Value) -> Vec<String> {
    list.as_array().into_iter().flatten().filter_map(|word| word.as_str().map(str::to_owned)).collect()
}

fn known(list: &Value) -> Vec<Remedy> {
    words(list).iter().filter_map(|word| Remedy::read(word)).collect()
}

fn failed() -> Vec<String> {
    fs::read_to_string(FAILED).unwrap_or_default().lines().map(str::to_owned).collect()
}

fn is_automatic(state: &Value) -> bool {
    state["automatic"] != false
}

pub fn state() -> Value {
    let state = read_state();
    let running = update::is_unit_running(UNIT);
    let when_done = |key: &str| if running { Value::Null } else { state[key].clone() };
    json!({
        "running": running,
        "step": if running { state["step"].clone() } else { Value::Null },
        "error": when_done("error"),
        "automatic": is_automatic(&state),
        "done": words(&state["done"]),
        "failed": failed(),
        "restart": state["boot"].as_str().is_some_and(|boot| boot == update::boot_id()),
        // A code that is still to be typed after the next start.
        "code": if needs_key() { state["code"].clone() } else { Value::Null },
        "needsKey": needs_key(),
        "firmware": { "looked": state["looked"], "devices": state["firmware"] },
    })
}

pub fn set_automatic(on: bool) {
    note(json!({ "automatic": on }));
}

/* ---------- What to do ---------- */

fn start(job: Value) -> Answer<()> {
    if update::is_unit_running(UNIT) || update::is_running() {
        return Err("The system is being changed right now. Try again when it is done".into());
    }
    note(json!({ "job": job, "error": null, "step": "check" }));
    run("systemctl", &["start", "--no-block", UNIT], 20).map(drop)
}

/// The user chose these. Only what helps this computer is accepted.
pub fn fix(asked: &Value) -> Answer<()> {
    let computer = Computer::look(Path::new("/"));
    let mut allowed = remedies(&parts(&computer));
    // A printer can be in the network, where nothing sees it before this is installed.
    allowed.push(Remedy::Printing);
    let asked = known(asked);
    if asked.is_empty() || asked.iter().any(|remedy| remedy.is_switch() || !allowed.contains(remedy)) {
        return Err("This computer does not need that".into());
    }
    // Whoever asks again wants to try it once more.
    let failed: Vec<String> = failed().into_iter().filter(|word| !asked.iter().any(|remedy| remedy.word() == *word)).collect();
    write_failed(&failed)?;
    start(json!({ "fix": asked.iter().map(Remedy::word).collect::<Vec<_>>() }))
}

/// Firmware of the computer itself, such as the UEFI. Without a device it only looks what there is.
pub fn computer_firmware(device: &str) -> Answer<()> {
    if device.is_empty() {
        return start(json!({ "look": true }));
    }
    let listed = read_state()["firmware"].as_array().into_iter().flatten().any(|item| item["id"] == device);
    if !listed || !is_device_id(device) {
        return Err("There is no new firmware for this".into());
    }
    start(json!({ "device": device }))
}

fn is_device_id(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|letter| letter.is_ascii_hexdigit())
}

/// What is done without a question: free drivers and firmware from Debian, and not twice what
/// did not start.
fn by_itself(parts: &[Part], failed: &[String]) -> Vec<Remedy> {
    let mut all = remedies(parts);
    all.retain(|remedy| !remedy.asks() && !remedy.is_switch() && !failed.contains(&remedy.word()));
    all
}

/// The firmware that parts of this maker load. A newer kernel often asks for a newer one.
fn firmware_of_makers(computer: &Computer) -> Vec<&'static str> {
    let makers = [
        ("8086", "firmware-iwlwifi"), ("8086", "firmware-intel-graphics"), ("8086", "firmware-misc-nonfree"), ("1002", "firmware-amd-graphics"),
        ("14C3", "firmware-mediatek"), ("10EC", "firmware-realtek"), ("168C", "firmware-atheros"), ("17CB", "firmware-atheros"),
        ("14E4", "firmware-brcm80211"),
    ];
    let has = |maker: &str| {
        let start = format!("pci:v0000{maker}");
        computer.devices.iter().any(|device| device.names.iter().any(|name| name.starts_with(&start)))
    };
    makers.iter().filter(|(maker, package)| has(maker) && computer.has_package(package)).map(|(_, package)| *package).collect()
}

/// Everything that can ever be installed here.
fn packages(remedy: &Remedy, computer: &Computer) -> Vec<String> {
    // Drivers that are built on this computer, and the key that Secure Boot asks for.
    const BUILT: [&str; 4] = ["linux-headers-amd64", "dkms", "openssl", "mokutil"];
    let fixed: Vec<&str> = match remedy {
        Remedy::Firmware { package, .. } => vec![package.as_str()],
        Remedy::Kernel => [&["linux-image-amd64"], &firmware_of_makers(computer)[..]].concat(),
        Remedy::Broadcom => [&["broadcom-sta-dkms"], &BUILT[..]].concat(),
        Remedy::B43 { legacy: false } => vec!["firmware-b43-installer"],
        Remedy::B43 { legacy: true } => vec!["firmware-b43legacy-installer"],
        // Without the parts for X11, which this system does not have.
        Remedy::Nvidia => [
            &["nvidia-kernel-dkms", "nvidia-driver-libs", "nvidia-driver-bin", "nvidia-vulkan-icd", "nvidia-smi", "libnvidia-egl-gbm1",
              "libnvidia-egl-wayland1", "libnvidia-allocator1"],
            &BUILT[..],
        ]
        .concat(),
        Remedy::Camera => vec!["libcamera-ipa", "libspa-0.2-libcamera"],
        Remedy::Printing => vec!["cups", "cups-client", "cups-filters", "ipp-usb", "avahi-daemon", "libnss-mdns"],
        Remedy::WifiOn | Remedy::BluetoothOn => vec![],
    };
    fixed.into_iter().map(str::to_owned).collect()
}

/// Whether the computer may not start with it. Then its first start is a trial.
fn is_deep(remedy: &Remedy) -> bool {
    matches!(remedy, Remedy::Kernel | Remedy::Nvidia | Remedy::Broadcom)
}

/// The places of Debian that these need, for apt. Empty if the usual ones are enough.
fn sources(all: &[Remedy]) -> String {
    let place = |uri: &str, suites: &str, components: &str| {
        format!("\nTypes: deb\nURIs: {uri}\nSuites: {suites}\nComponents: {components}\nSigned-By: /usr/share/keyrings/debian-archive-keyring.pgp\n")
    };
    let mut text = String::new();
    if all.iter().any(|remedy| matches!(remedy, Remedy::Broadcom | Remedy::B43 { .. } | Remedy::Nvidia)) {
        text += &place("http://deb.debian.org/debian/", "trixie trixie-updates", "contrib non-free");
        text += &place("http://security.debian.org/debian-security/", "trixie-security", "contrib non-free");
    }
    if all.iter().any(|remedy| matches!(remedy, Remedy::Kernel | Remedy::Firmware { newer: true, .. })) {
        text += &place("http://deb.debian.org/debian/", "trixie-backports", "contrib non-free non-free-firmware");
    }
    if text.is_empty() { text } else { format!("# Written by Universal OS for the drivers of this computer.\n{text}") }
}

/// What may come from backports. Everything else there stays out, see universal-os-backports.pref.
fn pins(all: &[Remedy]) -> String {
    let mut names: Vec<String> = Vec::new();
    for remedy in all {
        match remedy {
            // Drivers that are built here have to fit the newer kernel.
            Remedy::Kernel => names.extend(
                ["linux", "linux-signed-amd64", "linux-base", "firmware-nonfree", "broadcom-sta", "nvidia-graphics-drivers"]
                    .map(|source| format!("src:{source}")),
            ),
            Remedy::Firmware { package, newer: true } => names.push(package.clone()),
            _ => {}
        }
    }
    if names.is_empty() {
        return String::new();
    }
    format!("Explanation: Written by Universal OS for the drivers of this computer.\nPackage: {}\nPin: release n=trixie-backports\nPin-Priority: 500\n", names.join(" "))
}

fn write_or_remove(file: &str, text: &str) -> Answer<()> {
    let result = if text.is_empty() { fs::remove_file(file) } else { fs::write(file, text) };
    match result {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!("{file}: {error}")),
        _ => Ok(()),
    }
}

/* ---------- The work ---------- */

/// Tries the new drivers without a restart. Only for parts that nothing else depends on.
fn wake(part: &Part) {
    let Some((bus, slot)) = part.id.split_once(':').filter(|_| ["wifi", "wired", "bluetooth"].contains(&part.kind)) else { return };
    let write = |file: String, text: &str| {
        if let Err(error) = fs::write(&file, text) {
            eprintln!("{file}: {error}");
        }
    };
    match bus {
        "pci" => {
            if let Some(driver) = &part.driver {
                write(format!("/sys/bus/pci/drivers/{driver}/unbind"), slot);
            }
            write("/sys/bus/pci/drivers_probe".into(), slot);
        }
        "usb" => {
            // As if it was taken out and put in again.
            write(format!("/sys/bus/usb/devices/{slot}/authorized"), "0");
            write(format!("/sys/bus/usb/devices/{slot}/authorized"), "1");
        }
        _ => {}
    }
}

/// Returns the name of the version from before, or None if there was nothing to install.
fn install(names: &[String]) -> Answer<Option<String>> {
    let options = update::options(&[Server::Debian])?;
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let args = |more: &[&'static str]| [&["--no-install-recommends"], more, &["install", "--"], &names[..]].concat();
    let why = |reason| format!("The drivers could not be downloaded ({reason})");
    if update::count(&update::apt(&options, &args(&["--simulate"]), 300).map_err(why)?) == 0 {
        return Ok(None);
    }
    update::has_space().map_err(|()| "There is not enough free space for the drivers")?;
    note(json!({ "step": "download" }));
    update::apt(&options, &args(&["--download-only"]), 6 * HOUR).map_err(why)?;
    // From here on, turning off the computer waits until this is done.
    unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    note(json!({ "step": "keep" }));
    let before = update::keep_now()?;
    note(json!({ "step": "install" }));
    let new: Vec<&str> = names.iter().filter(|name| !is_installed(name)).copied().collect();
    if let Err(reason) = update::apt(&options, &args(&[]), 4 * HOUR) {
        // A package that is half installed would stop all later updates.
        if !new.is_empty() {
            let _ = update::apt(&options, &[&["--purge", "remove", "--"], &new[..]].concat(), HOUR);
        }
        let _ = run("dpkg", &["--configure", "-a"], HOUR);
        return Err(format!("The drivers could not be installed ({reason})"));
    }
    let _ = update::apt(&[], &["clean"], 300);
    Ok(Some(before))
}

fn is_installed(name: &str) -> bool {
    Path::new("/var/lib/dpkg/info").join(format!("{name}.list")).exists()
}

/// The next start shows whether the computer still reaches the desktop.
fn begin_trial(before: &str, deep: &[&Remedy]) -> Answer<()> {
    let words: Vec<String> = deep.iter().map(|remedy| remedy.word()).collect();
    let text = json!({ "before": before, "boot": update::boot_id(), "fix": words }).to_string();
    fs::write(TRIAL, text).map_err(|error| error.to_string())?;
    if !Path::new(MENU_NOTES).exists() {
        run("grub-editenv", &[MENU_NOTES, "create"], 20)?;
    }
    run("grub-editenv", &[MENU_NOTES, "set", "uos_trial=1", &format!("uos_before={before}")], 20)?;
    run("update-grub", &[], 300).map(drop)
}

fn end_trial() {
    let _ = run("grub-editenv", &[MENU_NOTES, "unset", "uos_trial", "uos_before"], 20);
    let _ = fs::remove_file(TRIAL);
}

fn trial() -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(TRIAL).ok()?).ok()
}

fn write_failed(words: &[String]) -> Answer<()> {
    write_or_remove(FAILED, &words.iter().map(|word| format!("{word}\n")).collect::<String>())
}

/// The desktop is there: the page asked for the user. If this is the first time with new drivers,
/// they are good. If the version from before had to start, it becomes the normal one.
pub fn desktop_is_there() {
    let Some(trial) = trial().filter(|trial| trial["boot"] != update::boot_id().as_str()) else { return };
    if update::on_old_version() {
        let _ = run("systemctl", &["start", "--no-block", UNIT], 20);
    } else {
        end_trial();
        println!("The new drivers work: {}", trial["fix"]);
    }
}

/// Runs in the first start with new drivers, and starts again when no desktop comes.
pub fn watch_trial() {
    let end = std::time::Instant::now() + PATIENCE;
    while std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_secs(5));
        if !Path::new(TRIAL).exists() || update::on_old_version() {
            return;
        }
    }
    eprintln!("The new drivers did not show the desktop. The version from before starts now");
    let _ = run("systemctl", &["reboot"], 60);
}

/// Makes the version from before the drivers the normal one, and remembers what did not work.
fn give_back(trial: &Value) -> Answer<()> {
    let mut all = failed();
    all.extend(words(&trial["fix"]).into_iter().filter(|word| !all.contains(word)).collect::<Vec<_>>());
    write_failed(&all)?;
    // Updates go on. It was not them that did not work.
    update::back_to(trial["before"].as_str().unwrap_or_default(), false)?;
    end_trial();
    Ok(())
}

fn bring(chosen: &[Remedy], computer: &Computer, all: &[Part]) -> Answer<()> {
    let mut used = known(&read_state()["done"]);
    used.extend(chosen.iter().filter(|remedy| !used.contains(remedy)).cloned().collect::<Vec<_>>());
    let (old_sources, old_pins) = (fs::read_to_string(SOURCES).unwrap_or_default(), fs::read_to_string(PINS).unwrap_or_default());
    let result = write_or_remove(SOURCES, &sources(&used)).and_then(|()| write_or_remove(PINS, &pins(&used))).and_then(|()| {
        if !update::look(Server::Debian) {
            return Err("The servers with the drivers could not be reached".into());
        }
        let mut names: Vec<String> = Vec::new();
        for name in chosen.iter().flat_map(|remedy| packages(remedy, computer)) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        // The compositor needs the driver to set the picture itself, from the start on.
        let nvidia = if used.contains(&Remedy::Nvidia) { "# Written by Universal OS.\noptions nvidia-drm modeset=1 fbdev=1\n" } else { "" };
        write_or_remove(NVIDIA_OPTIONS, nvidia)?;
        install(&names)
    });
    let before = match result {
        Ok(before) => before,
        Err(reason) => {
            let _ = write_or_remove(SOURCES, &old_sources);
            let _ = write_or_remove(PINS, &old_pins);
            if chosen.contains(&Remedy::Nvidia) {
                let _ = write_or_remove(NVIDIA_OPTIONS, "");
            }
            return Err(reason);
        }
    };
    note(json!({ "done": used.iter().map(Remedy::word).collect::<Vec<_>>() }));

    let deep: Vec<&Remedy> = chosen.iter().filter(|remedy| is_deep(remedy)).collect();
    if let Some(before) = before.filter(|_| !deep.is_empty()) {
        begin_trial(&before, &deep)?;
        note(json!({ "boot": update::boot_id() }));
        if needs_key() {
            new_code()?;
        }
        return Ok(());
    }
    for part in all.iter().filter(|part| part.state == State::Needs && part.remedy.as_ref().is_some_and(|remedy| chosen.contains(remedy))) {
        wake(part);
    }
    // A radio needs a moment. What does not work now, will after a restart.
    std::thread::sleep(Duration::from_secs(8));
    let now = parts(&Computer::look(Path::new("/")));
    let is_awake = |old: &&Part| now.iter().any(|part| part.id == old.id && part.state == State::Works);
    let is_chosen = |part: &&Part| part.remedy.as_ref().is_some_and(|remedy| chosen.contains(remedy) && *remedy != Remedy::Printing);
    if !all.iter().filter(is_chosen).all(|part| is_awake(&part)) {
        note(json!({ "boot": update::boot_id() }));
    }
    Ok(())
}

/// The whole work of the service.
pub fn run_repair() -> bool {
    let _one = update::alone();
    if let Some(trial) = trial().filter(|_| update::on_old_version()) {
        let result = give_back(&trial);
        if let Err(reason) = &result {
            eprintln!("The version from before is not the normal one yet: {reason}");
        }
        return result.is_ok();
    }
    let job = read_state()["job"].clone();
    note(json!({ "job": null }));
    let result = if update::on_old_version() {
        Err("An older version of the system is running. Restart, or go back to it for good".into())
    } else if job["look"] == true {
        look_for_firmware()
    } else if let Some(device) = job["device"].as_str().filter(|device| is_device_id(device)) {
        update_firmware(device)
    } else {
        let computer = Computer::look(Path::new("/"));
        bring(&known(&job["fix"]), &computer, &parts(&computer))
    };
    finish(result)
}

/// After the updates, and once after installing: looks for problems and brings what is free.
pub fn run_automatic() {
    // Whoever went back to an older version wants no changes for a while.
    if !is_automatic(&read_state()) || update::is_waiting() || update::on_old_version() || trial().is_some() {
        return;
    }
    let _one = update::alone();
    let _ = write_notes();
    let computer = Computer::look(Path::new("/"));
    let all = parts(&computer);
    let chosen = by_itself(&all, &failed());
    if chosen.is_empty() {
        return;
    }
    println!("Drivers: {:?}", chosen.iter().map(Remedy::word).collect::<Vec<_>>());
    finish(bring(&chosen, &computer, &all));
}

fn finish(result: Answer<()>) -> bool {
    note(json!({ "step": null, "error": result.as_ref().err() }));
    if let Err(reason) = &result {
        eprintln!("{reason}");
    }
    result.is_ok()
}

/// What only root may read, for everybody: which drivers did not get their firmware.
pub fn write_notes() -> Answer<()> {
    let file = Path::new("/").join(NOTES);
    let say = |error: std::io::Error| error.to_string();
    fs::create_dir_all(file.parent().unwrap()).map_err(say)?;
    let draft = file.with_extension("new");
    fs::write(&draft, Notes::from_kernel().write().to_string()).map_err(say)?;
    fs::rename(&draft, &file).map_err(say)
}

/* ---------- Secure Boot ---------- */

/// True when Secure Boot would refuse the drivers that were built on this computer.
fn needs_key() -> bool {
    Path::new(KEY).exists() && has_secure_boot() && !words_of("mokutil", &["--test-key", KEY], 10).contains("already enrolled")
}

/// Hands the key to the firmware, which asks for this code at the next start. A person has to type
/// it there. No program can, and that is the point of Secure Boot.
pub fn new_code() -> Answer<()> {
    if !needs_key() {
        return Err("The key of this computer is known already".into());
    }
    let mut bytes = [0; 8];
    fs::File::open("/dev/urandom").and_then(|mut file| file.read_exact(&mut bytes)).map_err(|error| error.to_string())?;
    // Digits are on the same keys nearly everywhere. The firmware knows only the US keyboard.
    let code: String = bytes.iter().map(|byte| char::from(b'0' + byte % 10)).collect();
    run_with("mokutil", &["--import", KEY], Some(&format!("{code}\n{code}\n")), 30)?;
    note(json!({ "code": code, "boot": update::boot_id() }));
    Ok(())
}

/* ---------- Firmware of the computer itself ---------- */

fn look_for_firmware() -> Answer<()> {
    let has_program = Path::new("/usr/bin/fwupdmgr").exists();
    if !has_program {
        if !update::look(Server::Debian) {
            return Err("The servers could not be reached".into());
        }
        // It would look by itself every day. Here it works only when somebody asks.
        run("systemctl", &["mask", "fwupd-refresh.timer", "fwupd-refresh.service"], 30)?;
        install(&["fwupd".to_owned(), "fwupd-amd64-signed".to_owned()])?;
    }
    note(json!({ "step": "look" }));
    run("fwupdmgr", &["refresh", "--force"], 300).map_err(|reason| format!("The list of new firmware could not be loaded ({reason})"))?;
    // It says "failed" when there is nothing new.
    let found = parse_firmware(&words_of("fwupdmgr", &["get-updates", "--json"], 120));
    note(json!({ "firmware": found, "looked": update::now() }));
    Ok(())
}

fn parse_firmware(text: &str) -> Value {
    let answer: Value = serde_json::from_str(text).unwrap_or_default();
    let mut list = Vec::new();
    for device in answer["Devices"].as_array().into_iter().flatten() {
        let release = &device["Releases"][0];
        if let (Some(id), Some(new)) = (device["DeviceId"].as_str().filter(|id| is_device_id(id)), release["Version"].as_str()) {
            list.push(json!({
                "id": id, "name": device["Name"], "maker": device["Vendor"], "version": device["Version"], "new": new,
                "urgency": release["Urgency"], "bytes": release["Size"],
            }));
        }
    }
    list.into()
}

fn update_firmware(device: &str) -> Answer<()> {
    note(json!({ "step": "firmware" }));
    unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    run("fwupdmgr", &["update", device, "--assume-yes", "--no-reboot-check"], HOUR)
        .map_err(|reason| format!("The firmware was not installed ({reason}). The old one is still there"))?;
    let left: Vec<Value> = read_state()["firmware"].as_array().into_iter().flatten().filter(|item| item["id"] != device).cloned().collect();
    // Most of it is written while the computer starts.
    note(json!({ "firmware": left, "boot": update::boot_id() }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn firmware(package: &str, newer: bool) -> Remedy {
        Remedy::Firmware { package: package.into(), newer }
    }

    #[test]
    fn only_what_is_free_comes_by_itself() {
        let part = |state, remedy| Part {
            id: "pci:1".into(), kind: "wifi", name: String::new(), state, why: "", remedy: Some(remedy), driver: None, version: None,
        };
        let all = [
            part(State::Better, firmware("firmware-cirrus", false)), part(State::Better, Remedy::Nvidia), part(State::Needs, Remedy::Broadcom),
            part(State::Needs, Remedy::Kernel), part(State::Needs, Remedy::WifiOn), part(State::Needs, Remedy::Printing),
        ];
        assert_eq!(by_itself(&all, &[]), [Remedy::Kernel, firmware("firmware-cirrus", false)]);
        assert_eq!(by_itself(&all, &["kernel".into()]), [firmware("firmware-cirrus", false)]);
    }

    #[test]
    fn places_are_added_only_when_they_are_needed() {
        assert_eq!(sources(&[firmware("firmware-cirrus", false), Remedy::Printing]), "");
        assert_eq!(pins(&[Remedy::Nvidia, firmware("firmware-cirrus", false)]), "");
        let nvidia = sources(&[Remedy::Nvidia]);
        assert!(nvidia.contains("contrib non-free\n") && nvidia.contains("trixie-security") && !nvidia.contains("backports"));
        assert!(!sources(&[Remedy::Kernel]).contains("trixie-updates"));
        let text = pins(&[firmware("firmware-iwlwifi", true), Remedy::Kernel]);
        assert!(text.contains("Package: firmware-iwlwifi src:linux src:linux-signed-amd64 "));
        assert!(text.ends_with("Pin-Priority: 500\n"));
    }

    #[test]
    fn new_firmware_of_the_computer_is_read() {
        let id = "a45df35ac0e948ee180fe216a5f703f32dda163f";
        let text = json!({ "Devices": [
            { "DeviceId": id, "Name": "System Firmware", "Version": "1.8.0", "Releases": [{ "Version": "1.9.1", "Urgency": "high" }] },
            { "DeviceId": "--force", "Name": "x", "Releases": [{ "Version": "2" }] },
            { "DeviceId": id, "Name": "Nothing new" },
        ] });
        let list = parse_firmware(&text.to_string());
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!((&list[0]["name"], &list[0]["new"]), (&json!("System Firmware"), &json!("1.9.1")));
        assert_eq!(parse_firmware("No updates"), json!([]));
    }

    #[test]
    fn every_remedy_has_its_packages() {
        let computer = Computer::default();
        for remedy in [Remedy::Kernel, Remedy::Broadcom, Remedy::Nvidia, Remedy::Camera, Remedy::Printing, Remedy::B43 { legacy: true }] {
            assert!(!packages(&remedy, &computer).is_empty(), "{remedy:?}");
        }
        assert_eq!(packages(&firmware("firmware-libertas", false), &computer), ["firmware-libertas"]);
        assert!(packages(&Remedy::WifiOn, &computer).is_empty());
    }
}
