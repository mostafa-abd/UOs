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
//!     "complete": false }                                       true only when nothing is missing
//! kept.sha256 beside it: "<sha256>  <path below the home folder>", as sha256sum writes it.

use super::package::{is_in, open_plain, windows_parts, Package};
use super::place;
use crate::files::{home, why};
use crate::run::Answer;
use serde_json::{json, Value};
use std::collections::HashMap;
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
const ONLINE: &str = "Only Windows can open this file. It may be stored only on the internet";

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

/// Whether there is a file in a folder, or something that cannot be read. Empty folders are no loss.
fn has_something(path: &Path) -> bool {
    let mut open = vec![path.to_owned()];
    while let Some(path) = open.pop() {
        let Ok(entries) = fs::read_dir(path) else { return true };
        for entry in entries {
            match entry.and_then(|entry| Ok((entry.path(), entry.metadata()?))) {
                Ok((path, about)) if about.is_dir() => open.push(path),
                Ok((path, about)) if about.is_symlink() && !is_unknown(&path, &about) => {}
                _ => return true,
            }
        }
    }
    false
}

/// Finds "Users\Name\Videos" below a folder. Windows does not care about capital letters, and links
/// are not followed.
pub fn find_in(root: &Path, parts: &[String]) -> Option<PathBuf> {
    let mut found = root.to_owned();
    for part in parts {
        let exact = found.join(part);
        let next = if exact.symlink_metadata().is_ok() {
            exact
        } else {
            let small = part.to_lowercase();
            let entries = fs::read_dir(&found).ok()?.flatten();
            entries.map(|entry| entry.file_name()).find(|name| name.to_str().is_some_and(|name| name.to_lowercase() == small)).map(|name| found.join(name))?
        };
        if next.symlink_metadata().ok()?.is_symlink() {
            return None;
        }
        found = next;
    }
    Some(found)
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

/// The old partition, if it is open right now.
pub fn old_partition(package: &Package) -> Option<PathBuf> {
    let names: Vec<(String, PathBuf)> = fs::read_dir("/dev/disk/by-uuid").into_iter().flatten().flatten()
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path().canonicalize().ok()?))).collect();
    let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let open = super::package::places(&mounts);
    place_of(&package.serial, &names, &mounts).or_else(|| Some(old_place()).filter(|place| open.contains(place)))
}

/// Something of the old computer that is not in the package, on whatever drive it still is.
pub fn on_old_drives(package: &Package, from: &str) -> Option<PathBuf> {
    let (drive, parts) = windows_parts(from).filter(|(_, parts)| !parts.is_empty())?;
    if drive == package.drive {
        return find_in(&old_partition(package)?, &parts);
    }
    let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    super::package::places(&mounts).iter().filter(|place| *place != Path::new("/")).find_map(|place| find_in(place, &parts))
}

/// Files and empty folders below a folder, and what cannot come along.
#[derive(Default)]
struct Found {
    files: Vec<PathBuf>,
    empty: Vec<PathBuf>,
    not: Vec<(PathBuf, String)>,
}

fn gather(start: &Path) -> Found {
    let mut found = Found::default();
    let mut open = vec![start.to_owned()];
    while let Some(path) = open.pop() {
        let about = match path.symlink_metadata() {
            Ok(about) => about,
            Err(error) => { found.not.push((path, why(error))); continue }
        };
        if is_unknown(&path, &about) {
            found.not.push((path, ONLINE.into()));
        } else if about.is_file() {
            found.files.push(path);
        } else if about.is_dir() {
            match fs::read_dir(&path).and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect::<std::io::Result<Vec<_>>>()) {
                Ok(inner) if inner.is_empty() => found.empty.push(path),
                Ok(inner) => open.extend(inner),
                Err(error) => found.not.push((path, why(error))),
            }
        }
        // Links of Windows lead to folders that have their own place in the list.
    }
    found.files.sort();
    found
}

