//! Disks that are plugged in: USB sticks, external disks, memory cards and discs.
//!
//! udisks2 mounts them. It runs as root and lets the person at the computer use such disks. The
//! kernel tells about every new disk, so nothing here looks again and again, and udisks2 does not
//! even start before there is a disk for it.
//!
//! Drives inside the computer are only shown when Windows made them for files, such as D and E. A
//! rule of polkit allows them to people who manage the computer. The drive of a Windows is not one of
//! them: that is found out by looking into it once, only for reading.
//!
//! An image of a disk is a file that udisks2 shows as a disk. It is always only read.

use crate::files;
use crate::labels;
use crate::owner;
use crate::phone::places;
use crate::run::{run, run_with, Answer};
use crate::servers;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::ffi::CString;
use std::fs;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const SERVICE: &str = "org.freedesktop.UDisks2";
const TOP: &str = "/org/freedesktop/UDisks2";
/// No program starts from a disk by itself, and links on it lead nowhere, for every app alike.
const SAFE: &str = "nosuid,nodev,noexec,nosymfollow";
/// udisks2 mounts below one of these. A disk that is mounted anywhere else belongs to the system.
const PLACES: [&str; 2] = ["/media/", "/run/media/"];

const UNKNOWN: &str = "This disk is empty, or its format is not supported here.";
const NOT_EJECTED: &str = "This disk was not ejected the last time, so it is read only here. Windows can check and repair it.";

const NOT_CLOSED: &str = "Windows did not close this drive completely, so its files can only be read here. To change them, start Windows, select “Restart” there, and then start Universal OS.";

/* ---------- What udisks2 knows ---------- */

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Files,
    Locked,
    Unknown,
}

/// How a disk leaves the computer after everything is written.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    PowerOff,
    /// The drive stays, and only what is in it goes.
    Eject,
    /// An image. The file stays, and the disk that it was is gone.
    Detach,
    Stay,
}

#[derive(Clone, Debug, PartialEq)]
struct Found {
    /// Another disk on the same plug has another key.
    key: String,
    block: String,
    drive: String,
    /// The drive, and when this disk came into it.
    visit: String,
    /// The encrypted partition behind it, once that is open.
    vault: Option<String>,
    name: String,
    /// The name was given to it, and is not the one of its maker.
    has_label: bool,
    kind: Kind,
    format: String,
    size: u64,
    places: Vec<PathBuf>,
    way: Way,
    disc: bool,
    /// The file behind it, when it is an image.
    image: Option<PathBuf>,
    /// A drive of Windows for files, inside the computer. It never leaves.
    inside: bool,
}

/// Paths and names come as bytes with a zero at the end.
fn bytes(value: &Value) -> Vec<u8> {
    value.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|byte| byte as u8).take_while(|byte| *byte != 0).collect()
}

pub fn path(value: &Value) -> PathBuf {
    PathBuf::from(std::ffi::OsStr::from_bytes(&bytes(value)))
}

impl Found {
    /// What this disk is known by the next time: the number that its format gave it.
    fn mark(&self) -> &str {
        self.key.rsplit(' ').next().unwrap_or_default()
    }

    /// The number that Windows shows for it: the last half of what is written in the drive.
    fn serial(&self) -> String {
        let digits: String = self.mark().chars().filter(char::is_ascii_hexdigit).collect();
        digits.get(digits.len().saturating_sub(8)..).unwrap_or_default().to_ascii_uppercase()
    }

    /// Its name, and for a drive inside the computer the letter that it had in Windows.
    fn shown(&self, letters: &Value) -> String {
        match letters[self.serial()].as_str().filter(|_| self.inside) {
            Some(letter) if self.has_label => format!("{} ({letter}:)", self.name),
            Some(letter) => format!("{letter}:"),
            None if self.inside && !self.has_label => format!("{} ({} GB)", self.name, self.size / 1_000_000_000),
            None => self.name.clone(),
        }
    }
}

pub struct Objects<'a>(pub &'a Value);

impl Objects<'_> {
    pub fn get(&self, object: &str, interface: &str, key: &str) -> &Value {
        &self.0[object][format!("{SERVICE}.{interface}")][key]["data"]
    }

    pub fn text(&self, object: &str, interface: &str, key: &str) -> &str {
        self.get(object, interface, key).as_str().unwrap_or_default().trim()
    }

    pub fn flag(&self, object: &str, interface: &str, key: &str) -> bool {
        self.get(object, interface, key).as_bool().unwrap_or(false)
    }

    pub fn has(&self, object: &str, interface: &str) -> bool {
        !self.0[object][format!("{SERVICE}.{interface}")].is_null()
    }

    pub fn blocks(&self) -> impl Iterator<Item = &str> {
        self.0.as_object().into_iter().flatten().map(|(object, _)| object.as_str()).filter(|object| self.has(object, "Block"))
    }

    /// The partition that holds the data: for an opened encrypted one, the partition itself.
    fn real<'b>(&'b self, block: &'b str) -> &'b str {
        match self.text(block, "Block", "CryptoBackingDevice") {
            "" | "/" => block,
            vault => vault,
        }
    }

    fn drive(&self, block: &str) -> Option<&str> {
        Some(self.text(self.real(block), "Block", "Drive")).filter(|drive| drive.len() > 1)
    }

    /// The whole image that a block belongs to, when this person has opened one. The system uses
    /// images too, and those are not shown.
    fn image<'b>(&'b self, block: &'b str) -> Option<&'b str> {
        let real = self.real(block);
        let mine = |block: &&str| {
            let by = self.get(block, "Loop", "SetupByUID").as_u64();
            by == Some(unsafe { libc::getuid() }.into()) && !bytes(self.get(block, "Loop", "BackingFile")).is_empty()
        };
        [real, self.text(real, "Partition", "Table")].into_iter().find(mine)
    }

    pub fn places(&self, block: &str) -> Vec<PathBuf> {
        self.get(block, "Filesystem", "MountPoints").as_array().into_iter().flatten().map(path).collect()
    }

    /// The system itself, or an installer, uses something on the drive of this block.
    fn is_of_system(&self, block: &str) -> bool {
        let ours = |place: &PathBuf| PLACES.iter().any(|start| place.starts_with(start));
        self.flag(block, "Swapspace", "Active") || !self.places(block).iter().all(ours)
    }
}

/// A name for people. A disk can hold any name, so nothing in it may move the cursor or break a line.
pub fn plain(name: &str) -> String {
    let odd = |letter: char| letter.is_control() || ('\u{202a}'..='\u{202e}').contains(&letter) || ('\u{2066}'..='\u{2069}').contains(&letter);
    name.chars().filter(|letter| !odd(*letter)).take(60).collect::<String>().trim().to_owned()
}

/// Smaller ones start Windows or repair it.
const LEAST_INSIDE: u64 = 1_000_000_000;
/// The formats that Windows gives to a drive for files.
const OF_WINDOWS: [&str; 2] = ["ntfs", "exfat"];

