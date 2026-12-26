//! Phones in Files. One that is plugged in shows its pictures and files like a disk, and a linked
//! one also does it over Wi-Fi. disks.rs lists them together with the real disks.
//!
//! Small programs mount them: jmtpfs (Android), ifuse (iPhone, only its pictures and films, and
//! only for reading) and sshfs (over Wi-Fi). They run as services of the user, because they need
//! a right that the desktop itself has given up.

use crate::run::{run, Answer};
use crate::{disks, owner, safe};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Disks have smaller numbers.
pub const FIRST: u64 = 1_000_000;
const SAFE: &str = "nosuid,nodev,noexec";
const GONE: &str = "This phone is no longer available";

#[derive(Clone, Debug, PartialEq)]
enum Way {
    /// The numbers of the bus and of the device on it.
    Android(u32, u32),
    Apple,
    Wifi { from: String, port: u16, password: String },
}

#[derive(Clone, Debug)]
struct Phone {
    id: u64,
    /// The plug in /sys and its number, or the linked device.
    key: String,
    name: String,
    way: Way,
    /// ready, opening or closed
    state: &'static str,
    note: Option<String>,
    /// The number of its file system while it is mounted.
    device: Option<u64>,
}

struct All {
    phones: Vec<Phone>,
    last: u64,
}

static ALL: Mutex<All> = Mutex::new(All { phones: Vec::new(), last: FIRST });

fn with<T>(work: impl FnOnce(&mut All) -> T) -> T {
    work(&mut ALL.lock().unwrap())
}

fn folder() -> PathBuf {
    let run = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(|| PathBuf::from("/run/user/1000"), PathBuf::from);
    run.join("universal-os-phones")
}

impl Phone {
    fn place(&self) -> PathBuf {
        folder().join(self.id.to_string())
    }

    fn unit(&self) -> String {
        format!("universal-os-phone-{}", self.id)
    }

    fn view(&self) -> Value {
        let is_ready = self.state == "ready";
        json!({
            "id": self.id, "name": self.name, "size": 0, "state": self.state, "note": self.note, "disc": false, "phone": true,
            "root": is_ready.then(|| self.place().to_string_lossy().into_owned()), "readOnly": self.way == Way::Apple,
        })
    }
}

/* ---------- What disks.rs asks ---------- */

pub fn view() -> Vec<Value> {
    with(|all| all.phones.iter().map(Phone::view).collect())
}

fn find(id: u64) -> Answer<Phone> {
    with(|all| all.phones.iter().find(|phone| phone.id == id).cloned()).ok_or_else(|| GONE.into())
}

pub fn root(id: u64) -> Answer<PathBuf> {
    let phone = find(id)?;
    let place = phone.place();
    // Without the phone this is an empty folder in memory.
    let is_there = phone.device.is_some() && place.metadata().ok().map(|about| about.dev()) == phone.device;
    if is_there { Ok(place) } else { Err(GONE.into()) }
}

pub fn open(id: u64) -> Answer<Value> {
    let phone = find(id)?;
    if phone.state != "ready" {
        mount(&phone)?;
    }
    Ok(id.into())
}

pub fn eject(id: u64) -> Answer<Value> {
    let phone = find(id)?;
    unmount(&phone);
    with(|all| match phone.way {
        // It is still plugged in, and a click opens it again.
        Way::Android(..) | Way::Apple => change(all, id, "closed", None),
        Way::Wifi { .. } => all.phones.retain(|phone| phone.id != id),
    });
    disks::again();
    Ok(json!({ "disc": false }))
}

/* ---------- Mounting ---------- */

fn change(all: &mut All, id: u64, state: &'static str, note: Option<String>) {
    if let Some(phone) = all.phones.iter_mut().find(|phone| phone.id == id) {
        (phone.state, phone.note) = (state, note);
        if state != "ready" {
            phone.device = None;
        }
    }
}

fn device_of(place: &Path) -> Option<u64> {
    let own = place.metadata().ok()?.dev();
    (own != place.parent()?.metadata().ok()?.dev()).then_some(own)
}