fn windows_name(drive: char, parts: &[String]) -> String {
    format!("{drive}:\\{}", parts.join("\\"))
}

/// What is on the old partition and nobody decided about: a film in a folder that no list knew.
fn undecided(root: &Path, drive: char, decided: &[Vec<String>]) -> Vec<(String, &'static str)> {
    let mut found = Vec::new();
    let mut open: Vec<Vec<String>> = vec![Vec::new()];
    while let Some(parts) = open.pop() {
        let folder = parts.iter().fold(root.to_owned(), |path, part| path.join(part));
        let Ok(entries) = fs::read_dir(&folder).and_then(|entries| entries.collect::<std::io::Result<Vec<_>>>()) else {
            found.push((windows_name(drive, &parts), UNDECIDED));
            continue;
        };
        for entry in entries {
            let mut inner = parts.clone();
            inner.push(entry.file_name().to_string_lossy().into_owned());
            if is_of_system(&inner) || decided.iter().any(|one| is_in(&inner, one)) {
                continue;
            }
            let Ok(kind) = entry.metadata() else {
                found.push((windows_name(drive, &inner), UNDECIDED));
                continue;
            };
            if kind.is_symlink() && !is_unknown(&entry.path(), &kind) {
                continue;
            }
            if kind.is_dir() && is_of_programs(&inner) {
                if has_something(&entry.path()) {
                    found.push((windows_name(drive, &inner), REST));
                }
                continue;
            }
            let has_people = inner.len() < 2 && inner[0].eq_ignore_ascii_case("users") || inner.len() == 2 && parts[0].eq_ignore_ascii_case("users");
            if kind.is_dir() && (has_people || decided.iter().any(|one| is_in(one, &inner))) {
                open.push(inner);
            } else if !kind.is_dir() || has_something(&entry.path()) {
                found.push((windows_name(drive, &inner), UNDECIDED));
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
    let sums = if package.files.iter().any(|kept| kept.inside.is_some()) { package.sums()? } else { Default::default() };

    let (mut paths, mut left): (Vec<Value>, Vec<(String, String)>) = (Vec::new(), Vec::new());
    let mut decided: Vec<Vec<String>> = Vec::new();
    let mut is_stopped = false;
    for kept in &package.files {
        let Some((drive, parts)) = windows_parts(&kept.from).filter(|(drive, _)| *drive == package.drive) else { continue };
        decided.push(parts.clone());
        if !kept.keep || is_given(&kept.from) {
            continue;
        }
        let Some(to) = &kept.to else {
            left.push((kept.from.clone(), "It does not have a place in the new system yet".into()));
            continue;
        };
        let start = match &kept.inside {
            Some(inside) => Some(package.root.join(inside)).filter(|path| path.exists()),
            None => places.old.as_ref().and_then(|old| find_in(old, &parts)),
        };
        let mut entry = json!({ "from": windows_name(drive, &parts), "to": format!("~/{}", to.display()), "files": 0, "bytes": 0, "moved": false });
        let Some(start) = start else {
            let reason = if places.old.is_none() { "The old Windows drive is not available" } else { "It is no longer on the Windows drive" };
            left.push((kept.from.clone(), reason.into()));
            paths.push(entry);
            continue;
        };
        let Found { files, empty, not: mut missing } = gather(&start);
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
                let name = relative.to_str().filter(|name| !name.contains('\n')).ok_or("This name cannot be used here")?;
                let (from, there) = (file.metadata().map_err(why)?, target.symlink_metadata().ok());
                let is_known = known.contains_key(name)
                    && there.is_some_and(|there| there.is_file() && there.len() == from.len() && there.modified().ok() == from.modified().ok());
                if !is_known {
                    let mut on_bytes = |size: u64| tell(&json!({ "file": name, "bytes": size }));
                    // What came with the package has a checksum from Windows.
                    let wanted = kept.inside.as_ref().map(|_| {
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
        let more = undecided(old, package.drive, &decided).into_iter().filter(|(from, _)| !is_given(from));
        left.extend(more.map(|(from, why)| (from, why.to_owned())));
        for from in package.lost.iter().filter(|from| !is_given(from)) {
            let Some((_, parts)) = windows_parts(from).filter(|(drive, _)| *drive == package.drive) else { continue };
            // A kept folder that stayed on the old drive was copied from there just now.
            let was_here = |kept: &super::package::Kept| kept.inside.is_none() && windows_parts(&kept.from).is_some_and(|(drive, outer)| drive == package.drive && is_in(&parts, &outer));
            if !package.files.iter().any(was_here) && find_in(old, &parts).is_some() {
                left.push((from.clone(), "This item could not be copied in Windows".into()));
            }
        }
    }
    left.extend(places.waiting.iter().filter(|(name, _)| !is_given(name)).cloned());
    let is_full = left.iter().any(|(_, reason)| place::is_full(reason));
    let all_moved = paths.iter().all(|path| path["moved"] == true || path["from"].as_str().is_some_and(is_given));
    // Without the old partition nobody knows what else is on it.
    let complete = !is_stopped && places.old.is_some() && left.is_empty() && all_moved;
    let result = json!({
        "version": 1, "made": now, "partition": { "drive": package.drive.to_string(), "serial": package.serial }, "list": "kept.sha256",
        "paths": paths, "left": left.iter().map(|(from, why)| json!({ "from": from, "why": why })).collect::<Vec<_>>(), "given": given, "known": package.known.iter().map(|(from, why)| json!({ "from": from, "why": why })).collect::<Vec<_>>(), "programs": places.programs, "full": is_full, "complete": complete,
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

pub fn move_all(package: &Package, waiting: Vec<(String, String)>, programs: Value, tell: &mut dyn FnMut(&Value) -> bool) -> Answer<Value> {
    let now = crate::run::run("date", &["--utc", "+%Y-%m-%dT%H:%M:%SZ"], 5)?;
    let (home, folder) = (home(), folder());
    run(package, &Move { home: &home, folder: &folder, old: old_partition(package), waiting, programs }, now.trim(), tell)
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
    use super::*;
    use std::os::unix::fs::symlink;

    fn go(_: &Value) -> bool {
        true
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
    fn kept_files_move_and_are_written_down() {
        let (made, package) = made("kept");
        let (home, folder) = (made.home(), made.0.join("note"));
        fs::create_dir_all(home.join("Downloads")).unwrap();
        fs::write(home.join("Downloads/a.txt"), "own").unwrap();
        symlink("/etc", made.0.join("old/users/Sam/Downloads/link")).unwrap();
        let places = Move { home: &home, folder: &folder, old: Some(made.0.join("old")), waiting: Vec::new(), programs: Value::Null };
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
        let places = Move { home: &home, folder: &folder, old: Some(made.0.join("old")), waiting: Vec::new(), programs: Value::Null };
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
        let places = Move { home: &home, folder: &folder, old: Some(old), waiting: Vec::new(), programs: Value::Null };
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
        let result = run(&package, &Move { home: &home, folder: &folder, old: Some(old), waiting: Vec::new(), programs: Value::Null }, "now", &mut go).unwrap();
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
        let places = Move { home: &home, folder: &folder, old: Some(made.0.join("old")), waiting: Vec::new(), programs: Value::Null };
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
        let mut places = Move { home: &home, folder: &folder, old: Some(made.0.join("old")), waiting: vec![("Chat".into(), "why".into())], programs: json!([{ "id": "chat", "state": "ask" }]) };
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
        let away = run(&package, &Move { home: &home, folder: &folder, old: None, waiting: Vec::new(), programs: Value::Null }, "now", &mut go).unwrap();
        assert!(away["complete"] == false && away["paths"][0]["moved"] == false);
        let places = Move { home: &home, folder: &folder, old: Some(old), waiting: Vec::new(), programs: Value::Null };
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