/// Reads the list of udisks2. `is_outside` tells whether a device, such as "sdb1", can be pulled out.
fn read(objects: &Value, is_outside: &dyn Fn(&str) -> bool) -> Vec<Found> {
    let all = Objects(objects);
    let system: HashSet<&str> = all.blocks().filter(|block| all.is_of_system(block)).filter_map(|block| all.drive(block)).collect();
    let mut drives: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for block in all.blocks() {
        if let Some(image) = all.image(block) {
            drives.entry(image).or_default().push(block);
            continue;
        }
        let device = path(all.get(all.real(block), "Block", "Device"));
        let device = device.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if let Some(drive) = all.drive(block).filter(|drive| !system.contains(drive) && is_outside(device)) {
            drives.entry(drive).or_default().push(block);
        }
    }

    let mut found = Vec::new();
    for (drive, blocks) in drives {
        let optical = all.flag(drive, "Drive", "Optical");
        let can_eject = all.flag(drive, "Drive", "Ejectable") && all.flag(drive, "Drive", "MediaRemovable");
        let image = all.has(drive, "Loop").then(|| path(all.get(drive, "Loop", "BackingFile")));
        let way = match () {
            () if image.is_some() => Way::Detach,
            () if optical && can_eject => Way::Eject,
            () if all.flag(drive, "Drive", "CanPowerOff") => Way::PowerOff,
            () if can_eject => Way::Eject,
            () => Way::Stay,
        };
        let visit = match &image {
            Some(file) => format!("{drive} {}", file.display()),
            None => format!("{drive} {}", all.get(drive, "Drive", "TimeMediaDetected")),
        };
        let make = |block: &str, kind: Kind| {
            let about = |key: &str| all.text(block, "Block", key);
            let (vendor, model) = (all.text(drive, "Drive", "Vendor"), all.text(drive, "Drive", "Model"));
            let model = if model.starts_with(vendor) { model.to_owned() } else { format!("{vendor} {model}") };
            let file = image.as_ref().and_then(|file| file.file_name()).map(|name| name.to_string_lossy().into_owned());
            let names = [plain(about("IdLabel")), plain(&file.unwrap_or(model)), if optical { "Disc" } else { "Disk" }.to_owned()];
            Found {
                key: format!("{block} {visit} {}", about("IdUUID")),
                block: block.to_owned(),
                drive: drive.to_owned(),
                visit: visit.clone(),
                vault: Some(all.real(block)).filter(|real| *real != block).map(str::to_owned),
                has_label: !names[0].is_empty(),
                name: names.into_iter().find(|name| !name.is_empty()).unwrap_or_default(),
                kind,
                format: about("IdType").to_owned(),
                size: all.get(block, "Block", "Size").as_u64().unwrap_or(0),
                places: all.places(block),
                way,
                disc: optical,
                image: image.clone(),
                inside: false,
            }
        };
        let is_files = |block: &str| all.text(block, "Block", "IdUsage") == "filesystem" && all.has(block, "Filesystem");
        // Images of discs also have parts, for computers that start from a stick. They hold the same.
        if image.is_some() && is_files(drive) {
            found.push(make(drive, Kind::Files));
            continue;
        }
        let before = found.len();
        for block in &blocks {
            if all.has(block, "PartitionTable") || all.flag(block, "Block", "HintIgnore") {
                continue;
            }
            let is_open = || blocks.iter().any(|other| other != block && all.real(other) == *block);
            match all.text(block, "Block", "IdUsage") {
                "filesystem" if is_files(block) => found.push(make(block, Kind::Files)),
                "crypto" if all.has(block, "Encrypted") && !is_open() => found.push(make(block, Kind::Locked)),
                _ => {}
            }
        }
        // Whether anything is in an image is known a moment later, see `open_image`.
        if image.is_some() {
            continue;
        }
        let size = |block: &&&str| all.get(block, "Block", "Size").as_u64().unwrap_or(0);
        if let Some(largest) = blocks.iter().max_by_key(size).filter(|block| found.len() == before && size(block) > 0) {
            found.push(make(largest, Kind::Unknown));
        }
    }
    found.extend(inside(&all, is_outside));
    found
}

/// The drives for files that Windows made inside the computer, also on the disk of the system.
fn inside(all: &Objects, is_outside: &dyn Fn(&str) -> bool) -> Vec<Found> {
    let is_one = |block: &&str| {
        let about = |key: &str| all.text(block, "Block", key);
        let device = path(all.get(block, "Block", "Device"));
        let device = device.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        // An open encrypted one has another device behind it, and an image a file.
        let is_plain = about("CryptoBackingDevice").len() <= 1 && !all.has(block, "Loop") && about("Drive").len() > 1;
        let is_open_elsewhere = !all.places(block).iter().all(|place| PLACES.iter().any(|start| place.starts_with(start)));
        OF_WINDOWS.contains(&about("IdType")) && all.has(block, "Filesystem") && !all.flag(block, "Block", "HintIgnore")
            && all.get(block, "Block", "Size").as_u64() >= Some(LEAST_INSIDE) && is_plain && !is_open_elsewhere && !is_outside(device)
    };
    let make = |block: &str| {
        let (drive, label) = (all.text(block, "Block", "Drive"), plain(all.text(block, "Block", "IdLabel")));
        let model = plain(all.text(drive, "Drive", "Model"));
        Found {
            key: format!("{block} {}", all.text(block, "Block", "IdUUID")),
            block: block.to_owned(),
            drive: drive.to_owned(),
            visit: block.to_owned(),
            vault: None,
            has_label: !label.is_empty(),
            name: [label, model, "Disk".into()].into_iter().find(|name| !name.is_empty()).unwrap_or_default(),
            kind: Kind::Files,
            format: all.text(block, "Block", "IdType").to_owned(),
            size: all.get(block, "Block", "Size").as_u64().unwrap_or(0),
            places: all.places(block),
            way: Way::Stay,
            disc: false,
            image: None,
            inside: true,
        }
    };
    all.blocks().filter(is_one).map(make).collect()
}

/// Whether a device can be pulled out while the computer runs. `place` is where it is in /sys.
fn can_be_pulled(place: &str, is_card: impl Fn(&str) -> bool) -> bool {
    let name = place.rsplit('/').next().unwrap_or_default();
    let on_usb = place.split('/').any(|part| part.strip_prefix("usb").is_some_and(|bus| !bus.is_empty() && bus.bytes().all(|b| b.is_ascii_digit())));
    // Memory that is soldered to the computer uses the same plug as a card.
    let card = place.contains("/mmc_host/") && place.split_once("/block/").is_some_and(|(device, _)| is_card(device));
    !place.contains("/virtual/") && (on_usb || card || name.starts_with("sr"))
}

fn is_outside(device: &str) -> bool {
    let is_card = |device: &str| fs::read_to_string(format!("{device}/type")).is_ok_and(|kind| kind.trim() == "SD");
    let place = fs::canonicalize(format!("/sys/class/block/{device}")).unwrap_or_default();
    can_be_pulled(&place.to_string_lossy(), is_card)
}

/// An image that is still open after the desktop started again.
fn is_image_of_people(device: &Path) -> bool {
    let file = fs::read_to_string(device.join("loop/backing_file")).unwrap_or_default();
    ["/home/"].iter().chain(&PLACES).any(|start| file.starts_with(start))
}

/// Looks without udisks2 whether there is anything for it to do.
fn something_is_there() -> bool {
    let number = |device: &str, name: &str| fs::read_to_string(format!("/sys/class/block/{device}/{name}")).unwrap_or_default().trim().to_owned();
    fs::read_dir("/sys/block").into_iter().flatten().flatten().any(|entry| {
        let device = entry.file_name().to_string_lossy().into_owned();
        // A drive for discs has a size without a disc too. The notes of udev know better.
        let has_medium = if device.starts_with("sr") {
            let notes = fs::read_to_string(format!("/run/udev/data/b{}", number(&device, "dev"))).unwrap_or_default();
            notes.contains("ID_CDROM_MEDIA=1")
        } else {
            number(&device, "size") != "0"
        };
        has_medium && (is_outside(&device) || is_image_of_people(&entry.path()))
    }) || has_inside()
}

/// Whether a disk inside the computer has a drive of Windows, by the notes of udev. While the system
/// runs from a stick, those drives are left alone: the installer works on them.
fn has_inside() -> bool {
    let is_one = |entry: fs::DirEntry| {
        let device = entry.file_name().to_string_lossy().into_owned();
        let number = fs::read_to_string(entry.path().join("dev")).unwrap_or_default();
        let notes = fs::read_to_string(format!("/run/udev/data/b{}", number.trim())).unwrap_or_default();
        OF_WINDOWS.iter().any(|format| notes.lines().any(|line| line.strip_prefix("E:ID_FS_TYPE=") == Some(format))) && !is_outside(&device)
    };
    owner::is_installed() && fs::read_dir("/sys/class/block").into_iter().flatten().flatten().any(is_one)
}

/* ---------- Asking udisks2 ---------- */

pub fn call(object: &str, interface: &str, method: &str, args: &[&str], seconds: u64) -> Answer<Value> {
    let interface = if interface.contains('.') { interface.to_owned() } else { format!("{SERVICE}.{interface}") };
    // A large stick can need many minutes to write what is still in memory.
    let timeout = format!("--timeout={seconds}");
    let mut all = vec!["--system", "--json=short", &timeout, "call", SERVICE, object, &interface, method];
    all.extend(args);
    let answer = run("busctl", &all, seconds + 5).map_err(|reason| reason.trim_start_matches("Call failed: ").to_owned())?;
    let answer: Value = serde_json::from_str(answer.trim()).unwrap_or_default();
    Ok(answer["data"][0].clone())
}

/// For methods that only want their options, and need none.
pub const NO_OPTIONS: [&str; 2] = ["a{sv}", "0"];

