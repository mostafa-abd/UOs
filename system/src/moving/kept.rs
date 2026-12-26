//! The files that the person kept and that are still on the old partition of Windows. They are copied
//! to the home folder, compared, and written down. Nothing is ever erased here: the helper that
//! erases the partition after the last yes reads what this module writes, and that is all they share.
//!
//! ~/.local/share/universal-os/move/kept.json
//!   { "version": 1, "made", "partition": { "drive": "C", "serial": "AABBCCDD" }, "list": "kept.sha256",
//!     "paths": [{ "from", "to", "files", "bytes", "moved" }],   each folder that was kept
//!     "left": [{ "from", "why" }],                              what nobody decided about, or could not be read
//!     "given": ["C:\\..."],                                     what the person said may go with Windows
//!     "known": [{ "from", "why" }],                             what does not come along and needs no answer, such as what the
//!                                                               person left out or what Windows locked for one computer
//!     "programs": [{ "id", "name", "state", "why", "signins" }],  "ready", "ask" or "no", and "waiting" when it is not here yet;
//!                                                               "signins" is "none", "waiting" or "ready"
//!     "shortened": 0,                                           names that were too long, see long_name.rs. "to" and
//!                                                               the list have them as they are here
//!     "complete": false }                                       true only when nothing is missing
//! kept.sha256 beside it: "<sha256>  <path below the home folder>", as sha256sum writes it.

use super::package::{is_in, open_plain, windows_parts, Kept, Package};
use super::place;
use crate::files::{home, why};
use crate::long_name;
use crate::run::Answer;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// Where the helper with more rights opens the old partition, only for reading.
pub fn old_place() -> PathBuf {
    "/run/universal-os/old-windows".into()
}

/// Asks the keeper to open the partition of Windows there, if the installer has kept one. Whether it
/// did is seen afterwards, and the page says so.
pub fn open_old() {
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if !super::package::has_choices() || is_open(&old_place()) {
        return;
    }
    let mut last = LAST.lock().unwrap();
    if last.is_none_or(|last| last.elapsed().as_secs() >= 10) {
        if let Err(reason) = crate::socket::ask(crate::owner::KEEPER, &json!({ "ask": "windows-open" }), |_| ()) {
            eprintln!("The partition of Windows was not opened: {reason}");
        }
        *last = Some(std::time::Instant::now());
    }
}

/// Without a folder from Windows, everything has to come from the drive itself.
pub fn is_reachable(package: &Package) -> bool {
    !package.is_alone || is_open(&old_place())
}

fn is_open(place: &PathBuf) -> bool {
    super::package::places(&fs::read_to_string("/proc/self/mountinfo").unwrap_or_default()).contains(place)
}

pub fn folder() -> PathBuf {
    home().join(".local/share/universal-os/move")
}

/// Windows itself, not files of a person. Everything else is asked about.
const SYSTEM: [&str; 15] = [
    "windows", "$recycle.bin", "$winreagent", "$sysreset", "system volume information", "recovery", "perflogs", "boot", "bootmgr", "bootnxt",
    "pagefile.sys", "hiberfil.sys", "swapfile.sys", "dumpstack.log", "dumpstack.log.tmp",
];

/// Folders of programs. One line for each is enough, but nothing in them goes unsaid.
const PROGRAMS: [&str; 3] = ["program files", "program files (x86)", "programdata"];

const UNDECIDED: &str = "No decision has been made about this item yet";
const REST: &str = "It contains programs and their data. What you chose is transferred, and the rest is erased together with Windows";
const ONLINE: &str = "Only Windows can open it. It may be stored only on the internet. In Windows, please right-click it and select “Always keep on this device”. Then start the transfer here again";
const LINK: &str = "It is only a link to another place, and links are not followed. Please copy what you need to your home folder";
const LINKED: &str = "It is only a link to another place. Links are not transferred";
const AWAY: &str = "The old Windows drive is not available";
const GONE: &str = "It is no longer on the Windows drive";
const NO_PLACE: &str = "It does not have a place in the new system yet";

fn is_of_system(parts: &[String]) -> bool {
    let small: Vec<String> = parts.iter().map(|part| part.to_lowercase()).collect();
    match small.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [name] => SYSTEM.contains(&name) || name == super::package::FOLDER.to_lowercase(),
        ["users", name] => ["default", "default user", "all users", "desktop.ini"].contains(&name),
        ["users", _, name] => name == "ntuser.ini" || name == "desktop.ini" || name.starts_with("ntuser.dat"),
        [.., name] => name == "desktop.ini",
        [] => false,
    }
}

fn is_of_programs(parts: &[String]) -> bool {
    let small: Vec<String> = parts.iter().map(|part| part.to_lowercase()).collect();
    match small.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [name] => PROGRAMS.contains(&name),
        ["users", _, name] => name == "appdata",
        _ => false,
    }
}

/// Windows has ways to keep a file that are unknown here: only on the internet, or packed by itself.
/// Such a file looks like a link that leads nowhere, or like one that has a size and no content.
fn is_unknown(path: &Path, about: &fs::Metadata) -> bool {
    if about.is_symlink() {
        fs::read_link(path).is_ok_and(|to| to.to_string_lossy().starts_with("unsupported reparse"))
    } else {
        about.is_file() && about.len() > 4096 && about.blocks() == 0
    }
}

/// What is in a folder.
fn list(folder: &Path) -> std::io::Result<Vec<fs::DirEntry>> {
    #[cfg(test)]
    tests::broken(folder)?;
    fs::read_dir(folder)?.collect()
}

/// What is at a place, without following a link.
fn look_at(path: &Path) -> std::io::Result<fs::Metadata> {
    #[cfg(test)]
    tests::broken(path)?;
    path.symlink_metadata()
}

fn is_gone(error: &std::io::Error) -> bool {
    matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory)
}

/// Why something that is there does not come along.
fn unread(error: std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::PermissionDenied { "It cannot be read. Access to it was refused".into() } else { why(error) }
}

/// Whether there is a file in a folder, or something that cannot be read. Empty folders are no loss.
fn has_something(path: &Path) -> bool {
    let mut open = vec![path.to_owned()];
    while let Some(path) = open.pop() {
        let Ok(entries) = list(&path) else { return true };
        for entry in entries {
            match look_at(&entry.path()).map(|about| (entry.path(), about)) {
                Ok((path, about)) if about.is_dir() => open.push(path),
                Ok((path, about)) if about.is_symlink() && !is_unknown(&path, &about) => {}
                _ => return true,
            }
        }
    }
    false
}