/// The program that mounts a phone, with everything it needs to know.
fn command(way: &Way, place: &str) -> Vec<String> {
    let words = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect();
    match way {
        Way::Android(bus, device) => words(&["jmtpfs", "-f", &format!("-device={bus},{device}"), "-o", SAFE, place]),
        Way::Apple => words(&["ifuse", "-f", "-o", &format!("ro,{SAFE}"), place]),
        Way::Wifi { from, port, .. } => words(&[
            "sshfs", "-f", "-p", &port.to_string(), "-o",
            // The phone makes a new password every time and tells it over the encrypted link. Its
            // key is not known before.
            &format!("password_stdin,StrictHostKeyChecking=no,UserKnownHostsFile=/dev/null,HostKeyAlgorithms=+ssh-rsa,ServerAliveInterval=15,{SAFE}"),
            from, place,
        ]),
    }
}

/// The program as a service of the user. The words of a command can be read by every account of the
/// computer, so a password comes in a file that only this one can read.
fn service(phone: &Phone, place: &Path, input: &Path) -> Answer<Vec<String>> {
    let mut args = vec!["--user".to_owned(), "--quiet".into(), "--collect".into(), "--expand-environment=no".into(), format!("--unit={}", phone.unit()), "--property=TimeoutStopSec=5".into()];
    if let Way::Wifi { password, .. } = &phone.way {
        safe::write(input, format!("{password}\n").as_bytes(), 0o600).map_err(|error| error.to_string())?;
        args.push(format!("--property=StandardInput=file:{}", input.display()));
    }
    args.extend(command(&phone.way, &place.to_string_lossy()));
    Ok(args)
}

fn mount(phone: &Phone) -> Answer<()> {
    let place = phone.place();
    fs::create_dir_all(&place).map_err(|error| error.to_string())?;
    unmount(phone);
    with(|all| change(all, phone.id, "opening", None));
    disks::again();
    let input = folder().join(format!("{}.in", phone.id));
    let started = service(phone, &place, &input).and_then(|args| run("systemd-run", &args.iter().map(String::as_str).collect::<Vec<_>>(), 15));
    let end = Instant::now() + Duration::from_secs(25);
    let mut device = None;
    while started.is_ok() && Instant::now() < end && device.is_none() {
        std::thread::sleep(Duration::from_millis(250));
        device = device_of(&place);
        if device.is_none() && run("systemctl", &["--user", "is-active", "--quiet", &phone.unit()], 5).is_err() {
            break;
        }
    }
    // The program has read it by now, or has ended.
    let _ = fs::remove_file(&input);
    // A locked phone says that it is there, and shows nothing.
    let is_empty = || fs::read_dir(&place).map_or(true, |mut inside| inside.next().is_none());
    let note = match (&phone.way, device) {
        (Way::Android(..), Some(_)) if is_empty() => Some("Unlock the phone, choose “File transfer” in its message about USB, and open it here again."),
        (_, Some(_)) => None,
        (Way::Apple, None) => Some("Unlock the iPhone, tap “Trust” on it, and open it here again."),
        (Way::Android(..), None) => Some("The phone did not open. Unlock it, choose “File transfer” in its message about USB, and try again."),
        (Way::Wifi { .. }, None) => Some("The phone did not open its files over Wi-Fi."),
    };
    if note.is_some() {
        unmount(phone);
    }
    with(|all| {
        change(all, phone.id, if note.is_some() { "closed" } else { "ready" }, note.map(str::to_owned));
        if let Some(phone) = all.phones.iter_mut().find(|other| other.id == phone.id).filter(|phone| phone.state == "ready") {
            phone.device = device;
        }
    });
    disks::again();
    note.map_or(Ok(()), |note| Err(note.to_owned()))
}

fn unmount(phone: &Phone) {
    // The program takes its folder away when it ends.
    let _ = run("systemctl", &["--user", "stop", &phone.unit()], 10);
    let _ = fs::remove_dir(phone.place());
    let _ = fs::create_dir_all(phone.place());
}

/* ---------- Phones on a plug ---------- */