/// Everything that udisks2 knows.
pub fn objects() -> Answer<Value> {
    call(TOP, "org.freedesktop.DBus.ObjectManager", "GetManagedObjects", &[], 30)
}

fn mount(block: &str, options: &str) -> Answer<PathBuf> {
    let place = call(block, "Filesystem", "Mount", &["a{sv}", "1", "options", "s", options], 180)?;
    Ok(PathBuf::from(place.as_str().unwrap_or_default()))
}

/// Why a disk was not mounted, in words that help.
fn plain_reason(reason: &str, format: &str) -> String {
    if reason.contains("unknown filesystem type") {
        return format!("The format of this disk ({format}) is not supported here.");
    }
    if reason.contains("Not authorized") {
        return "You are not allowed to open this disk.".into();
    }
    "This disk cannot be read. It is damaged, or it was disconnected too early.".into()
}

/* ---------- The disks that the page sees ---------- */

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Opening,
    Ready,
    Locked,
    /// Not mounted, because something else needed the disk. A click opens it.
    Closed,
    Broken,
}

#[derive(Clone, Debug, PartialEq)]
struct Root {
    path: PathBuf,
    /// The number of the file system. After the disk is gone, the same path is something else.
    device: u64,
    read_only: bool,
}

#[derive(Clone, Debug)]
struct Disk {
    id: u32,
    found: Found,
    state: State,
    root: Option<Root>,
    note: Option<String>,
}

impl Disk {
    fn can_rename(&self) -> bool {
        let writes = self.root.as_ref().is_some_and(|root| !root.read_only);
        self.state == State::Ready && writes && !self.found.disc && !self.found.inside && labels::can_change(&self.found.format)
    }
}

#[derive(Default)]
struct All {
    disks: Vec<Disk>,
    last: u32,
    /// Drives that something else needs, such as the installer. They are not opened by themselves.
    resting: HashSet<String>,
    /// Drives that are on their way out.
    leaving: HashSet<String>,
    /// What was ejected and is still in its drive. It is not shown again.
    gone: HashSet<String>,
    /// Drives inside the computer that are not shown: the one of a Windows, and what this person may
    /// not open.
    hidden: HashSet<String>,
    /// Pulled out while they were open.
    lost: Vec<String>,
    /// What the page heard last.
    told: Value,
}

static ALL: Mutex<Option<All>> = Mutex::new(None);
static LOOKING: Mutex<()> = Mutex::new(());
static TELL: OnceLock<Box<dyn Fn(Value) + Send + Sync>> = OnceLock::new();

fn with<T>(work: impl FnOnce(&mut All) -> T) -> T {
    work(ALL.lock().unwrap().get_or_insert_with(All::default))
}

fn root_at(path: PathBuf) -> Option<Root> {
    let device = path.metadata().ok()?.dev();
    let mut about = unsafe { std::mem::zeroed::<libc::statvfs>() };
    let name = CString::new(path.as_os_str().as_bytes()).ok()?;
    let read_only = unsafe { libc::statvfs(name.as_ptr(), &mut about) } == 0 && about.f_flag & libc::ST_RDONLY != 0;
    Some(Root { path, device, read_only })
}

impl All {
    /// Takes over a new list. Disks that stay keep their number.
    fn accept(&mut self, found: Vec<Found>) {
        let mut before = std::mem::take(&mut self.disks);
        self.resting.retain(|drive| found.iter().any(|found| found.drive == *drive));
        self.gone.retain(|visit| found.iter().any(|found| found.visit == *visit));
        for found in found.into_iter().filter(|found| !self.hidden.contains(&found.key)).collect::<Vec<_>>() {
            let root = found.places.first().cloned().and_then(root_at);
            // Another person who is signed in has opened it.
            if found.inside && root.is_none() && !found.places.is_empty() {
                continue;
            }
            if let Some(at) = before.iter().position(|disk| disk.found.key == found.key) {
                let mut disk = before.remove(at);
                match (&root, disk.state) {
                    (Some(_), _) => disk.state = State::Ready,
                    (None, State::Ready) => (disk.state, disk.note) = (State::Closed, None),
                    _ => {}
                }
                (disk.found, disk.root) = (found, root);
                self.disks.push(disk);
                continue;
            }
            let state = match found.kind {
                Kind::Locked => State::Locked,
                Kind::Unknown => State::Broken,
                Kind::Files if root.is_some() => State::Ready,
                Kind::Files if self.resting.contains(&found.drive) => State::Closed,
                Kind::Files => State::Opening,
            };
            self.last += 1;
            let note = (state == State::Broken).then(|| UNKNOWN.to_owned());
            self.disks.push(Disk { id: self.last, found, state, root, note });
        }
        let lost = before.into_iter().filter(|disk| disk.state == State::Ready && !self.leaving.contains(&disk.found.drive));
        self.lost.extend(lost.filter(|disk| disk.root.as_ref().is_none_or(|root| !root.read_only)).map(|disk| disk.found.name));
    }

    fn view(&self) -> Value {
        // Phones that are plugged in or linked look like disks, see phone/places.rs, and so do
        // servers, see servers/mod.rs.
        self.view_disks().into_iter().chain(places::view()).chain(servers::view()).collect()
    }

    fn view_disks(&self) -> Vec<Value> {
        // While a drive leaves, what is closed on it is as good as gone.
        let leaves = |disk: &Disk| disk.state == State::Closed && self.leaving.contains(&disk.found.drive);
        let shown = self.disks.iter().filter(|disk| !self.gone.contains(&disk.found.visit) && !leaves(disk));
        // Until it is known that this is no Windows, nothing is said about it.
        let shown = shown.filter(|disk| !disk.found.inside || disk.state != State::Opening);
        let letters = letters();
        shown
            .map(|disk| {
                let state = match disk.state {
                    State::Opening => "opening",
                    State::Ready => "ready",
                    State::Locked => "locked",
                    State::Closed => "closed",
                    State::Broken => "broken",
                };
                json!({
                    "id": disk.id, "name": disk.found.shown(&letters), "size": disk.found.size, "state": state, "note": disk.note,
                    "disc": disk.found.disc, "image": disk.found.image.is_some(), "inside": disk.found.inside, "root": disk.root.as_ref().map(|root| root.path.to_string_lossy()),
                    "readOnly": disk.root.as_ref().is_some_and(|root| root.read_only),
                    // Its name and its icon belong to this disk, wherever it is plugged in.
                    "key": disk.found.mark(), "canRename": disk.can_rename(),
                })
            })
            .collect()
    }

    fn find(&self, id: u64) -> Answer<&Disk> {
        self.disks.iter().find(|disk| u64::from(disk.id) == id).ok_or_else(|| GONE.into())
    }
}

const GONE: &str = "This disk is no longer available";

/// Which letter a drive had in Windows, by its number there. The package from Windows knows it.
fn letters_place() -> PathBuf {
    files::home().join(".local/share/universal-os/old-letters.json")
}