/// Finds "Users\Name\Videos" below a folder. Windows does not care about capital letters, and links
/// are not followed. Nothing is only found when it is really not there. What is there and cannot be
/// opened is an error, with the reason for the person.
pub fn find_in(root: &Path, parts: &[String]) -> Answer<Option<PathBuf>> {
    let mut found = root.to_owned();
    for part in parts {
        let exact = found.join(part);
        let about = match look_at(&exact) {
            Ok(about) => Some((exact, about)),
            Err(error) if !is_gone(&error) => return Err(unread(error)),
            Err(_) => {
                let small = part.to_lowercase();
                let entries = match list(&found) {
                    Ok(entries) => entries,
                    Err(error) if is_gone(&error) => return Ok(None),
                    Err(error) => return Err(unread(error)),
                };
                let same = entries.iter().find(|entry| entry.file_name().to_str().is_some_and(|name| name.to_lowercase() == small));
                same.map(|entry| look_at(&entry.path()).map(|about| (entry.path(), about)).map_err(unread)).transpose()?
            }
        };
        let Some((next, about)) = about else { return Ok(None) };
        if about.is_symlink() {
            return Err(if is_unknown(&next, &about) { ONLINE } else { LINK }.into());
        }
        found = next;
    }
    Ok(Some(found))
}

/// The place where the partition with this number is open. Windows shows the last 8 letters of it.
fn place_of(serial: &str, names: &[(String, PathBuf)], mounts: &str) -> Option<PathBuf> {
    let device = names.iter().find(|(name, _)| serial.len() == 8 && name.len() == 16 && name.to_ascii_uppercase().ends_with(serial)).map(|(_, device)| device)?;
    mounts.lines().find_map(|line| {
        let (before, after) = line.split_once(" - ")?;
        let is_it = after.split(' ').nth(1).map(Path::new) == Some(device);
        is_it.then(|| super::package::places(&format!("{before} - {after}")).pop())?
    })
}

#[cfg(test)]
thread_local! {
    /// The old partition of one test.
    pub static OLD: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The old partition, if it is open right now.
pub fn old_partition(package: &Package) -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(old) = OLD.take() {
        OLD.set(Some(old.clone()));
        return Some(old);
    }
    let names: Vec<(String, PathBuf)> = fs::read_dir("/dev/disk/by-uuid").into_iter().flatten().flatten()
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path().canonicalize().ok()?))).collect();
    let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let open = super::package::places(&mounts);
    place_of(&package.serial, &names, &mounts).or_else(|| Some(old_place()).filter(|place| open.contains(place)))
}

/// Something of the old computer that is not in the package, on whatever drive it still is. The error
/// is for the person.
pub fn on_old_drives(package: &Package, from: &str) -> Answer<PathBuf> {
    let (drive, parts) = windows_parts(from).filter(|(_, parts)| !parts.is_empty()).ok_or("This part of the package cannot be used")?;
    let old = old_partition(package);
    if drive == package.drive {
        return find_in(&old.ok_or(AWAY)?, &parts)?.ok_or_else(|| GONE.into());
    }
    let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let others = super::package::places(&mounts).into_iter().filter(|place| place != Path::new("/") && Some(place) != old.as_ref());
    let mut reason = format!("It is on drive {drive} of the old computer, and no connected drive contains it. Please connect this drive. Then select “Start” or “Check for Files Again”");
    for place in others {
        match find_in(&place, &parts) {
            Ok(Some(found)) => return Ok(found),
            Ok(None) => {}
            Err(why) => reason = why,
        }
    }
    Err(reason)
}

/// Files and empty folders below a folder, and what cannot come along.
#[derive(Default)]
pub struct Found {
    pub files: Vec<PathBuf>,
    pub empty: Vec<PathBuf>,
    pub not: Vec<(PathBuf, String)>,
    /// They lead to other places, and nobody follows them.
    pub links: Vec<PathBuf>,
}

/// Windows itself puts these links into the folders of a person, for old programs.
const OLD_NAMES: [&str; 16] = [
    "application data", "cookies", "history", "local settings", "my documents", "my music", "my pictures", "my videos", "nethood", "printhood",
    "recent", "sendto", "start menu", "templates", "temporary internet files", "content.ie5",
];

/// Paths below a folder, each in small letters. What has an entry of its own is not part of the
/// folder around it: the longest path that has an entry decides.
pub type Inner = HashSet<Vec<String>>;

fn small(parts: &[String]) -> Vec<String> {
    parts.iter().map(|part| part.to_lowercase()).collect()
}

fn inner_of(package: &Package, drive: char, outer: &[String]) -> Inner {
    let below = package.files.iter().filter_map(|kept| windows_parts(&kept.from)).filter(|(other, parts)| *other == drive && parts.len() > outer.len() && is_in(parts, outer));
    below.map(|(_, parts)| small(&parts[outer.len()..])).collect()
}

pub fn gather(start: &Path, inner: &Inner) -> Found {
    let is_own = |path: &Path| {
        let rest = path.strip_prefix(start).unwrap_or(Path::new(""));
        !inner.is_empty() && inner.contains(&rest.components().map(|part| part.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>())
    };
    let mut found = Found::default();
    let mut open = vec![start.to_owned()];
    while let Some(path) = open.pop() {
        let about = match look_at(&path) {
            Ok(about) => about,
            Err(error) => { found.not.push((path, unread(error))); continue }
        };
        if is_unknown(&path, &about) {
            found.not.push((path, ONLINE.into()));
        } else if about.is_file() {
            found.files.push(path);
        } else if about.is_dir() {
            match list(&path) {
                Ok(entries) if entries.is_empty() => found.empty.push(path),
                Ok(entries) => open.extend(entries.iter().map(fs::DirEntry::path).filter(|path| !is_own(path))),
                Err(error) => found.not.push((path, unread(error))),
            }
        } else if about.is_symlink() && !path.file_name().is_some_and(|name| OLD_NAMES.contains(&name.to_string_lossy().to_lowercase().as_str())) {
            found.links.push(path);
        }
    }
    found.files.sort();
    found
}

fn windows_name(drive: char, parts: &[String]) -> String {
    format!("{drive}:\\{}", parts.join("\\"))
}

/// What is on the old partition and nobody decided about: a film in a folder that no list knew.
fn undecided(root: &Path, drive: char, decided: &[Vec<String>]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut open: Vec<Vec<String>> = vec![Vec::new()];
    while let Some(parts) = open.pop() {
        let folder = parts.iter().fold(root.to_owned(), |path, part| path.join(part));
        let entries = match list(&folder) {
            Ok(entries) => entries,
            Err(error) => {
                found.push((windows_name(drive, &parts), unread(error)));
                continue;
            }
        };
        for entry in entries {
            let mut inner = parts.clone();
            inner.push(entry.file_name().to_string_lossy().into_owned());
            if is_of_system(&inner) || decided.iter().any(|one| is_in(&inner, one)) {
                continue;
            }
            let kind = match look_at(&entry.path()) {
                Ok(kind) => kind,
                Err(error) => {
                    found.push((windows_name(drive, &inner), unread(error)));
                    continue;
                }
            };
            if is_unknown(&entry.path(), &kind) {
                found.push((windows_name(drive, &inner), ONLINE.to_owned()));
                continue;
            }
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() && is_of_programs(&inner) {
                if has_something(&entry.path()) {
                    found.push((windows_name(drive, &inner), REST.to_owned()));
                }
                continue;
            }
            let has_people = inner.len() < 2 && inner[0].eq_ignore_ascii_case("users") || inner.len() == 2 && parts[0].eq_ignore_ascii_case("users");
            if kind.is_dir() && (has_people || decided.iter().any(|one| is_in(one, &inner))) {
                open.push(inner);
            } else if !kind.is_dir() || has_something(&entry.path()) {
                found.push((windows_name(drive, &inner), UNDECIDED.to_owned()));
            }
        }
    }
    found.sort();
    found
}

/// What was written down before. An unfinished last line is left out.
fn read_list(text: &str) -> HashMap<String, String> {
    let whole = text.rfind('\n').map_or("", |end| &text[..end]);
    whole.lines().filter_map(|line| Some((line.get(66..)?.to_owned(), line.get(..64)?.to_owned()))).collect()
}

struct Move<'a> {
    home: &'a Path,
    folder: &'a Path,
    old: Option<PathBuf>,
    /// Programs, or parts of them, that are not in place yet, and why. Their data may be nowhere else.
    waiting: Vec<(String, String)>,
    /// The state of each program, for the last question before Windows goes.
    programs: Value,
    /// Links in the data of programs, which stayed behind.
    links: Vec<String>,
}