/// Looks at the plugs of the computer: a phone says about itself how its files are read.
fn plugged_in(folder: &Path) -> Vec<(String, String, Way)> {
    let read = |path: PathBuf| fs::read_to_string(path).unwrap_or_default().trim().to_owned();
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let plug = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let get = |key: &str| read(plug.join(key));
        let (Ok(bus), Ok(device)) = (get("busnum").parse(), get("devnum").parse()) else { continue };
        let is_apple = get("idVendor") == "05ac" && u32::from_str_radix(&get("idProduct"), 16).is_ok_and(|product| (0x12a0..=0x12af).contains(&product));
        let parts = fs::read_dir(&plug).into_iter().flatten().flatten().map(|part| part.path()).filter(|part| part.join("bInterfaceClass").exists());
        let is_android = !is_apple && parts.into_iter().any(|part| {
            let get = |key: &str| read(part.join(key));
            get("interface") == "MTP" || (get("bInterfaceClass"), get("bInterfaceSubClass"), get("bInterfaceProtocol")) == ("06".into(), "01".into(), "01".into())
        });
        let way = match (is_apple, is_android) {
            (true, _) => Way::Apple,
            (_, true) => Way::Android(bus, device),
            _ => continue,
        };
        let label = disks::plain(&get("product"));
        let label = if label.is_empty() { if is_apple { "iPhone" } else { "Phone" }.to_owned() } else { label };
        found.push((format!("{name} {bus} {device}"), label, way));
    }
    found.sort_by(|one, two| one.0.cmp(&two.0));
    found
}

/// Reads the plugs again, and opens what is new.
fn look() {
    let found = plugged_in(Path::new("/sys/bus/usb/devices"));
    let (gone, new) = with(|all| {
        let is_here = |phone: &Phone| matches!(phone.way, Way::Wifi { .. }) || found.iter().any(|(key, ..)| *key == phone.key);
        let gone: Vec<Phone> = all.phones.iter().filter(|phone| !is_here(phone)).cloned().collect();
        all.phones.retain(is_here);
        let mut new = Vec::new();
        for (key, name, way) in found {
            // An older phone without a word about it can be a camera too, and it opens the same way.
            if !all.phones.iter().any(|phone| phone.key == key) {
                all.last += 1;
                new.push(Phone { id: all.last, key, name, way, state: "opening", note: None, device: None });
            }
        }
        all.phones.extend(new.iter().cloned());
        (gone, new)
    });
    for phone in &gone {
        unmount(phone);
        let _ = fs::remove_dir(phone.place());
    }
    if !gone.is_empty() || !new.is_empty() {
        disks::again();
    }
    for phone in new {
        std::thread::spawn(move || {
            owner::wait_until_open();
            let _ = mount(&phone);
        });
    }
}

/// Follows the plugs for as long as the desktop runs. The kernel tells about every change.
pub fn listen() {
    let Ok(socket) = disks::news() else { return };
    look();
    loop {
        disks::hear_of(&socket, None, b"SUBSYSTEM=usb");
        while disks::hear_of(&socket, Some(700), b"SUBSYSTEM=usb") {}
        look();
    }
}

/* ---------- Phones over Wi-Fi ---------- */

/// A linked phone opened its files. What it says about them comes from the phone, so it is checked.
fn read_offer(about: &Value) -> Answer<(String, String, Way)> {
    let text = |key: &str| about[key].as_str().unwrap_or_default();
    if !text("error").is_empty() {
        return Err(text("error").to_owned());
    }
    let user = Some(text("user")).filter(|user| (1..=40).contains(&user.len()) && user.bytes().all(|letter| letter.is_ascii_alphanumeric())).ok_or(GONE)?;
    let path = Some(text("path")).filter(|path| path.starts_with('/') && path.len() < 500 && !path.chars().any(char::is_control)).ok_or(GONE)?;
    let address: std::net::Ipv4Addr = text("address").parse().map_err(|_| GONE)?;
    let port = about["port"].as_u64().and_then(|port| u16::try_from(port).ok()).filter(|port| *port >= 1024).ok_or(GONE)?;
    let password = Some(text("password")).filter(|password| password.len() < 200 && !password.chars().any(char::is_control)).ok_or(GONE)?;
    let way = Way::Wifi { from: format!("{user}@{address}:{path}"), port, password: password.to_owned() };
    Ok((format!("wifi {}", text("device")), disks::plain(text("name")), way))
}

/// Returns the number under which Files shows it.
pub fn open_wifi(about: &Value) -> Answer<Value> {
    let (key, name, way) = read_offer(about)?;
    let old = with(|all| all.phones.iter().find(|phone| phone.key == key).cloned());
    if let Some(old) = old {
        unmount(&old);
        with(|all| all.phones.retain(|phone| phone.id != old.id));
    }
    let phone = with(|all| {
        all.last += 1;
        let phone = Phone { id: all.last, key, name, way, state: "opening", note: None, device: None };
        all.phones.push(phone.clone());
        phone
    });
    mount(&phone).inspect_err(|_| {
        with(|all| all.phones.retain(|other| other.id != phone.id));
        disks::again();
    })?;
    Ok(phone.id.into())
}