fn letters() -> Value {
    fs::read_to_string(letters_place()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// Keeps the letters, so that the drives have the names that the person knows.
pub fn note_letters(found: &BTreeMap<String, String>) {
    let all = json!(found);
    if found.is_empty() || all == letters() {
        return;
    }
    let place = letters_place();
    let _ = place.parent().map(fs::create_dir_all);
    if let Err(error) = crate::safe::write(&place, all.to_string().as_bytes(), 0o600) {
        return eprintln!("The letters of the drives were not saved: {error}");
    }
    announce();
}

pub fn list() -> Value {
    with(|all| json!({ "disks": all.view(), "lost": [] }))
}

/// For whoever needs the drives inside the computer now, and cannot wait until the desktop has them.
pub fn look_inside() {
    if has_inside() {
        look();
    }
}

/// Something changed that is shown together with the disks.
pub fn again() {
    announce();
}

fn announce() {
    let news = with(|all| {
        let (disks, lost) = (all.view(), std::mem::take(&mut all.lost));
        let is_new = disks != all.told || !lost.is_empty();
        all.told = disks.clone();
        is_new.then(|| json!({ "disks": disks, "lost": lost }))
    });
    if let (Some(news), Some(tell)) = (news, TELL.get()) {
        tell(news);
    }
}

/// Where the files of an open disk are. `id` comes from the page.
pub fn root(id: &str) -> Answer<PathBuf> {
    let number = id.bytes().all(|digit| digit.is_ascii_digit()).then(|| id.parse::<u64>().ok()).flatten().ok_or(GONE)?;
    if number >= servers::FIRST {
        return servers::root(number);
    }
    if number >= places::FIRST {
        return places::root(number);
    }
    let root = with(|all| all.find(number).map(|disk| disk.root.clone()))?.ok_or("This disk is not open")?;
    // After a disk was pulled out, this path is an empty folder of the system or nothing at all.
    if root.path.metadata().is_ok_and(|about| about.dev() == root.device) { Ok(root.path) } else { Err(GONE.into()) }
}

/// From this number on, a disk is a phone or a server, and slow.
pub const FAR: u32 = places::FIRST as u32;

/// The name of a disk, for people.
pub fn name_of(id: &str) -> Option<String> {
    let number: u64 = id.parse().ok()?;
    let disks = with(|all| all.view());
    Some(disks.as_array()?.iter().find(|disk| disk["id"] == number)?["name"].as_str()?.to_owned())
}

/// The open disks: number and place.
pub fn roots() -> Vec<(u32, PathBuf)> {
    let ids: Vec<u32> = with(|all| all.disks.iter().filter(|disk| disk.root.is_some()).map(|disk| disk.id).collect());
    ids.into_iter().filter_map(|id| Some((id, root(&id.to_string()).ok()?))).collect()
}

/// Reads the list again and opens what is new. Nothing is opened while the screen is locked.
fn look() {
    let _one = LOOKING.lock().unwrap();
    owner::wait_until_open();
    if with(|all| all.disks.is_empty()) && !something_is_there() {
        return;
    }
    match objects() {
        Ok(objects) => {
            let mut found = read(&objects, &is_outside);
            found.retain(|found| !found.inside || owner::is_installed());
            with(|all| all.accept(found));
        }
        Err(reason) => return eprintln!("The disks are not known: {reason}"),
    }
    announce();
    let new: Vec<u32> = with(|all| all.disks.iter().filter(|disk| disk.state == State::Opening).map(|disk| disk.id).collect());
    for id in new {
        owner::wait_until_open();
        let _ = open_now(id);
        announce();
    }
}

fn open_now(id: u32) -> Answer<()> {
    let found = with(|all| all.find(id.into()).map(|disk| disk.found.clone()))?;
    if found.kind == Kind::Unknown {
        return Err(UNKNOWN.into());
    }
    if found.inside {
        return open_inside(id, &found);
    }
    let only_read = format!("ro,{SAFE}");
    let is_image = found.image.is_some();
    let (opened, note) = match mount(&found.block, if is_image { &only_read } else { SAFE }) {
        Err(reason) if is_image => (Err(plain_reason(&reason, &found.format)), None),
        // Such a disk can still be read, and that changes nothing on it.
        Err(reason) => match mount(&found.block, &only_read) {
            Ok(place) => (Ok(place), Some(NOT_EJECTED.to_owned())),
            Err(_) => (Err(plain_reason(&reason, &found.format)), None),
        },
        Ok(place) => (Ok(place), None),
    };
    with(|all| {
        let Some(disk) = all.disks.iter_mut().find(|disk| disk.id == id) else { return Err(GONE.into()) };
        disk.root = opened.as_ref().ok().cloned().and_then(root_at);
        disk.state = if disk.root.is_some() { State::Ready } else { State::Broken };
        disk.note = opened.as_ref().err().cloned().or(note);
        opened.map(drop)
    })
}

/// ntfs-3g, and not the driver of the kernel: that one leaves a drive as damaged after a power cut, and
/// then only Windows could repair it.
/// It shows the links of Windows, and Files checks where each of them leads.
fn mount_inside(found: &Found, options: &str) -> Answer<PathBuf> {
    let format = if found.format == "ntfs" { "ntfs" } else { "" };
    let place = call(&found.block, "Filesystem", "Mount", &["a{sv}", "2", "fstype", "s", format, "options", "s", options], 180)?;
    Ok(PathBuf::from(place.as_str().unwrap_or_default()))
}

/// Whether a Windows is on a drive. What cannot be read could be one.
fn is_windows(root: &Path) -> bool {
    let mut place = root.to_owned();
    for wanted in ["windows", "system32", "config", "system"] {
        let Ok(entries) = fs::read_dir(&place) else { return true };
        let next = entries.flatten().find(|entry| entry.file_name().to_string_lossy().eq_ignore_ascii_case(wanted));
        let Some(next) = next else { return false };
        place = next.path();
    }
    true
}

/// A drive for files inside the computer. It is first opened only for reading, because the drive of a
/// Windows is not changed, not even a little, and not shown.
fn open_inside(id: u32, found: &Found) -> Answer<()> {
    let only_read = format!("ro,{SAFE}");
    let set = |state: State, root: Option<Root>, note: Option<String>| {
        with(|all| all.disks.iter_mut().filter(|disk| disk.id == id).for_each(|disk| (disk.state, disk.root, disk.note) = (state, root.clone(), note.clone())));
    };
    let hide = || {
        with(|all| {
            all.hidden.insert(found.key.clone());
            all.disks.retain(|disk| disk.id != id);
        });
        Ok(())
    };
    let place = match mount_inside(found, &only_read) {
        Ok(place) => place,
        Err(reason) if reason.contains("Not authorized") => return hide(),
        Err(reason) => {
            eprintln!("{} was not opened: {reason}", found.block);
            let why = plain_reason(&reason, &found.format);
            set(State::Broken, None, Some(why.clone()));
            return Err(why);
        }
    };
    let is_windows = is_windows(&place);
    let closed = call(&found.block, "Filesystem", "Unmount", &NO_OPTIONS, 60);
    if is_windows {
        return hide();
    }
    let place = match closed {
        Ok(_) => mount_inside(found, SAFE).or_else(|_| mount_inside(found, &only_read)),
        // Something looks at it already. It stays as it is until the next start.
        Err(_) => Ok(place),
    };
    let root = place.ok().and_then(root_at);
    let note = root.as_ref().is_some_and(|root| root.read_only).then(|| NOT_CLOSED.to_owned());
    match root {
        Some(root) => set(State::Ready, Some(root), note),
        None => set(State::Closed, None, None),
    }
    Ok(())
}

/// Opens a disk that is not open, because the user wants to see it.
pub fn open(id: u64) -> Answer<Value> {
    if id >= servers::FIRST {
        return servers::open(id);
    }
    if id >= places::FIRST {
        return places::open(id);
    }
    let result = {
        let _one = LOOKING.lock().unwrap();
        let (id, state) = with(|all| all.find(id).map(|disk| (disk.id, disk.state)))?;
        if matches!(state, State::Closed | State::Broken) { open_now(id) } else { Ok(()) }
    };
    announce();
    result.map(|()| id.into())
}

const NO_IMAGE: &str = "There is no disk in this file that can be opened here";

/// Makes a disk of a file and returns the device, such as "loop0".
fn attach(file: &Path) -> Answer<String> {
    let place = file.to_str().ok_or("This name cannot be used")?;
    let place = format!("--file={place}");
    let said = run("udisksctl", &["loop-setup", "--read-only", "--no-user-interaction", &place], 60).map_err(|reason| {
        if reason.contains("Not authorized") { "You are not allowed to open this disk.".to_owned() } else { NO_IMAGE.into() }
    })?;
    device_in(&said).ok_or_else(|| NO_IMAGE.into())
}

/// "Mapped file /home/anna/a.iso as /dev/loop0."
fn device_in(said: &str) -> Option<String> {
    let device = said.trim().rsplit_once(" as /dev/")?.1.trim_end_matches('.');
    let number = device.strip_prefix("loop")?;
    (!number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit())).then(|| device.to_owned())
}

/// Shows an image as a disk and returns its number. One that is open already is not opened again.
pub fn open_image(path: &str) -> Answer<Value> {
    let file = files::existing(path)?;
    if !file.is_file() {
        return Err("This is not a file".into());
    }
    let inside = || with(|all| {
        let of_file = all.disks.iter().filter(|disk| disk.found.image.as_ref() == Some(&file));
        of_file.map(|disk| (disk.id, disk.state, disk.note.clone())).collect::<Vec<_>>()
    });
    if let Some((id, state, _)) = inside().first() {
        return if *state == State::Closed { open((*id).into()) } else { Ok((*id).into()) };
    }
    let end = format!(" {}", file.display());
    with(|all| all.gone.retain(|visit| !visit.ends_with(&end)));
    let device = attach(&file)?;
    // What is in it is read by others, and they need a moment.
    let mut parts = Vec::new();
    for _ in 0..25 {
        look();
        parts = inside();
        if !parts.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let good = parts.iter().find(|(_, state, _)| *state == State::Ready).or_else(|| parts.iter().find(|(_, state, _)| *state == State::Locked));
    if let Some((id, ..)) = good {
        return Ok((*id).into());
    }
    let _ = call(&format!("{TOP}/block_devices/{device}"), "Loop", "Delete", &NO_OPTIONS, 60);
    look();
    Err(parts.into_iter().find_map(|(.., note)| note).unwrap_or_else(|| NO_IMAGE.into()))
}

/// Opens an encrypted disk and returns the number of what is inside.
pub fn unlock(id: u64, password: &str) -> Answer<Value> {
    let block = with(|all| all.find(id).map(|disk| disk.found.block.clone()))?;
    let name = block.trim_start_matches(TOP).trim_start_matches('/');
    // The password goes through a pipe. Arguments could be read by every program.
    let args = ["unlock", "--no-user-interaction", "--object-path", name, "--key-file", "/dev/stdin"];
    run_with("udisksctl", &args, Some(password), 120).map_err(|reason| {
        let wrong = ["Operation not permitted", "passphrase", "Invalid argument"].iter().any(|sign| reason.contains(sign));
        if wrong { "The password is not correct.".to_owned() } else { "This disk cannot be opened. It is damaged, or it was disconnected.".into() }
    })?;
    look();
    let inside = with(|all| all.disks.iter().find(|disk| disk.found.vault.as_deref() == Some(&block)).map(|disk| (disk.id, disk.state)));
    let (id, state) = inside.ok_or(GONE)?;
    if state == State::Closed { open(id.into()) } else { Ok(id.into()) }
}

/* ---------- Letting go ---------- */

/// The programs of the user that have something open on a disk.
fn users(device: u64) -> Vec<String> {
    let on_disk = |path: PathBuf| path.metadata().is_ok_and(|about| about.dev() == device);
    let mut names = Vec::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let folder = entry.path();
        if !entry.file_name().as_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        let files = fs::read_dir(folder.join("fd")).into_iter().flatten().flatten().map(|file| file.path());
        if on_disk(folder.join("cwd")) || on_disk(folder.join("exe")) || files.into_iter().any(on_disk) {
            let name = fs::read_to_string(folder.join("comm")).unwrap_or_default();
            let name = match name.trim() {
                "brave" => "Brave",
                "terminal" | "foot" | "bash" => "Terminal",
                // The bridge itself, which is copying.
                "bridge" | "universal-os-br" | "cp" => "Files",
                "" => continue,
                other => other,
            };
            if !names.iter().any(|other| other == name) {
                names.push(name.to_owned());
            }
        }
    }
    names
}

fn unmount(disk: &Disk) -> Answer<()> {
    let Some(root) = &disk.root else { return Ok(()) };
    crate::vault::close_below(&root.path)?;
    // A preview that was just closed needs a moment.
    for wait in [250, 500, 750, 1500, 0] {
        let Err(reason) = call(&disk.found.block, "Filesystem", "Unmount", &NO_OPTIONS, 3600) else { return Ok(()) };
        if reason.contains("not mounted") {
            return Ok(());
        }
        if !reason.contains("busy") {
            return Err(format!("“{}” was not ejected: {reason}", disk.found.name));
        }
        std::thread::sleep(Duration::from_millis(wait));
    }
    let who = match users(root.device).as_slice() {
        [] => "Another program".to_owned(),
        [name] => name.clone(),
        [names @ .., last] => format!("{} and {last}", names.join(", ")),
    };
    Err(format!("{who} is still using files on “{}”. Close them there and eject the disk again.", disk.found.name))
}

/// Writes everything and closes all that is on a drive.
fn close(disks: &[Disk]) -> Answer<()> {
    disks.iter().try_for_each(unmount)?;
    for vault in disks.iter().filter_map(|disk| disk.found.vault.as_ref()) {
        call(vault, "Encrypted", "Lock", &NO_OPTIONS, 60).map_err(|_| "The encrypted disk could not be locked again")?;
    }
    Ok(())
}

fn on_drive(drive: &str) -> Vec<Disk> {
    with(|all| all.disks.iter().filter(|disk| disk.found.drive == drive).cloned().collect())
}

/// Ejects the whole drive, with everything on it. When this succeeds, it can be pulled out.
pub fn eject(id: u64) -> Answer<Value> {
    if id >= servers::FIRST {
        return servers::eject(id);
    }
    if id >= places::FIRST {
        return places::eject(id);
    }
    let found = with(|all| all.find(id).map(|disk| disk.found.clone()))?;
    if found.inside {
        return Err("This drive is inside the computer and stays connected".into());
    }
    let drive = found.drive;
    // An image that lies on this disk is a disk of its own, and it would keep this one busy.
    let tops: Vec<PathBuf> = on_drive(&drive).into_iter().filter_map(|disk| Some(disk.root?.path)).collect();
    let on_it = |disk: &&Disk| disk.found.image.as_ref().is_some_and(|file| tops.iter().any(|top| file.starts_with(top)));
    let images: Vec<u32> = with(|all| all.disks.iter().filter(on_it).map(|disk| disk.id).collect());
    for image in images {
        // Another part of the same image may have taken this one along.
        if with(|all| all.find(image.into()).is_ok()) {
            eject(image.into())?;
        }
    }
    if !with(|all| all.leaving.insert(drive.clone())) {
        return Err("This disk is already being ejected".into());
    }
    let disks = on_drive(&drive);
    let mut result = close(&disks);
    if result.is_ok() && found.way == Way::Detach {
        result = call(&drive, "Loop", "Delete", &NO_OPTIONS, 60).map(drop).map_err(|reason| format!("“{}” was not ejected: {reason}", found.name));
    }
    if result.is_ok() {
        // Everything is written. When the drive stays on, pulling it out is just as safe.
        let _ = match found.way {
            Way::PowerOff => call(&drive, "Drive", "PowerOff", &NO_OPTIONS, 60),
            Way::Eject => call(&drive, "Drive", "Eject", &NO_OPTIONS, 60),
            Way::Detach | Way::Stay => Ok(Value::Null),
        };
        with(|all| all.gone.insert(found.visit));
    }
    look();
    if result.is_err() {
        let _one = LOOKING.lock().unwrap();
        for disk in disks.iter().filter(|disk| disk.root.is_some()) {
            if with(|all| all.find(disk.id.into()).is_ok_and(|disk| disk.state == State::Closed)) {
                let _ = open_now(disk.id);
            }
        }
    }
    with(|all| all.leaving.remove(&drive));
    announce();
    result.map(|()| json!({ "disc": found.disc }))
}

/// Gives a disk another name. Most formats only take one while nothing uses the disk, so it is
/// closed for a moment. Nobody looks at the disks meanwhile, so for the page it never goes away.
pub fn rename(id: u64, name: &str) -> Answer<Value> {
    if id >= places::FIRST {
        return Err("The name of this device can only be changed on the device itself".into());
    }
    let disk = with(|all| all.find(id).cloned())?;
    if !disk.can_rename() {
        return Err("The name of this disk cannot be changed here".into());
    }
    let label = labels::fit(name, &disk.found.format)?;
    let result = {
        let _one = LOOKING.lock().unwrap();
        unmount(&disk).map_err(|reason| reason.replace("was not ejected", "is in use").replace("eject the disk again", "try again"))?;
        let set = call(&disk.found.block, "Filesystem", "SetLabel", &["sa{sv}", &label, "0"], 60);
        let opened = open_now(disk.id);
        set.map_err(|_| "The disk did not accept this name".to_owned()).and(opened)
    };
    look();
    announce();
    result.map(|()| label.into())
}

/// Keeps a drive closed while something else works on it. What is on it then opens by itself.
pub struct Rest(String);

pub fn rest(drive: &str) -> Answer<Rest> {
    with(|all| all.resting.insert(drive.to_owned()));
    let rest = Rest(drive.to_owned());
    close(&on_drive(drive)).map_err(|reason| reason.replace("was not ejected", "is in use").replace("eject the disk again", "try again"))?;
    look();
    Ok(rest)
}

impl Drop for Rest {
    fn drop(&mut self) {
        with(|all| all.resting.remove(&self.0));
        look();
        let closed: Vec<Disk> = on_drive(&self.0).into_iter().filter(|disk| disk.state == State::Closed).collect();
        for disk in closed {
            if disk.found.kind == Kind::Files {
                let _one = LOOKING.lock().unwrap();
                let _ = open_now(disk.id);
            } else {
                with(|all| all.disks.iter_mut().filter(|other| other.id == disk.id).for_each(|other| other.state = State::Locked));
            }
        }
        announce();
    }
}

/// Closes all disks that nobody uses and leaves them alone, so that the installer can have them.
pub fn make_way() {
    let drives: HashSet<String> = with(|all| {
        let drives: HashSet<String> = all.disks.iter().map(|disk| disk.found.drive.clone()).collect();
        all.resting.extend(drives.iter().cloned());
        drives
    });
    for drive in &drives {
        let _ = close(&on_drive(drive));
    }
    if !drives.is_empty() {
        look();
    }
}

/* ---------- News from the kernel ---------- */

/// Hears about devices after udev has looked at them. Every user may listen.
pub fn news() -> std::io::Result<OwnedFd> {
    const FROM_UDEV: u32 = 2;
    let socket = unsafe { libc::socket(libc::AF_NETLINK, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, libc::NETLINK_KOBJECT_UEVENT) };
    if socket < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let socket = unsafe { OwnedFd::from_raw_fd(socket) };
    let mut address = unsafe { std::mem::zeroed::<libc::sockaddr_nl>() };
    address.nl_family = libc::AF_NETLINK as u16;
    address.nl_groups = FROM_UDEV;
    let size = size_of::<libc::sockaddr_nl>() as u32;
    if unsafe { libc::bind(socket.as_raw_fd(), (&raw const address).cast(), size) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(socket)
}

/// Waits for news about a disk, for ever or for some milliseconds. False when there were none.
fn hear(socket: &OwnedFd, wait: Option<u64>) -> bool {
    hear_of(socket, wait, b"SUBSYSTEM=block")
}

pub fn hear_of(socket: &OwnedFd, wait: Option<u64>, what: &[u8]) -> bool {
    let end = wait.map(|wait| std::time::Instant::now() + Duration::from_millis(wait));
    let mut message = [0u8; 8192];
    loop {
        let left = end.map_or(-1, |end| end.saturating_duration_since(std::time::Instant::now()).as_millis() as i32);
        let mut waiting = libc::pollfd { fd: socket.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        match unsafe { libc::poll(&mut waiting, 1, left) } {
            0 => return false,
            1.. => {}
            _ => continue,
        }
        let size = unsafe { libc::recv(socket.as_raw_fd(), message.as_mut_ptr().cast(), message.len(), 0) };
        // An error means that so much happened that something was left out.
        if size < 0 || message[..size as usize].split(|byte| *byte == 0).any(|line| line == what) {
            return true;
        }
    }
}

/// Follows the disks as long as the desktop runs.
pub fn listen(tell: impl Fn(Value) + Send + Sync + 'static) {
    let _ = TELL.set(Box::new(tell));
    let socket = news();
    look();
    let socket = match socket {
        Ok(socket) => socket,
        Err(error) => return eprintln!("New disks are not noticed: {error}"),
    };
    loop {
        hear(&socket, None);
        loop {
            // One stick makes many messages. udisks2 gets them at the same time and needs a moment.
            while hear(&socket, Some(400)) {}
            look();
            if !hear(&socket, Some(2000)) {
                break;
            }
        }
        // A slow disk is known to udisks2 only now.
        look();
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Makes a folder look like an open disk, for the tests of files.rs. Returns its number.
    pub fn pretend(folder: PathBuf) -> u32 {
        with(|all| {
            all.last += 1;
            let found = Found {
                key: format!("test {}", all.last), block: String::new(), drive: String::new(), visit: String::new(), vault: None,
                name: "Test".into(), has_label: true, kind: Kind::Files, format: "ext4".into(), size: 1, places: Vec::new(), way: Way::Stay, disc: false,
                image: None, inside: false,
            };
            all.disks.push(Disk { id: all.last, found, state: State::Ready, root: root_at(folder), note: None });
            all.last
        })
    }

    const DRIVES: &str = "/org/freedesktop/UDisks2/drives/";
    const BLOCKS: &str = "/org/freedesktop/UDisks2/block_devices/";

    fn text(value: &str) -> Value {
        json!({ "type": "s", "data": value })
    }

    fn letters(value: &str) -> Value {
        value.bytes().chain([0]).collect()
    }

    /// A list in the form of udisks2.
    fn objects(blocks: &[(&str, &str, &str, &str, &str, &[&str])]) -> Value {
        let mut all = json!({});
        for (device, drive, usage, format, label, places) in blocks {
            let [block, disk, table] = ["Block", "Drive", "PartitionTable"].map(|name| format!("{SERVICE}.{name}"));
            let (drive, vault) = match drive.strip_prefix("in ") {
                Some(vault) => ("/".to_owned(), format!("{BLOCKS}{vault}")),
                None => (format!("{DRIVES}{drive}"), "/".to_owned()),
            };
            let mut object = json!({ block: {
                "Device": { "data": letters(&format!("/dev/{device}")) }, "Drive": text(&drive), "CryptoBackingDevice": text(&vault),
                "IdUsage": text(usage), "IdType": text(format), "IdLabel": text(label), "IdUUID": text("u"), "Size": { "data": 1000 },
            } });
            match *usage {
                "filesystem" => {
                    let places: Vec<Value> = places.iter().map(|place| letters(place)).collect();
                    object[format!("{SERVICE}.Filesystem")] = json!({ "MountPoints": { "type": "aay", "data": places } });
                }
                "crypto" => object[format!("{SERVICE}.Encrypted")] = json!({ "HintEncryptionType": text("luks2") }),
                "table" => object[table] = json!({ "Type": text("dos") }),
                _ => {}
            }
            all[format!("{BLOCKS}{device}")] = object;
            if drive.len() > 1 {
                all[drive] = json!({ disk: { "Model": text("Stick"), "Vendor": text("Some"), "CanPowerOff": { "data": true }, "TimeMediaDetected": { "data": 5 } } });
            }
        }
        all
    }

    fn names(blocks: &[(&str, &str, &str, &str, &str, &[&str])]) -> Vec<(String, Kind)> {
        read(&objects(blocks), &|device| !device.starts_with("inside")).into_iter().map(|found| (found.name, found.kind)).collect()
    }

    #[test]
    fn only_disks_that_can_be_pulled_out_are_listed() {
        let found = names(&[
            ("inside1", "ssd", "filesystem", "ntfs", "Windows", &[]),
            ("sdb", "stick", "table", "", "", &[]),
            ("sdb1", "stick", "filesystem", "vfat", "Ho\u{202e}li\nday ", &["/media/live/Holiday"]),
            ("sdb2", "stick", "crypto", "crypto_LUKS", "", &[]),
        ]);
        assert_eq!(found, [("Holiday".to_owned(), Kind::Files), ("Some Stick".to_owned(), Kind::Locked)]);
        // An open encrypted disk is there once, with what is inside.
        let found = names(&[("sdb", "stick", "crypto", "crypto_LUKS", "", &[]), ("dm-0", "in sdb", "filesystem", "ext4", "Secret", &[])]);
        assert_eq!(found, [("Secret".to_owned(), Kind::Files)]);
        for empty in [("sdb", "stick", "", "", "", &[][..]), ("sdb", "stick", "table", "", "", &[])] {
            assert_eq!(names(&[empty]), [("Some Stick".to_owned(), Kind::Unknown)]);
        }
    }

    #[test]
    fn drives_of_windows_inside_the_computer_are_listed() {
        let root = ("inside1", "ssd", "filesystem", "btrfs", "", &["/", "/home"][..]);
        let list = |format: &str, size: u64, place: &[&str]| {
            let mut all = objects(&[root, ("inside2", "ssd", "filesystem", format, "", place)]);
            let about = &mut all[format!("{BLOCKS}inside2")][format!("{SERVICE}.Block")];
            (about["Size"]["data"], about["IdUUID"]) = (size.into(), text("01DB4C2EAABBCCDD"));
            read(&all, &|_| false)
        };
        let drive = list("ntfs", 44_000_000_000, &[]).remove(0);
        assert!(drive.inside && drive.kind == Kind::Files && drive.way == Way::Stay);
        let letters = json!({ "AABBCCDD": "E" });
        assert_eq!((drive.serial(), drive.shown(&letters), drive.shown(&Value::Null)), ("AABBCCDD".into(), "E:".into(), "Stick (44 GB)".into()));
        let named = Found { name: "Films".into(), has_label: true, ..drive.clone() };
        assert_eq!((named.shown(&letters), named.shown(&Value::Null)), ("Films (E:)".into(), "Films".into()));
        assert_eq!(list("exfat", 44_000_000_000, &["/media/live/Films"]).len(), 1);
        // What starts Windows, our own formats, and what the keeper or the installer has open.
        for (format, size, place) in [("ntfs", 52_000_000, &[][..]), ("ext4", 44_000_000_000, &[]), ("vfat", 44_000_000_000, &[]), ("ntfs", 44_000_000_000, &["/run/universal-os/old-windows"])] {
            assert!(list(format, size, place).is_empty(), "{format} {size} {place:?}");
        }

        let made = std::env::temp_dir().join(format!("uos-inside-{}", std::process::id()));
        fs::create_dir_all(made.join("WINDOWS/System32/Config")).unwrap();
        assert!(!is_windows(&made), "a folder with that name is no Windows");
        fs::write(made.join("WINDOWS/System32/Config/SYSTEM"), "").unwrap();
        assert!(is_windows(&made) && is_windows(&made.join("nothing")));
        fs::remove_dir_all(made).unwrap();

        // It is not shown before somebody has looked into it, and the one of a Windows never.
        let mut all = All::default();
        all.accept(vec![drive.clone()]);
        assert!(all.disks[0].state == State::Opening && all.view_disks().is_empty());
        all.disks[0].state = State::Ready;
        assert_eq!((&all.view_disks()[0]["inside"], &all.view_disks()[0]["canRename"]), (&json!(true), &json!(false)));
        all.hidden.insert(drive.key.clone());
        all.accept(vec![drive.clone()]);
        assert!(all.disks.is_empty());
        // Somebody else has opened it, and its folder is only for them.
        all.hidden.clear();
        all.accept(vec![Found { places: vec!["/media/somebody/E".into()], ..drive }]);
        assert!(all.disks.is_empty());
    }

    #[test]
    fn what_the_system_runs_from_is_never_listed() {
        let data = ("sdb2", "stick", "filesystem", "ext4", "Data", &[][..]);
        for place in ["/run/live/medium", "/", "/boot/efi", "/tmp/universal-os-installer/efi"] {
            assert!(names(&[("sdb1", "stick", "filesystem", "iso9660", "LIVE", &[place]), data]).is_empty(), "{place}");
        }
        // An installed system on an external disk: its root is inside an encrypted partition.
        let root = ("dm-0", "in sdb3", "filesystem", "btrfs", "", &["/", "/home"][..]);
        assert!(names(&[root, ("sdb3", "stick", "crypto", "crypto_LUKS", "", &[]), data]).is_empty());
        assert_eq!(names(&[data]).len(), 1);
    }

    #[test]
    fn an_image_is_a_disk_when_this_person_opened_it() {
        let me = unsafe { libc::getuid() };
        let image = |by: u32, usage: &str| {
            let mut all = objects(&[
                ("loop0", "x", usage, "iso9660", "", &[][..]),
                ("loop0p1", "x", "filesystem", "iso9660", "Setup", &[]),
                ("loop0p2", "x", "filesystem", "vfat", "EFI", &[]),
            ]);
            all[format!("{BLOCKS}loop0")][format!("{SERVICE}.Loop")] =
                json!({ "BackingFile": { "data": letters("/home/anna/Old disk.iso") }, "SetupByUID": { "data": by } });
            for part in ["loop0", "loop0p1", "loop0p2"] {
                all[format!("{BLOCKS}{part}")][format!("{SERVICE}.Block")]["Drive"] = text("/");
            }
            for part in ["loop0p1", "loop0p2"] {
                all[format!("{BLOCKS}{part}")][format!("{SERVICE}.Partition")] = json!({ "Table": text(&format!("{BLOCKS}loop0")) });
            }
            read(&all, &|_| false)
        };
        let whole = image(me, "filesystem");
        assert_eq!(whole.iter().map(|disk| disk.name.as_str()).collect::<Vec<_>>(), ["Old disk.iso"], "its parts hold the same");
        assert_eq!((whole[0].way, whole[0].drive.as_str()), (Way::Detach, "/org/freedesktop/UDisks2/block_devices/loop0"));
        assert_eq!(whole[0].image.as_deref(), Some(Path::new("/home/anna/Old disk.iso")));
        let parts = image(me, "table");
        assert_eq!(parts.iter().map(|disk| disk.name.as_str()).collect::<Vec<_>>(), ["Setup", "EFI"]);
        assert!(image(me + 1, "filesystem").is_empty() && image(me + 1, "table").is_empty(), "an image of the system");

        assert_eq!(device_in("Mapped file /home/a as /dev/loop1.iso as /dev/loop12.\n").as_deref(), Some("loop12"));
        for said in ["", "Mapped file a as /dev/sda.", "Mapped file a as /dev/loop.", "Mapped file a as /dev/loop0/../sda."] {
            assert_eq!(device_in(said), None, "{said}");
        }
    }

    #[test]
    fn disks_inside_the_computer_are_known_by_their_plug() {
        let usb = "/sys/devices/pci0000:00/0000:00:14.0/usb2/2-1/2-1:1.0/host6/target6:0:0/6:0:0:0/block/sdb/sdb1";
        let card = "/sys/devices/pci0000:00/0000:00:1a.0/mmc_host/mmc0/mmc0:0001/block/mmcblk0/mmcblk0p1";
        let sata = "/sys/devices/pci0000:00/0000:00:1f.2/ata1/host0/target0:0:0/0:0:0:0/block/sda/sda1";
        let disc = "/sys/devices/pci0000:00/0000:00:1f.2/ata2/host1/target1:0:0/1:0:0:0/block/sr0";
        let is_card = |device: &str| device.ends_with("/mmc0:0001");
        assert!(can_be_pulled(usb, is_card) && can_be_pulled(card, is_card) && can_be_pulled(disc, is_card));
        assert!(!can_be_pulled(card, |_| false), "soldered memory");
        for place in [sata, "/sys/devices/virtual/block/loop0", "/sys/devices/virtual/block/zram0", ""] {
            assert!(!can_be_pulled(place, is_card), "{place}");
        }
    }

    #[test]
    fn a_disk_keeps_its_number_until_it_is_gone() {
        let list = |time: u64, place: &[&str]| {
            let mut all = objects(&[("sdb1", "stick", "filesystem", "vfat", "A", place)]);
            all[format!("{DRIVES}stick")][format!("{SERVICE}.Drive")]["TimeMediaDetected"]["data"] = time.into();
            read(&all, &|_| true)
        };
        // Any folder that exists does here.
        let open = list(1, &["/"]).is_empty();
        assert!(open, "the root of the system is not a disk");
        let here = std::env::temp_dir();
        let mount = |mut found: Vec<Found>| {
            found[0].places = vec![here.clone()];
            found
        };
        let mut all = All::default();
        all.accept(list(1, &[]));
        assert_eq!((all.disks[0].id, all.disks[0].state), (1, State::Opening));
        all.accept(mount(list(1, &[])));
        assert_eq!((all.disks[0].id, all.disks[0].state), (1, State::Ready));
        // Another stick on the same plug is another disk, and the first one was pulled out.
        all.accept(list(2, &[]));
        assert_eq!((all.disks[0].id, all.disks[0].state, all.lost.len()), (2, State::Opening, 1));
        // Ejected, but still in its plug: nothing opens it again, and nothing is lost.
        all.accept(mount(list(2, &[])));
        all.leaving.insert(format!("{DRIVES}stick"));
        all.accept(list(2, &[]));
        assert!(all.disks[0].state == State::Closed && all.view().as_array().unwrap().is_empty());
        all.leaving.clear();
        assert_eq!(all.view()[0]["state"], "closed", "it did not leave after all");
        all.accept(mount(list(2, &[])));
        all.gone.insert(all.disks[0].found.visit.clone());
        all.accept(list(2, &[]));
        assert!(all.disks[0].state == State::Closed && all.view().as_array().unwrap().is_empty());
        all.accept(Vec::new());
        assert!(all.lost.len() == 1 && all.gone.is_empty());
        // The installer needs the disks.
        all.resting.insert(format!("{DRIVES}stick"));
        all.accept(list(3, &[]));
        assert_eq!(all.view()[0]["state"], "closed");
    }

    /// The drives of a made-up Windows inside a virtual computer, in a session on its screen.
    #[test]
    #[ignore = "writes to the drives of Windows inside the computer"]
    fn real_drives_inside() {
        let (news, disks) = std::sync::mpsc::channel();
        std::thread::spawn(move || listen(move |list| news.send(list).unwrap()));
        while let Ok(list) = disks.recv_timeout(Duration::from_secs(20)) {
            println!("LAB {list}");
        }
        note_letters(&BTreeMap::from([("AABBCCDD".to_owned(), "E".to_owned())]));
        println!("LAB with letters: {}", list());
        for disk in list()["disks"].as_array().unwrap() {
            let (id, top) = (disk["id"].as_u64().unwrap(), format!("/disk:{}", disk["id"]));
            println!("LAB {}: {}", disk["name"], files::list(&top, false).unwrap());
            println!("LAB new folder: {:?}, copy there: {:?}", files::make_folder(&top, "ملفات"), files::copy("inside.txt", &top));
            println!("LAB eject: {:?}, rename: {:?}", eject(id), rename(id, "Other"));
        }
        println!("LAB mounts: {}", fs::read_to_string("/proc/self/mountinfo").unwrap().lines().filter(|line| line.contains("/dev/sd")).collect::<Vec<_>>().join("\n"));
    }

    /// Everything Files does, on the disks that are plugged in while it runs. It writes to them,
    /// so it is only for a virtual computer. Run it with --ignored and a session on its screen.
    #[test]
    #[ignore = "writes to every disk that is plugged in"]
    fn real_disks() {
        let home = files::home();
        for name in ["Documents", ".local/share"] {
            fs::create_dir_all(home.join(name)).unwrap();
        }
        fs::write(home.join("victim"), "untouched").unwrap();
        fs::write(home.join("secret.png"), "secret").unwrap();
        let (news, disks) = std::sync::mpsc::channel();
        owner::set_locked(true);
        std::thread::spawn(move || listen(move |list| news.send(list).unwrap()));
        println!("LAB locked");
        let mut left: u32 = std::env::var("UOS_DISKS").unwrap().parse().unwrap();
        let first = disks.recv_timeout(Duration::from_secs(60));
        println!("LAB while locked: {} {:?}", first.is_err(), fs::read_to_string("/proc/self/mountinfo").unwrap().contains(" /media/"));
        owner::set_locked(false);
        let mut done = HashSet::new();
        while left > 0 {
            let list = disks.recv().unwrap();
            println!("LAB {list}");
            for disk in list["disks"].as_array().unwrap() {
                let (id, state) = (disk["id"].as_u64().unwrap(), disk["state"].as_str().unwrap());
                if state == "opening" || !done.insert((id, state.to_owned())) {
                    continue;
                }
                match state {
                    "ready" => use_disk(id, &home, disk["readOnly"] == true),
                    "locked" => {
                        println!("LAB wrong password: {:?}", unlock(id, "wrong"));
                        println!("LAB right password: {:?}", unlock(id, "open sesame"));
                        continue;
                    }
                    _ => println!("LAB open: {:?}", open(id)),
                }
                left -= 1;
                println!("LAB eject: {:?}", eject(id));
                println!("LAB files after: {:?}; next", files::list(&format!("/disk:{id}"), false));
            }
        }
        let _ = fs::remove_file(home.join("victim"));
        println!("LAB end");
        // From here on, disks are pulled out without ejecting them.
        while let Ok(list) = disks.recv_timeout(Duration::from_secs(90)) {
            println!("LAB {list}");
            for disk in list["disks"].as_array().unwrap().iter().filter(|disk| disk["state"] == "ready") {
                let top = format!("/disk:{}", disk["id"]);
                println!("LAB watched: {:?} {}; next", files::make_folder(&top, "Left"), files::list(&top, false).is_ok());
            }
        }
    }

    fn use_disk(id: u64, home: &std::path::Path, read_only: bool) {
        let top = format!("/disk:{id}");
        let at = |path: &str| format!("{top}/{path}");
        println!("LAB list: {}", files::list(&top, false).unwrap());
        for path in ["etc", "etc/passwd", "home/victim", "p.txt", "up.txt", "pic.png", "../../etc/passwd"] {
            let path = at(path);
            assert!(files::read_text(&path).is_err() && files::list(&path, false).is_err() && files::copy(&path, "Documents").is_err(), "{path}");
            assert!(files::make_folder(&path, "x").is_err() && files::read_picture(&path).is_err(), "{path}");
        }
        if read_only {
            println!("LAB read only: {:?} {:?}", files::make_folder(&top, "x"), files::throw_away(&at("read.txt")));
            return println!("LAB copy: {:?}", files::copy(&at("read.txt"), "Documents"));
        }
        // What a run before this one has left.
        for name in ["Work", "Work 2", "Other", "OTHER", "a:b?"] {
            let _ = files::erase(&at(name));
        }
        let old = home.join("Documents/Work");
        fs::create_dir_all(old.join("ملفات")).unwrap();
        fs::write(old.join("ملفات/a b.txt"), "hello").unwrap();
        fs::write(old.join("big.bin"), vec![7u8; 400 << 10]).unwrap();
        println!("LAB copy: {:?}", files::copy("Documents/Work", &top));
        println!("LAB copy again: {:?}", files::copy("Documents/Work", &top));
        println!("LAB duplicate: {:?}", files::duplicate(&at("Work/big.bin")));
        assert_eq!(files::read_text(&at("Work/ملفات/a b.txt")).unwrap(), "hello");
        println!("LAB rename: {:?} {:?}", files::rename(&at("Work 2"), "Other"), files::rename(&at("Other"), "OTHER"));
        println!("LAB odd names: {:?}", files::rename(&at("OTHER"), "a:b?"));
        println!("LAB move there: {:?}", files::move_into("Documents/Work", &at("Work"), ""));
        assert!(!old.exists() && files::read_text(&at("Work/Work/ملفات/a b.txt")).unwrap() == "hello");
        println!("LAB move back: {:?}", files::move_into(&at("Work/Work"), "Documents", ""));
        assert!(fs::read(old.join("big.bin")).unwrap().len() == 400 << 10 && files::list(&at("Work/Work"), false).is_err());
        println!("LAB tag: {:?}", crate::tags::set(&at("Work"), &json!(["red"])));
        println!("LAB full: {:?}", { fs::write(old.join("huge.bin"), vec![1u8; 60 << 20]).unwrap(); files::copy("Documents/Work", &top) });
        fs::remove_file(old.join("huge.bin")).unwrap();
        println!("LAB move of what is too large: {:?}", { fs::write(home.join("huge"), vec![1u8; 60 << 20]).unwrap(); files::move_into("huge", &top, "") });
        assert_eq!(home.join("huge").metadata().unwrap().len(), 60 << 20);
        println!("LAB trash: {:?}", files::throw_away(&at("Work")));
        println!("LAB in the Trash: {}", files::list_trash().unwrap());
        println!("LAB put back: {:?} {:?}", files::put_back("Work", Some(id)), files::list(&at("Work"), false).map(|list| list.as_array().unwrap().len()));
        println!("LAB trash and empty: {:?} {:?}", files::throw_away(&at("Work")), files::empty_trash());
        println!("LAB erase: {:?}", files::list(&top, false).unwrap().as_array().unwrap().iter().filter(|item| item["name"] != "good.txt")
            .map(|item| files::erase(&at(item["name"].as_str().unwrap()))).collect::<Vec<_>>());
        println!("LAB list: {}", files::list(&top, false).unwrap());
        println!("LAB name: {:?} {:?}", rename(id, "Photos 24"), files::list(&top, false).is_ok());
        assert_eq!(fs::read_to_string(home.join("victim")).unwrap(), "untouched");
        fs::remove_dir_all(old).unwrap();
        let held = fs::File::create(PathBuf::from(root(&id.to_string()).unwrap()).join("held")).unwrap();
        println!("LAB eject while in use: {:?}", eject(id));
        assert!(files::list(&top, false).is_ok(), "it stays open");
        drop(held);
    }
}