/// The time of the last change. NTFS counts in steps of 100 nanoseconds.
fn time(about: &fs::Metadata) -> (i64, i64) {
    (about.mtime(), about.mtime_nsec() / 100)
}

/// Where an entry is in the package: at a place of its own, or in the folder around it.
fn in_package(package: &Package, kept: &Kept, parts: &[String]) -> Option<PathBuf> {
    let there = |path: PathBuf| path.symlink_metadata().is_ok().then_some(path);
    if let Some(inside) = &kept.inside {
        return there(package.root.join(inside));
    }
    let around = package.files.iter().filter_map(|outer| Some((outer.inside.as_ref()?, windows_parts(&outer.from)?))).filter(|(_, (drive, outer))| *drive == package.drive && outer.len() < parts.len() && is_in(parts, outer));
    let (inside, (_, outer)) = around.max_by_key(|(_, (_, outer))| outer.len())?;
    find_in(&package.root.join(inside), &parts[outer.len()..]).ok()?
}

/// Copies all that was kept, and writes down how far it is. Called again, it goes on.
fn run(package: &Package, places: &Move, now: &str, tell: &mut dyn FnMut(&Value) -> bool) -> Answer<Value> {
    fs::create_dir_all(places.folder).map_err(why)?;
    let (note, list) = (places.folder.join("kept.json"), places.folder.join("kept.sha256"));
    let before: Value = fs::read_to_string(&note).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    let same = before["partition"]["serial"] == package.serial.as_str();
    let given: Vec<Value> = before["given"].as_array().filter(|_| same).cloned().unwrap_or_default();
    let is_given = |from: &str| given.iter().any(|one| one.as_str() == Some(from));
    let text = if same { fs::read_to_string(&list).unwrap_or_default() } else { String::new() };
    let known = read_list(&text);
    // The rest of a line that a power cut has left would spoil the next one.
    let clean = text.rfind('\n').map_or("", |end| &text[..=end]);
    crate::safe::write(&list, clean.as_bytes(), 0o600).map_err(why)?;
    let mut out = OpenOptions::new().append(true).mode(0o600).open(&list).map_err(why)?;

    // Until the end of this round, the last one counts for nothing.
    close(places.folder)?;
    // Which entries came from the old drive just now.
    let mut from_old: HashSet<&str> = HashSet::new();
    let sums = if package.files.iter().any(|kept| kept.inside.is_some()) { package.sums()? } else { Default::default() };

    let (mut paths, mut left): (Vec<Value>, Vec<(String, String)>) = (Vec::new(), Vec::new());
    let mut decided: Vec<Vec<String>> = Vec::new();
    let mut is_stopped = false;
    let mut long = HashSet::new();
    let mut links = places.links.clone();
    for kept in &package.files {
        let Some((drive, parts)) = windows_parts(&kept.from).filter(|(drive, _)| *drive == package.drive) else { continue };
        decided.push(parts.clone());
        if !kept.keep || is_given(&kept.from) {
            continue;
        }
        let Some(to) = &kept.to else {
            left.push((kept.from.clone(), NO_PLACE.into()));
            continue;
        };
        let inner = inner_of(package, drive, &parts);
        let on_drive = || find_in(places.old.as_ref().ok_or(AWAY)?, &parts)?.ok_or_else(|| GONE.to_owned());
        let start = match in_package(package, kept, &parts) {
            Some(path) => Ok(path),
            None => on_drive().inspect(|_| { from_old.insert(&kept.from); }),
        };
        let mut entry = json!({ "from": windows_name(drive, &parts), "to": format!("~/{}", long_name::fit_path(to).display()), "files": 0, "bytes": 0, "moved": false });
        let start = match start {
            Ok(start) => start,
            // Windows had nothing to pack: all that is in this folder has an entry of its own.
            Err(reason) if kept.inside.is_some() && !inner.is_empty() && [AWAY, GONE].contains(&reason.as_str()) => {
                entry["moved"] = true.into();
                paths.push(entry);
                continue;
            }
            Err(reason) => {
                left.push((kept.from.clone(), reason));
                paths.push(entry);
                continue;
            }
        };
        let is_packed = start.starts_with(&package.root);
        let Found { files, empty, not: mut missing, links: more_links } = gather(&start, &inner);
        let (mut count, mut bytes) = (0u64, 0u64);
        let base = place::below(places.home, to);
        for file in files {
            if is_stopped {
                break;
            }
            let rest = file.strip_prefix(&start).unwrap_or(Path::new(""));
            let relative = if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) };
            let target = base.clone().and_then(|_| place::below(places.home, &relative));
            let done = target.and_then(|target| {
                long.extend(place::long_names([relative.as_path()]));
                let short = long_name::fit_path(&relative);
                let name = short.to_str().filter(|name| !name.contains('\n')).ok_or("This name cannot be used here")?;
                let (from, there) = (file.metadata().map_err(why)?, target.symlink_metadata().ok());
                // One that is newer was changed by the person after it came, and stays as it is. The
                // keeper has the same rule.
                let is_known = known.contains_key(name)
                    && there.is_some_and(|there| there.is_file() && (there.len() == from.len() && time(&there) == time(&from) || there.len() > 0 && time(&there) > time(&from)));
                if !is_known {
                    let mut on_bytes = |size: u64| tell(&json!({ "file": name, "bytes": size }));
                    // What came with the package has a checksum from Windows.
                    let wanted = is_packed.then(|| {
                        let path = file.strip_prefix(&package.root).unwrap_or(&file);
                        sums.get(path).ok_or_else(|| format!("This file does not belong to the package: {}", path.display()))
                    });
                    let (sum, _) = place::put_file(&file, &target, wanted.transpose()?.map(String::as_str), &mut on_bytes)?;
                    // The line comes last, when the copy is on the disk and right.
                    writeln!(out, "{sum}  {name}").and_then(|()| out.sync_data()).map_err(why)?;
                }
                Ok(from.len())
            });
            match done {
                Ok(size) => { count += 1; bytes += size }
                Err(reason) if reason == place::STOPPED => is_stopped = true,
                Err(reason) => missing.push((file, reason)),
            }
        }
        for folder in empty {
            let relative = to.join(folder.strip_prefix(&start).unwrap_or(Path::new("")));
            if let Err(reason) = base.clone().and_then(|_| place::below(places.home, &relative)).and_then(|target| place::make_folder(&target)) {
                missing.push((folder, reason));
            }
        }
        let name = |path: &Path| {
            let rest = path.strip_prefix(&start).unwrap_or(Path::new(""));
            let more = rest.components().map(|part| part.as_os_str().to_string_lossy().into_owned());
            windows_name(drive, &parts.iter().cloned().chain(more).collect::<Vec<_>>())
        };
        links.extend(more_links.iter().map(|path| name(path)));
        missing.retain(|(path, _)| !is_given(&name(path)));
        // One line for the whole folder says enough when the disk is full.
        if let Some((_, reason)) = missing.iter().find(|(_, reason)| place::is_full(reason)).cloned() {
            missing.retain(|(_, reason)| !place::is_full(reason));
            missing.push((start.clone(), reason));
        }
        entry["files"] = count.into();
        entry["bytes"] = bytes.into();
        entry["moved"] = (missing.is_empty() && !is_stopped).into();
        paths.push(entry);
        left.extend(missing.iter().map(|(path, reason)| (name(path), reason.clone())));
    }
    if let Some(old) = &places.old {
        for program in &package.programs {
            decided.extend(program.parts.iter().filter_map(|part| windows_parts(&part.from)).filter(|(drive, _)| *drive == package.drive).map(|(_, parts)| parts));
        }
        decided.extend(package.known.iter().filter_map(|(from, _)| windows_parts(from)).filter(|(drive, _)| *drive == package.drive).map(|(_, parts)| parts));
        left.extend(undecided(old, package.drive, &decided).into_iter().filter(|(from, _)| !is_given(from)));
        for from in package.lost.iter().filter(|from| !is_given(from)) {
            let Some((_, parts)) = windows_parts(from).filter(|(drive, _)| *drive == package.drive) else { continue };
            // The person left it out, or its folder was copied from the old drive just now.
            if package.decides(package.drive, &parts).is_some_and(|kept| !kept.keep || from_old.contains(kept.from.as_str())) {
                continue;
            }
            match find_in(old, &parts) {
                Ok(None) => {}
                Ok(Some(_)) => left.push((from.clone(), "This item could not be copied in Windows".into())),
                Err(reason) => left.push((from.clone(), reason)),
            }
        }
    }
    left.extend(places.waiting.iter().filter(|(name, _)| !is_given(name)).cloned());
    let is_full = left.iter().any(|(_, reason)| place::is_full(reason));
    let all_moved = paths.iter().all(|path| path["moved"] == true || path["from"].as_str().is_some_and(is_given));
    // Without the old partition nobody knows what else is on it.
    let complete = !is_stopped && places.old.is_some() && left.is_empty() && all_moved;
    let named = package.known.iter().map(|(from, why)| (from.as_str(), *why)).chain(links.iter().map(|from| (from.as_str(), LINKED)));
    let known: Vec<Value> = named.map(|(from, why)| json!({ "from": from, "why": why })).collect();
    let result = json!({
        "version": 1, "made": now, "partition": { "drive": package.drive.to_string(), "serial": package.serial }, "list": "kept.sha256",
        "paths": paths, "left": left.iter().map(|(from, why)| json!({ "from": from, "why": why })).collect::<Vec<_>>(), "given": given, "known": known, "programs": places.programs, "full": is_full, "shortened": long.len(), "complete": complete,
    });
    crate::safe::write(&note, result.to_string().as_bytes(), 0o600).map_err(why)?;
    Ok(result)
}