/// The phone left, and with it the way to its files.
pub fn close_wifi(device: &str) {
    let key = format!("wifi {device}");
    let phone = with(|all| all.phones.iter().position(|phone| phone.key == key).map(|at| all.phones.remove(at)));
    if let Some(phone) = phone {
        unmount(&phone);
        disks::again();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_password_of_a_phone_is_no_word_of_a_command() {
        let input = std::env::temp_dir().join(format!("uos-phone-in-{}", std::process::id()));
        let way = Way::Wifi { from: "kdeconnect@192.0.2.7:/storage".into(), port: 1739, password: "Zk3 ${x}".into() };
        let phone = Phone { id: 7, key: "a".into(), name: "Pixel".into(), way, state: "closed", note: None, device: None };
        let words = service(&phone, Path::new("/run/x/7"), &input).unwrap().join(" ");
        assert!(!words.contains("Zk3") && !words.contains(&crate::files::base64(b"Zk3 ${x}\n")), "{words}");
        assert!(words.contains(&format!("StandardInput=file:{}", input.display())));
        assert_eq!(fs::read_to_string(&input).unwrap(), "Zk3 ${x}\n");
        assert_eq!(input.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        fs::remove_file(input).unwrap();
        let phone = Phone { way: Way::Apple, ..phone };
        assert!(!service(&phone, Path::new("/run/x/7"), Path::new("/nowhere/in")).unwrap().join(" ").contains("StandardInput"));
    }

    #[test]
    fn phones_are_found_on_their_plugs() {
        let folder = std::env::temp_dir().join(format!("uos-plugs-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let path = folder.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("{text}\n")).unwrap();
        };
        for (plug, vendor, product, name) in [("1-1", "18d1", "4ee1", "Pixel 9"), ("1-2", "05ac", "12a8", "iPhone"), ("1-3", "05ac", "024f", "Keyboard"), ("1-4", "054c", "0000", "")] {
            write(&format!("{plug}/idVendor"), vendor);
            write(&format!("{plug}/idProduct"), product);
            write(&format!("{plug}/product"), name);
            write(&format!("{plug}/busnum"), "1");
            write(&format!("{plug}/devnum"), &plug[2..]);
        }
        write("1-1/1-1:1.0/bInterfaceClass", "ff");
        write("1-1/1-1:1.0/interface", "MTP");
        write("1-3/1-3:1.0/bInterfaceClass", "03");
        write("1-4/1-4:1.0/bInterfaceClass", "06");
        write("1-4/1-4:1.0/bInterfaceSubClass", "01");
        write("1-4/1-4:1.0/bInterfaceProtocol", "01");
        write("1-1:1.0/bInterfaceClass", "06");
        let found = plugged_in(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found, [
            ("1-1 1 1".into(), "Pixel 9".into(), Way::Android(1, 1)),
            ("1-2 1 2".into(), "iPhone".into(), Way::Apple),
            ("1-4 1 4".into(), "Phone".into(), Way::Android(1, 4)),
        ]);
    }

    #[test]
    fn a_phone_cannot_slip_anything_into_the_command() {
        let offer = json!({ "device": "a", "name": "Phone", "address": "192.168.1.7", "port": 1740, "user": "kdeconnect", "password": "x y", "path": "/storage/emulated/0" });
        let (_, _, way) = read_offer(&offer).unwrap();
        let command = command(&way, "/run/x");
        assert_eq!(&command[command.len() - 2..], ["kdeconnect@192.168.1.7:/storage/emulated/0", "/run/x"]);
        assert!(!command.join(" ").contains("x y"), "the password is no argument");
        for (key, bad) in [("user", json!("-oProxyCommand=x")), ("address", json!("x.example")), ("path", json!("a")), ("path", json!("/a\nb")), ("port", json!(22)), ("password", json!("a\nb"))] {
            let mut offer = offer.clone();
            offer[key] = bad;
            assert!(read_offer(&offer).is_err(), "{key}");
        }
        assert_eq!(read_offer(&json!({ "error": "No permission" })), Err("No permission".into()));
    }
}