/// Takes back that all is there, until somebody has looked again.
fn close(folder: &Path) -> Answer<()> {
    let note = folder.join("kept.json");
    let mut all: Value = fs::read_to_string(&note).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    if all["complete"] != true {
        return Ok(());
    }
    all["complete"] = false.into();
    crate::safe::write(&note, all.to_string().as_bytes(), 0o600).map_err(why)
}

pub fn reopen() -> Answer<()> {
    close(&folder())
}

pub fn move_all(package: &Package, waiting: Vec<(String, String)>, programs: Value, links: Vec<String>, tell: &mut dyn FnMut(&Value) -> bool) -> Answer<Value> {
    let now = crate::run::run("date", &["--utc", "+%Y-%m-%dT%H:%M:%SZ"], 5)?;
    let (home, folder) = (home(), folder());
    run(package, &Move { home: &home, folder: &folder, old: old_partition(package), waiting, programs, links }, now.trim(), tell)
}

pub fn state() -> Value {
    let text = fs::read_to_string(folder().join("kept.json")).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// The person has looked at something that is left and says that it may go together with Windows.
pub fn give(from: &str) -> Answer<Value> {
    let mut all = state();
    let is_left = all["left"].as_array().is_some_and(|left| left.iter().any(|one| one["from"] == from));
    let Some(given) = all["given"].as_array_mut().filter(|_| is_left) else { return Err("This item is no longer in the list".into()) };
    given.push(from.into());
    if let Some(left) = all["left"].as_array_mut() {
        left.retain(|one| one["from"] != from);
    }
    // The next round looks at everything again, and only it may say that all is there.
    all["complete"] = false.into();
    crate::safe::write(&folder().join("kept.json"), all.to_string().as_bytes(), 0o600).map_err(why)?;
    Ok(all)
}

/// Something is missing after all, so an earlier yes to leave it behind does not count any more.
pub fn take_back(from: &str) -> Answer<()> {
    let mut all = state();
    let Some(given) = all["given"].as_array_mut() else { return Ok(()) };
    given.retain(|one| one != from);
    all["complete"] = false.into();
    crate::safe::write(&folder().join("kept.json"), all.to_string().as_bytes(), 0o600).map_err(why)
}

/// Reads every copy once more, just before the last yes. Files that the person changed or moved
/// since then are named, so that nothing goes away because of an old note.
pub fn look_again(home: &Path, list: &str) -> Vec<String> {
    let is_right = |name: &str, sum: &str| {
        open_plain(&home.join(name)).ok().and_then(|file| super::package::sum_of(file, |_| ()).ok()).as_deref() == Some(sum)
    };
    let mut changed: Vec<String> = read_list(list).into_iter().filter(|(name, sum)| !is_right(name, sum)).map(|(name, _)| name).collect();
    changed.sort();
    changed
}

pub fn changed() -> Vec<String> {
    look_again(&home(), &fs::read_to_string(folder().join("kept.sha256")).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::super::package::tests::Made;
    use super::super::place::tests::long;
    use super::*;
    use std::os::unix::fs::symlink;

    fn go(_: &Value) -> bool {
        true
    }

    thread_local! {
        static BROKEN: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    }

    /// A place that the disk cannot read any more, for one test.
    pub(super) fn broken(path: &Path) -> std::io::Result<()> {
        if BROKEN.with_borrow(|one| one.as_deref() == Some(path)) { Err(std::io::Error::from_raw_os_error(libc::EIO)) } else { Ok(()) }
    }

    /// An old drive with some files, a package with these entries, and what is known after a round.
    struct Round {
        made: Made,
        old: PathBuf,
        list: Value,
    }

    impl Round {
        fn new(name: &str, entries: Value, packed: &[(&str, &str)], files: &[&str]) -> Self {
            let list = json!({ "version": 1, "from": { "drive": "C", "serial": "AABB-CCDD", "user": "C:\\Users\\Sam" }, "files": entries, "programs": [] });
            let made = Made::new(name, &list, packed);
            let old = made.0.join("old");
            fs::create_dir_all(&old).unwrap();
            for path in files {
                fs::create_dir_all(old.join(path).parent().unwrap()).unwrap();
                fs::write(old.join(path), path).unwrap();
            }
            Round { made, old, list }
        }

        fn package(&self) -> Package {
            Package::open(&self.made.package()).unwrap()
        }

        fn run(&self) -> Value {
            let (home, folder) = (self.made.home(), self.made.0.join("note"));
            run(&self.package(), &Move { home: &home, folder: &folder, old: Some(self.old.clone()), waiting: Vec::new(), programs: Value::Null, links: Vec::new() }, "now", &mut go).unwrap()
        }

        /// Every file in the home folder, and every empty folder with "/" at its end.
        fn home(&self) -> Vec<String> {
            let home = self.made.home();
            let (mut all, mut open) = (Vec::new(), vec![home.clone()]);
            while let Some(folder) = open.pop() {
                let inside: Vec<PathBuf> = fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().path()).collect();
                if inside.is_empty() && folder != home {
                    all.push(format!("{}/", folder.strip_prefix(&home).unwrap().display()));
                }
                for path in inside {
                    if path.is_dir() { open.push(path) } else { all.push(path.strip_prefix(&home).unwrap().display().to_string()) }
                }
            }
            all.sort();
            all
        }
    }

    fn names(list: &Value) -> Vec<(&str, &str)> {
        list.as_array().unwrap().iter().map(|one| (one["from"].as_str().unwrap(), one["why"].as_str().unwrap())).collect()
    }

    fn entry(from: &str, keep: bool, to: Option<&str>) -> Value {
        json!({ "from": format!("C:\\{from}"), "keep": keep, "to": to.map(|to| format!("~/{to}")), "place": "stays", "in": null })
    }

    #[test]
    fn the_longest_path_with_an_entry_decides() {
        let entries = json!([
            entry("Users\\Sam\\Videos", true, Some("Videos")), entry("users\\sam\\VIDEOS\\trip", false, None),
            entry("Users\\Sam\\Videos\\Trip\\Best", true, Some("Best")), entry("Users\\Sam\\Videos\\Trip\\Best\\raw.mov", false, None),
            entry("Users\\Sam\\Videos\\Work", true, Some("Work")), entry("Users\\Sam\\Videos\\long.mp4", false, None)
        ]);
        let files = [
            "Users/Sam/Videos/a.mp4", "Users/Sam/Videos/long.mp4", "Users/Sam/Videos/Trip/b.mp4", "Users/Sam/Videos/Trip/Best/c.mp4",
            "Users/Sam/Videos/Trip/Best/raw.mov", "Users/Sam/Videos/Trip 2/d.mp4", "Users/Sam/Videos/Work/e.mp4", "Users/Sam/Videos/In/Trip/f.mp4",
        ];
        let round = Round::new("longest", entries, &[], &files);
        let result = round.run();
        assert_eq!(round.home(), ["Best/c.mp4", "Videos/In/Trip/f.mp4", "Videos/Trip 2/d.mp4", "Videos/a.mp4", "Work/e.mp4"]);
        assert_eq!(names(&result["left"]), []);
        assert_eq!(result["complete"], true);
        let counts: Vec<u64> = result["paths"].as_array().unwrap().iter().filter_map(|path| path["files"].as_u64()).collect();
        assert_eq!(counts, [3, 1, 1]);
        // The list that is compared before the last yes has the same files.
        assert_eq!(fs::read_to_string(round.made.0.join("note/kept.sha256")).unwrap().lines().count(), 5);
        let known = names(&result["known"]);
        for from in ["C:\\users\\sam\\VIDEOS\\trip", "C:\\Users\\Sam\\Videos\\Trip\\Best\\raw.mov", "C:\\Users\\Sam\\Videos\\long.mp4"] {
            assert!(known.contains(&(from, "You chose to leave it out")), "{from}: {known:?}");
        }
    }

    #[test]
    fn the_longest_path_also_decides_in_the_package() {
        let mut outer = entry("Films", true, Some("Films"));
        outer["place"] = "package".into();
        outer["in"] = "files/C/Films".into();
        let packed = [("files/C/Films/a", "a"), ("files/C/Films/Trip/b", "b"), ("files/C/Films/Trip/Best/c", "c"), ("files/C/Films/Trip 2/d", "d")];
        let entries = json!([outer, entry("films\\TRIP", false, None), entry("Films\\Trip\\Best", true, Some("Best"))]);
        let round = Round::new("longest-packed", entries, &packed, &["Films/a", "Films/Trip/b"]);
        let result = round.run();
        assert_eq!(round.home(), ["Best/c", "Films/Trip 2/d", "Films/a"]);
        assert_eq!((names(&result["left"]), &result["complete"]), (vec![], &json!(true)));
    }

    #[test]
    fn a_folder_with_nothing_of_its_own_is_neither_missing_nor_empty() {
        let mut packed = entry("Packed", true, Some("Packed"));
        packed["place"] = "package".into();
        packed["in"] = "files/C/Packed".into();
        let entries = json!([
            entry("Outer", true, Some("Outer")), entry("Outer\\One", false, None), entry("Outer\\In\\Two", true, Some("Two")),
            packed, entry("Packed\\Big", false, None)
        ]);
        let round = Round::new("hollow", entries, &[], &["Outer/One/a", "Outer/In/Two/b", "Packed/Big/c"]);
        let result = round.run();
        assert_eq!(round.home(), ["Two/b"]);
        assert_eq!((names(&result["left"]), &result["complete"]), (vec![], &json!(true)));
    }

    #[test]
    fn an_inner_entry_without_a_place_is_said() {
        let round = Round::new("no-place", json!([entry("Outer", true, Some("Outer")), entry("Outer\\In", true, None)]), &[], &["Outer/a", "Outer/In/b"]);
        let result = round.run();
        assert_eq!(round.home(), ["Outer/a"]);
        assert_eq!(names(&result["left"]), [("C:\\Outer\\In", "It does not have a place in the new system yet")]);
        assert_eq!(result["complete"], false);
    }

    #[test]
    fn what_was_left_out_by_choice_is_not_called_lost() {
        let mut round = Round::new("choice", json!([]), &[], &["Outer/a", "Outer/Out/b", "Outer/c"]);
        round.list["files"] = json!([entry("Outer", true, Some("Outer")), entry("Outer\\Out", false, None)]);
        round.list["left"] = json!([{ "from": "C:\\outer\\out\\b", "why": "could not be read" }, { "from": "C:\\Outer\\c", "why": "can be downloaded again" }]);
        fs::write(round.made.package().join("move.json"), round.list.to_string()).unwrap();
        let result = round.run();
        assert_eq!((names(&result["left"]), &result["complete"]), (vec![], &json!(true)));
        // The folder around it was copied, and this file with it.
        assert_eq!(round.home(), ["Outer/a", "Outer/c"]);
        assert_eq!(names(&result["known"]), [("C:\\Outer\\Out", "You chose to leave it out")]);
    }

    #[test]
    fn the_size_of_a_folder_does_not_count_what_was_left_out() {
        let sized = |mut one: Value, bytes: u64| { one["bytes"] = bytes.into(); one["count"] = 1.into(); one };
        let entries = json!([sized(entry("Outer", true, Some("Outer")), 900), entry("Outer\\Big", false, None), sized(entry("Other", true, Some("Other")), 5)]);
        let round = Round::new("size", entries, &[], &["Outer/a", "Outer/Big/b"]);
        let view = round.package().view();
        // It is only known after the files were counted.
        assert_eq!((&view["files"][0]["bytes"], &view["files"][1]["bytes"]), (&json!(0), &json!(5)));
        assert_eq!(round.run()["paths"][0]["bytes"], "Outer/a".len());
    }

    /// Windows allows names that no disk of a test takes, so here only the new place has one.
    #[test]
    fn a_name_that_is_too_long_is_shortened_and_counted() {
        let long = long();
        let entries = json!([entry("Short", true, Some(&format!("Videos/{long}"))), entry("file.mp4", true, Some(&format!("{long}.mp4")))]);
        let round = Round::new("long-place", entries, &[], &["Short/a", "Short/b", "file.mp4"]);
        let result = round.run();
        assert_eq!((names(&result["left"]), &result["complete"], &result["shortened"]), (vec![], &json!(true), &json!(2)));
        // The keeper looks at the places that the note and the list name.
        let list = fs::read_to_string(round.made.0.join("note/kept.sha256")).unwrap();
        assert!(list.lines().count() == 3 && look_again(&round.made.home(), &list).is_empty());
        let to = result["paths"][1]["to"].as_str().unwrap();
        assert!(to.ends_with(".mp4") && round.made.home().join(&to[2..]).is_file());
        run(&round.package(), &Move { home: &round.made.home(), folder: &round.made.0.join("note"), old: Some(round.old.clone()), waiting: Vec::new(), programs: Value::Null, links: Vec::new() }, "now", &mut |_| panic!("nothing is copied twice")).unwrap();
    }

    #[test]
    fn what_the_person_changed_here_stays() {
        let round = Round::new("edited", json!([entry("Docs", true, Some("Docs"))]), &[], &["Docs/plan.txt", "Docs/gone.txt", "Docs/same.txt"]);
        assert_eq!(round.run()["complete"], true);
        let docs = round.made.home().join("Docs");
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        fs::write(docs.join("plan.txt"), "a newer plan").unwrap();
        for name in ["plan.txt", "same.txt"] {
            fs::File::options().write(true).open(docs.join(name)).unwrap().set_modified(later).unwrap();
        }
        fs::remove_file(docs.join("gone.txt")).unwrap();
        for _ in 0..2 {
            let result = round.run();
            assert_eq!(fs::read_to_string(docs.join("plan.txt")).unwrap(), "a newer plan");
            assert_eq!(round.home(), ["Docs/gone.txt", "Docs/plan.txt", "Docs/same.txt"]);
            assert_eq!((&result["complete"], &result["paths"][0]["files"]), (&json!(true), &json!(3)));
        }
    }

    fn made(name: &str) -> (Made, Package) {
        let list = json!({
            "version": 1, "from": { "drive": "C", "serial": "AABB-CCDD", "user": "C:\\Users\\Sam" },
            "files": [
                { "from": "C:\\Users\\Sam\\Downloads", "keep": true, "to": "~/Downloads", "place": "stays" },
                { "from": "C:\\Users\\Sam\\Old", "keep": false, "to": null, "place": "stays" },
                { "from": "D:\\Films", "keep": true, "to": null, "place": "stays" }
            ],
            "programs": []
        });
        let made = Made::new(name, &list, &[]);
        for (path, text) in [
            ("users/Sam/Downloads/a.txt", "a"), ("users/Sam/Downloads/in/b.txt", "bb"), ("users/Sam/Old/x", "x"), ("Windows/system.ini", "s"),
            ("users/Sam/ntuser.dat.LOG1", "n"), ("pagefile.sys", "p"),
        ] {
            let full = made.0.join("old").join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, text).unwrap();
        }
        let package = Package::open(&made.package()).unwrap();
        (made, package)
    }

    #[test]
    fn two_folders_with_the_same_new_place_stay_apart() {
        let entries = json!([
            entry("Sam", true, Some("From Windows/Sam")), entry("Sam\\Trip", true, Some("From Windows/Sam/Trip")), entry("Sam\\Other", true, Some("Other")),
            entry("Users\\Sam\\Contacts", true, Some("From Windows/Sam/Contacts")), entry("Users\\Sam\\Trip", true, Some("From Windows/Sam/Trip")),
            entry("a\\plan.doc", true, Some("plan.doc")), entry("b\\plan.doc", true, Some("plan.doc"))
        ]);
        let files = ["Sam/Contacts/x", "Sam/Trip/a", "Sam/Other/b", "Users/Sam/Contacts/x", "Users/Sam/Trip/a", "a/plan.doc", "b/plan.doc"];
        let round = Round::new("same-place", entries, &[], &files);
        let first = round.run();
        assert_eq!((names(&first["left"]), &first["complete"]), (vec![], &json!(true)));
        let home = round.home();
        assert_eq!(home.len(), files.len(), "{home:?}");
        let text = |path: &str| fs::read_to_string(round.made.home().join(path)).unwrap();
        assert_eq!((text("From Windows/Sam (2)/Contacts/x"), text("From Windows/Sam (2)/Trip/a")), ("Sam/Contacts/x".into(), "Sam/Trip/a".into()));
        assert_eq!((text("From Windows/Sam/Contacts/x"), text("plan.doc"), text("plan (2).doc")), ("Users/Sam/Contacts/x".into(), "a/plan.doc".into(), "b/plan.doc".into()));
        // Each path in the note leads to its files, and every round says the same.
        for path in first["paths"].as_array().unwrap() {
            assert!(round.made.home().join(&path["to"].as_str().unwrap()[2..]).exists(), "{path}");
        }
        assert_eq!(round.run()["paths"], first["paths"]);
        assert_eq!(round.home(), home);
        assert_eq!(fs::read_to_string(round.made.0.join("note/kept.sha256")).unwrap().lines().count(), files.len());
    }

    #[test]
    fn a_full_disk_is_said_and_the_next_round_goes_on() {
        let round = Round::new("no-room", json!([entry("Films", true, Some("Films")), entry("Notes", true, Some("Notes"))]), &[], &["Films/a.mp4", "Films/b.mp4", "Notes/c"]);
        place::take_needed();
        place::tests::ROOM.set(Some(place::RESERVE + 8));
        let result = round.run();
        assert_eq!(names(&result["left"]), [("C:\\Films", place::FULL)]);
        assert_eq!((&result["full"], &result["complete"], &result["paths"][0]["moved"]), (&json!(true), &json!(false), &json!(false)));
        assert_eq!(round.home(), ["Notes/c"]);
        assert_eq!(place::take_needed(), Some(22));
        assert!(round.old.join("Films/a.mp4").is_file());
        place::tests::ROOM.set(Some(place::RESERVE + 100));
        assert_eq!(round.run()["complete"], true);
        assert_eq!(round.home(), ["Films/a.mp4", "Films/b.mp4", "Notes/c"]);
    }

    const CLOUD: &str = "unsupported reparse tag 0x9000601a";

    #[test]
    fn what_only_windows_can_open_is_not_called_gone() {
        let entries = json!([entry("Users\\Sam\\OneDrive", true, Some("OneDrive")), entry("Users\\Sam\\OneDrive\\Work", true, Some("Work")), entry("plan.doc", true, Some("plan.doc")),
            entry("hollow", true, Some("hollow"))]);
        let round = Round::new("cloud", entries, &[], &[]);
        fs::create_dir_all(round.old.join("Users/Sam")).unwrap();
        symlink(CLOUD, round.old.join("Users/Sam/OneDrive")).unwrap();
        symlink(CLOUD, round.old.join("plan.doc")).unwrap();
        fs::File::create(round.old.join("hollow")).unwrap().set_len(1 << 20).unwrap();
        let result = round.run();
        let left = names(&result["left"]);
        assert_eq!(left.iter().map(|one| one.0).collect::<Vec<_>>(), ["C:\\Users\\Sam\\OneDrive", "C:\\Users\\Sam\\OneDrive\\Work", "C:\\plan.doc", "C:\\hollow"]);
        assert!(left.iter().all(|one| one.1.contains("“Always keep on this device”")), "{left:?}");
        assert!(result["complete"] == false && result["paths"].as_array().unwrap().iter().all(|path| path["moved"] == false));
    }

    #[test]
    fn a_link_stays_behind_and_is_named() {
        let round = Round::new("links", json!([entry("Docs", true, Some("Docs"))]), &[], &["Docs/a", "Docs/In/b"]);
        for name in ["Films", "In/My Music"] {
            symlink("/etc", round.old.join("Docs").join(name)).unwrap();
        }
        let result = round.run();
        assert_eq!(round.home(), ["Docs/In/b", "Docs/a"]);
        // The one that Windows makes itself is not worth a word.
        assert_eq!(names(&result["known"]), [("C:\\Docs\\Films", LINKED)]);
        assert_eq!((names(&result["left"]), &result["complete"]), (vec![], &json!(true)));
    }

    #[test]
    fn what_cannot_be_read_is_not_called_gone() {
        let entries = json!([entry("Outer", true, Some("Outer")), entry("Deep\\in", true, Some("Deep")), entry("Stuff\\In", false, None)]);
        // A folder that is copied, one on the way to an entry, one that nobody decided about, and the entry itself.
        let places = [("Outer/In", "C:\\Outer\\In"), ("Deep", "C:\\Deep\\in"), ("Stuff", "C:\\Stuff"), ("Outer", "C:\\Outer"), ("Outer/a", "C:\\Outer\\a")];
        let mut wrong = Vec::new();
        for (at, (broken, named)) in places.into_iter().enumerate() {
            let round = Round::new(&format!("broken-{at}"), entries.clone(), &[], &["Outer/a", "Outer/In/b", "Deep/In/c", "Stuff/In/d"]);
            BROKEN.set(Some(round.old.join(broken)));
            let result = round.run();
            BROKEN.set(None);
            let is_said = names(&result["left"]).iter().any(|one| one.0 == named && one.1.contains("cannot be read"));
            if !is_said || result["complete"] != false {
                wrong.push(format!("{broken}: {}", result["left"]));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn kept_files_move_and_are_written_down() {
        let (made, package) = made("kept");
        let (home, folder) = (made.home(), made.0.join("note"));
        fs::create_dir_all(home.join("Downloads")).unwrap();
        fs::write(home.join("Downloads/a.txt"), "own").unwrap();
        symlink("/etc", made.0.join("old/users/Sam/Downloads/link")).unwrap();
        let places = Move { home: &home, folder: &folder, old: Some(made.0.join("old")), waiting: Vec::new(), programs: Value::Null, links: Vec::new() };
        let result = run(&package, &places, "now", &mut go).unwrap();
        assert_eq!(result["complete"], true, "{result}");
        assert_eq!((&result["paths"][0]["files"], &result["paths"][0]["bytes"], &result["paths"][0]["moved"]), (&json!(2), &json!(3), &json!(true)));
        assert_eq!(fs::read_to_string(home.join("Downloads/in/b.txt")).unwrap(), "bb");
        assert_eq!(fs::read_to_string(home.join("Downloads/a.txt.before-move")).unwrap(), "own");
        // Nothing is erased on the old drive.
        assert!(made.0.join("old/users/Sam/Downloads/a.txt").exists());
        let list = fs::read_to_string(folder.join("kept.sha256")).unwrap();
        assert_eq!(list.lines().count(), 2);
        assert!(look_again(&home, &list).is_empty());
        // A second round copies nothing, also after half a line.
        fs::write(folder.join("kept.sha256"), format!("{list}abc")).unwrap();
        run(&package, &places, "now", &mut |_| panic!("nothing is copied twice")).unwrap();
        assert_eq!(fs::read_to_string(folder.join("kept.sha256")).unwrap(), list);
        fs::write(home.join("Downloads/a.txt"), "changed").unwrap();
        assert_eq!(look_again(&home, &list), ["Downloads/a.txt"]);
    }

    #[test]
    fn a_film_that_nobody_knew_keeps_the_old_drive() {
        let (made, package) = made("film");
        let (home, folder) = (made.home(), made.0.join("note"));
        fs::create_dir_all(made.0.join("old/Stuff/empty")).unwrap();
        fs::write(made.0.join("old/film.mp4"), "f").unwrap();
        fs::write(made.0.join("old/users/Sam/plan.txt"), "p").unwrap();
        let places = Move { home: &home, folder: &folder, old: Some(made.0.join("old")), waiting: Vec::new(), programs: Value::Null, links: Vec::new() };
        let result = run(&package, &places, "now", &mut go).unwrap();
        let left: Vec<&str> = result["left"].as_array().unwrap().iter().filter_map(|one| one["from"].as_str()).collect();
        assert_eq!(left, ["C:\\film.mp4", "C:\\users\\Sam\\plan.txt"]);
        assert_eq!(result["complete"], false);
        // Only after the person has said so.
        let mut note = result.clone();
        note["given"] = json!(left);
        fs::write(folder.join("kept.json"), note.to_string()).unwrap();
        assert_eq!(run(&package, &places, "now", &mut go).unwrap()["complete"], true);
    }

    #[test]
    fn nothing_on_the_old_drive_goes_unsaid() {
        let (made, package) = made("unsaid");
        let (home, folder, old) = (made.home(), made.0.join("note"), made.0.join("old"));
        for path in ["users/Sam/AppData/Local/Game/save", "ProgramData/x/y", "Windows.old/Users/Sam/film", "users/Eve/letter"] {
            fs::create_dir_all(old.join(path).parent().unwrap()).unwrap();
            fs::write(old.join(path), "x").unwrap();
        }
        fs::create_dir_all(old.join("Program Files/Empty")).unwrap();
        // Kept only on the internet, as each of the two drivers shows it.
        symlink("unsupported reparse tag 0x9000601a", old.join("users/Sam/Downloads/cloud.doc")).unwrap();
        fs::File::create(old.join("users/Sam/Downloads/hollow")).unwrap().set_len(1 << 20).unwrap();
        symlink("unsupported reparse tag 0x9000601a", old.join("users/Sam/cloud.txt")).unwrap();
        fs::create_dir_all(old.join("users/Sam/Downloads/empty/inner")).unwrap();
        let places = Move { home: &home, folder: &folder, old: Some(old), waiting: Vec::new(), programs: Value::Null, links: Vec::new() };
        let result = run(&package, &places, "now", &mut go).unwrap();
        let mut left: Vec<&str> = result["left"].as_array().unwrap().iter().filter_map(|one| one["from"].as_str()).collect();
        left.sort();
        assert_eq!(left, [
            "C:\\ProgramData", "C:\\Users\\Sam\\Downloads\\cloud.doc", "C:\\Users\\Sam\\Downloads\\hollow", "C:\\Windows.old",
            "C:\\users\\Eve\\letter", "C:\\users\\Sam\\AppData", "C:\\users\\Sam\\cloud.txt",
        ]);
        assert!(result["complete"] == false && result["paths"][0]["moved"] == false);
        assert!(home.join("Downloads/empty/inner").is_dir() && !home.join("Downloads/hollow").exists());
    }

    #[test]
    fn what_windows_could_not_copy_is_said() {
        let list = json!({
            "version": 1, "from": { "drive": "C", "serial": "AABB-CCDD", "user": "C:\\Users\\Sam" }, "programs": [],
            "left": [{ "from": "C:\\Users\\Sam\\Notes\\open.db", "why": "could not be read" }, { "from": "C:\\Users\\Sam\\Notes\\gone", "why": "could not be read" }],
            "files": [{ "from": "C:\\Users\\Sam\\Notes", "keep": true, "to": "~/Notes", "place": "package", "in": "files/C/Notes" }]
        });
        let made = Made::new("could-not", &list, &[("files/C/Notes/a", "a"), ("files/C/Notes/b", "b")]);
        let old = made.0.join("old");
        fs::create_dir_all(old.join("Users/Sam/Notes")).unwrap();
        fs::write(old.join("Users/Sam/Notes/open.db"), "x").unwrap();
        // A file that was damaged on the way is not taken.
        fs::write(made.package().join("files/C/Notes/b"), "c").unwrap();
        let (home, folder, package) = (made.home(), made.0.join("note"), Package::open(&made.package()).unwrap());
        let result = run(&package, &Move { home: &home, folder: &folder, old: Some(old), waiting: Vec::new(), programs: Value::Null, links: Vec::new() }, "now", &mut go).unwrap();
        let left: Vec<&str> = result["left"].as_array().unwrap().iter().filter_map(|one| one["from"].as_str()).collect();
        assert_eq!(left, ["C:\\Users\\Sam\\Notes\\b", "C:\\Users\\Sam\\Notes\\open.db"]);
        assert!(home.join("Notes/a").exists() && !home.join("Notes/b").exists());
    }

    #[test]
    fn what_cannot_be_copied_waits_for_a_decision() {
        let (made, package) = made("decide");
        let (home, folder) = (made.home(), made.0.join("note"));
        // A link in the way: nothing is written through it.
        fs::remove_dir_all(home.join("Downloads")).ok();
        symlink("/tmp", home.join("Downloads")).unwrap();
        let places = Move { home: &home, folder: &folder, old: Some(made.0.join("old")), waiting: Vec::new(), programs: Value::Null, links: Vec::new() };
        let mut result = run(&package, &places, "now", &mut go).unwrap();
        let left: Vec<Value> = result["left"].as_array().unwrap().iter().map(|one| one["from"].clone()).collect();
        assert!(!left.is_empty() && result["complete"] == false);
        result["given"] = left.into();
        fs::write(folder.join("kept.json"), result.to_string()).unwrap();
        assert_eq!(run(&package, &places, "now", &mut go).unwrap()["complete"], true);
    }

    #[test]
    fn a_program_that_waits_keeps_the_old_drive() {
        let (made, package) = made("waits");
        let (home, folder) = (made.home(), made.0.join("note"));
        let mut places = Move { home: &home, folder: &folder, old: Some(made.0.join("old")), waiting: vec![("Chat".into(), "why".into())], programs: json!([{ "id": "chat", "state": "ask" }]), links: Vec::new() };
        let result = run(&package, &places, "now", &mut go).unwrap();
        assert!(result["complete"] == false && result["left"][0]["from"] == "Chat");
        places.waiting.clear();
        assert_eq!(run(&package, &places, "now", &mut go).unwrap()["complete"], true);
    }

    #[test]
    fn it_is_not_complete_when_it_was_stopped_or_the_drive_is_away() {
        let (made, package) = made("away");
        let (home, folder) = (made.home(), made.0.join("note"));
        let old = made.0.join("old");
        let away = run(&package, &Move { home: &home, folder: &folder, old: None, waiting: Vec::new(), programs: Value::Null, links: Vec::new() }, "now", &mut go).unwrap();
        assert!(away["complete"] == false && away["paths"][0]["moved"] == false);
        let places = Move { home: &home, folder: &folder, old: Some(old), waiting: Vec::new(), programs: Value::Null, links: Vec::new() };
        assert_eq!(run(&package, &places, "now", &mut go).unwrap()["complete"], true);
        // While a new round goes on, the old answer is not there.
        fs::remove_file(home.join("Downloads/a.txt")).unwrap();
        let note = folder.join("kept.json");
        let stopped = run(&package, &places, "now", &mut |_| {
            assert!(fs::read_to_string(&note).unwrap().contains("\"complete\":false"));
            false
        }).unwrap();
        assert!(stopped["complete"] == false && stopped["paths"][0]["moved"] == false);
        assert_eq!(run(&package, &places, "now", &mut go).unwrap()["complete"], true);
    }

    #[test]
    fn the_old_drive_is_found_by_its_number() {
        let names = [("1234-ABCD".to_owned(), "/dev/sda1".into()), ("0011223344556677".to_owned(), "/dev/sda9".into()), ("01D7AAAAaabbccdd".to_owned(), "/dev/sda2".into())];
        let mounts = "1 2 8:1 / /boot rw - vfat /dev/sda1 rw\n1 2 8:2 / /media/Old\\040C ro - ntfs3 /dev/sda2 ro\n";
        assert_eq!(place_of("AABBCCDD", &names, mounts), Some("/media/Old C".into()));
        assert_eq!(place_of("", &names, mounts), None);
        assert_eq!(place_of("44556677", &names, mounts), None);
    }
}
