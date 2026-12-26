//! What is on the partition of Windows, and what the person wants to keep of it. Everything here only
//! reads. The files stay where they are while Universal OS is installed. The new system gets the list
//! of the choices, and moves them later.
//!
//! The list has the form of the package that the program in Windows makes, "Universal OS Move". Without
//! a package it is made here, from the folders and the start menu of Windows.

use crate::disks::Disk;
use crate::ntfs;
use crate::plan;
use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const PACKAGE: &str = "Universal OS Move";
const LIST: &str = "move.json";
const LONGEST_LIST: u64 = 8 << 20;
/// So many items of one folder are shown.
const MOST_ITEMS: usize = 3000;

/// A partition that can be read for as long as this is there.
pub struct Opened {
    pub place: PathBuf,
}

impl Opened {
    pub fn new(part: &str, place: &Path, write: bool) -> Answer<Self> {
        fs::create_dir_all(place).map_err(|error| error.to_string())?;
        let command = ntfs::mount(part, &place.to_string_lossy(), write);
        let args: Vec<&str> = command[1..].iter().map(String::as_str).collect();
        run(&command[0], &args, 120).map_err(|reason| format!("The partition of Windows could not be opened ({reason})"))?;
        Ok(Opened { place: place.to_owned() })
    }

    /// Waits until everything is on the disk.
    pub fn close(self) -> Answer<()> {
        let place = self.place.to_string_lossy().into_owned();
        std::mem::forget(self);
        run("umount", &[&place], 300).map(drop)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        let _ = run("umount", &[&self.place.to_string_lossy()], 300);
    }
}

/* ---------- Names ---------- */

/// Windows does not tell small and large letters apart, and ntfs-3g does. Links are not followed.
fn find(folder: &Path, path: &[&str]) -> Option<PathBuf> {
    let mut place = folder.to_owned();
    for name in path {
        let exact = place.join(name);
        place = if exact.symlink_metadata().is_ok() {
            exact
        } else {
            let wanted = name.to_lowercase();
            fs::read_dir(&place).ok()?.flatten().find(|entry| entry.file_name().to_string_lossy().to_lowercase() == wanted)?.path()
        };
        if place.symlink_metadata().ok()?.is_symlink() {
            return None;
        }
    }
    Some(place)
}

/// The names in "C:\Users\Mona", for the drive "C". A path that could lead out of it is none.
fn names_in<'a>(path: &'a str, drive: &str) -> Option<Vec<&'a str>> {
    let (letter, rest) = path.split_once(":\\")?;
    let names: Vec<&str> = rest.split('\\').collect();
    let good = letter.eq_ignore_ascii_case(drive) && names.iter().all(|name| !["", ".", ".."].contains(name) && !name.contains(['/', '\0']));
    good.then_some(names)
}

fn is_one_of(name: &str, list: &[&str]) -> bool {
    list.contains(&name.to_lowercase().as_str())
}

/// Items of a folder that are no links, in the order of their names.
fn items(folder: &Path) -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.file_type().ok()?)))
        .filter(|(_, kind)| kind.is_dir() || kind.is_file())
        .map(|(name, kind)| (name, kind.is_dir()))
        .collect();
    all.sort_by_key(|(name, is_folder)| (!is_folder, name.to_lowercase()));
    all
}

/* ---------- What is there ---------- */

pub fn is_windows(root: &Path) -> bool {
    find(root, &["Windows", "System32", "config", "SYSTEM"]).is_some()
}

/// Only what starts Windows is in it, and nothing of a person.
pub fn is_start(root: &Path) -> bool {
    const KNOWN: [&str; 8] =
        ["boot", "bootmgr", "bootnxt", "bootsect.bak", "recovery", "system volume information", "$recycle.bin", "bootstat.dat"];
    find(root, &["bootmgr"]).is_some() && fs::read_dir(root).is_ok_and(|mut all| all.all(|entry| entry.is_ok_and(|entry| is_one_of(&entry.file_name().to_string_lossy(), &KNOWN))))
}

/// Belongs to Windows itself, or to its programs, which are asked about one by one.
const OF_WINDOWS: [&str; 24] = [
    "windows", "program files", "program files (x86)", "perflogs", "recovery", "system volume information", "documents and settings",
    "$recycle.bin", "$winreagent", "$windows.~bt", "$windows.~ws", "$getcurrent", "$sysreset", "config.msi", "msocache", "boot", "bootmgr",
    "bootnxt", "bootsect.bak", "pagefile.sys", "swapfile.sys", "hiberfil.sys", "dumpstack.log", "dumpstack.log.tmp",
];
/// Where each folder that Windows makes for a person belongs here.
const KNOWN: [&str; 6] = ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"];
const NO_PEOPLE: [&str; 4] = ["all users", "default", "default user", "defaultuser0"];

/// Every place that can hold something of a person, all of them kept until somebody says otherwise.
/// `group` is "people", "drive" or "programs", for the page.
pub fn files(root: &Path, drive: &str) -> Vec<Value> {
    let mut all = Vec::new();
    let mut add = |names: &[&str], to: String, group: &str, of: &str| {
        all.push(json!({ "from": format!("{drive}:\\{}", names.join("\\")), "keep": true, "to": to, "place": "stays", "group": group, "of": of }));
    };
    let users = find(root, &["Users"]);
    let people: Vec<String> = users.iter().flat_map(|users| items(users)).filter(|(name, is_folder)| *is_folder && !is_one_of(name, &NO_PEOPLE)).map(|(name, _)| name).collect();
    // The first one with a desktop is the person who installs. The folders of others stay together.
    let first = people.iter().find(|name| !name.eq_ignore_ascii_case("public") && find(root, &["Users", name, "Desktop"]).is_some());
    for person in &people {
        let Some(home) = find(root, &["Users", person]) else { continue };
        for (name, is_folder) in items(&home) {
            if name.eq_ignore_ascii_case("AppData") {
                let to = format!("~/.local/share/universal-os/from-windows/{person}/AppData");
                add(&["Users", person, &name], to, "programs", person);
                continue;
            }
            let lower = name.to_lowercase();
            if !is_folder && (lower.starts_with("ntuser.") || lower == "desktop.ini") || is_folder && fs::read_dir(home.join(&name)).is_ok_and(|mut inside| inside.next().is_none()) {
                continue;
            }
            let known = KNOWN.iter().find(|known| known.eq_ignore_ascii_case(&name));
            let to = match known {
                Some(known) if Some(person) == first => format!("~/{known}"),
                _ => format!("~/From Windows/{person}/{name}"),
            };
            add(&["Users", person, &name], to, "people", person);
        }
    }
    for (name, _) in items(root) {
        if name.eq_ignore_ascii_case("ProgramData") {
            add(&[&name], "~/.local/share/universal-os/from-windows/ProgramData".into(), "programs", "");
        } else if !is_one_of(&name, &OF_WINDOWS) && !name.eq_ignore_ascii_case("Users") && name != PACKAGE && name != crate::stage::UNDO {
            add(&[&name], format!("~/From Windows/{name}"), "drive", "");
        }
    }
    all
}

/// Shortcuts of Windows itself, and those that do not open a program.
fn is_program(name: &str) -> bool {
    let name = name.to_lowercase();
    let no = ["uninstall", "readme", "read me", "release notes", "license", "documentation", "website", "web site", "user guide", "manual"];
    !name.is_empty() && !no.iter().any(|word| name.contains(word)) && !name.starts_with("help")
}
const NO_PROGRAMS: [&str; 9] = [
    "accessories", "accessibility", "administrative tools", "maintenance", "startup", "system tools", "windows powershell", "windows kits", "windows system",
];

fn shortcuts(folder: &Path, depth: u8, found: &mut Vec<String>) {
    for (name, is_folder) in items(folder) {
        if is_folder {
            if depth > 0 && !is_one_of(&name, &NO_PROGRAMS) {
                shortcuts(&folder.join(&name), depth - 1, found);
            }
        } else if let Some(name) = name.strip_suffix(".lnk").filter(|name| is_program(name)) {
            if !found.iter().any(|other| other.eq_ignore_ascii_case(name)) {
                found.push(name.to_owned());
            }
        }
    }
}

/// What the start menu of Windows shows. The new system finds out later what each of them is.
pub fn programs(root: &Path) -> Vec<Value> {
    const MENU: [&str; 4] = ["Microsoft", "Windows", "Start Menu", "Programs"];
    let mut found = Vec::new();
    let mut menus = vec![find(root, &[&["ProgramData"], &MENU[..]].concat())];
    for (person, _) in find(root, &["Users"]).iter().flat_map(|users| items(users)) {
        menus.push(find(root, &[&["Users", &person, "AppData", "Roaming"], &MENU[..]].concat()));
        menus.push(find(root, &["Users", &person, "Desktop"]));
    }
    for menu in menus.into_iter().flatten() {
        shortcuts(&menu, 3, &mut found);
    }
    found.sort_by_key(|name| name.to_lowercase());
    let listed = found.iter().enumerate().map(|(at, name)| {
        json!({ "id": format!("windows-{}", at + 1), "name": name, "keep": true, "data": true, "way": "unknown", "parts": [], "expect": "ask",
            "why": "Without the program for Windows, a sign-in cannot come along." })
    });
    listed.collect()
}

/// What the program for Windows has made. Its sizes and words are only shown, and its paths are looked
/// at again before anything is moved.
pub fn package(root: &Path) -> Option<Value> {
    let path = find(root, &[PACKAGE, LIST])?;
    let about = path.symlink_metadata().ok().filter(|about| about.is_file() && about.len() <= LONGEST_LIST);
    about?;
    let list: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    let good = list["version"] == 1 && list["files"].is_array() && list["programs"].is_array() && list["from"]["drive"].is_string();
    good.then_some(list)
}

/* ---------- Sizes ---------- */

/// What is in one folder, so that a part of it can be chosen.
pub fn inside(root: &Path, path: &str, drive: &str) -> Answer<Value> {
    let gone = "This folder is not there any more";
    let folder = find(root, &names_in(path, drive).ok_or(gone)?).filter(|folder| folder.is_dir()).ok_or(gone)?;
    let mut all = items(&folder);
    let more = all.len().saturating_sub(MOST_ITEMS);
    all.truncate(MOST_ITEMS);
    let list: Vec<Value> = all.iter().map(|(name, is_folder)| json!({ "from": format!("{}\\{name}", path.trim_end_matches('\\')), "folder": is_folder })).collect();
    Ok(json!({ "items": list, "more": more }))
}

/// The choices of a person by path, in small letters. The longest path that fits decides.
pub struct Choices(HashMap<Vec<String>, bool>);

impl Choices {
    pub fn read(files: &Value, drive: &str) -> Self {
        let entries = files.as_array().into_iter().flatten().filter_map(|file| {
            let names = names_in(file["from"].as_str()?, drive)?;
            Some((names.iter().map(|name| name.to_lowercase()).collect(), file["keep"] != false))
        });
        Choices(entries.collect())
    }

    /// Bytes and number of the files that are kept.
    pub fn count(&self, root: &Path) -> (u64, u64) {
        let is_below = |path: &[String]| (1..path.len()).any(|end| self.0.contains_key(&path[..end]));
        let tops = self.0.keys().filter(|path| !is_below(path));
        tops.fold((0, 0), |sum, path| {
            let names: Vec<&str> = path.iter().map(String::as_str).collect();
            let found = find(root, &names).map_or((0, 0), |place| self.count_in(&place, path, false));
            (sum.0 + found.0, sum.1 + found.1)
        })
    }

    fn count_in(&self, place: &Path, path: &[String], above: bool) -> (u64, u64) {
        let keep = self.0.get(path).copied().unwrap_or(above);
        let Ok(about) = place.symlink_metadata() else { return (0, 0) };
        if about.is_file() {
            return if keep { (about.len(), 1) } else { (0, 0) };
        }
        // Without a choice inside of it, nothing in there can count.
        if !about.is_dir() || !keep && !self.0.keys().any(|other| other.len() > path.len() && other.starts_with(path)) {
            return (0, 0);
        }
        fs::read_dir(place).into_iter().flatten().flatten().fold((0, 0), |sum, entry| {
            let mut path = path.to_vec();
            path.push(entry.file_name().to_string_lossy().to_lowercase());
            let found = self.count_in(&entry.path(), &path, keep);
            (sum.0 + found.0, sum.1 + found.1)
        })
    }
}

pub fn size(root: &Path, path: &str, drive: &str) -> Value {
    let (bytes, count) = Choices::read(&json!([{ "from": path, "keep": true }]), drive).count(root);
    json!({ "bytes": bytes, "count": count })
}

/// The page files of Windows, in bytes. They are deleted to win room, and Windows makes new ones.
pub fn page_files(root: &Path) -> Vec<(PathBuf, u64)> {
    let found = ntfs::PAGE_FILES.iter().filter_map(|name| find(root, &[name]));
    found.filter_map(|path| Some((path.clone(), path.symlink_metadata().ok().filter(|about| about.is_file())?.len()))).collect()
}

/* ---------- What goes along ---------- */

/// The list for the new system: the one of the package, or a new one, with the choices of the page.
/// What the page says nothing about is kept.
pub fn choose(found: &Value, wanted: &Value) -> Value {
    let mut list = found.clone();
    for (kind, key, flags) in [("files", "from", &["keep"][..]), ("programs", "id", &["keep", "data"][..])] {
        let mut known: Vec<Value> = list[kind].as_array().cloned().unwrap_or_default();
        for wish in wanted[kind].as_array().into_iter().flatten() {
            let Some(name) = wish[key].as_str() else { continue };
            let at = known.iter().position(|item| item[key].as_str().is_some_and(|other| other.eq_ignore_ascii_case(name)));
            let at = match at {
                Some(at) => at,
                // A part of a folder that was chosen by itself. It goes where its folder goes.
                None if kind == "files" => {
                    let above = known.iter().filter(|item| {
                        let folder = item["from"].as_str().unwrap_or_default().to_lowercase();
                        !folder.is_empty() && name.to_lowercase().starts_with(&format!("{folder}\\"))
                    });
                    let Some(above) = above.max_by_key(|item| item["from"].as_str().map_or(0, str::len)) else { continue };
                    let (folder, to) = (above["from"].as_str().unwrap_or_default(), above["to"].as_str().unwrap_or_default());
                    let Some(rest) = name.get(folder.len()..) else { continue };
                    let new = json!({ "from": name, "keep": true, "to": format!("{to}{}", rest.replace('\\', "/")), "place": above["place"] });
                    known.push(new);
                    known.len() - 1
                }
                None => continue,
            };
            for flag in flags {
                if let Some(value) = wish[*flag].as_bool() {
                    known[at][*flag] = value.into();
                }
            }
        }
        list[kind] = known.into();
    }
    list
}

/// A list without a package.
pub fn found(root: &Path, drive: &str, serial: &str) -> Value {
    json!({
        "version": 1, "trial": false, "from": { "drive": drive, "serial": serial, "user": "" },
        "files": files(root, drive), "programs": programs(root),
    })
}

/* ---------- For the page ---------- */

fn is_ntfs(format: &str) -> bool {
    format == "ntfs"
}

/// Looks into every partition with the format of Windows. `folder` belongs to the installer alone.
pub fn look(disk: &Disk, all: &[Disk], folder: &Path) -> Answer<Value> {
    let place = folder.join("windows");
    let mut parts = Vec::new();
    let mut package_here = None;
    for part in &disk.parts {
        let number = plan::number_of(&part.path, &disk.path).and_then(|number| number.parse::<u32>().ok());
        let mut about = json!({ "number": number, "name": part.label, "size": part.size, "format": part.format, "kind": "other" });
        if part.format == "BitLocker" {
            about["kind"] = "locked".into();
        } else if let Some(kind) = crate::disks::part_of_windows(part) {
            about["kind"] = kind.into();
        } else if is_ntfs(&part.format) {
            if let Ok(opened) = Opened::new(&part.path, &place, false) {
                if is_windows(&opened.place) {
                    about["kind"] = "windows".into();
                    about["problem"] = ntfs::state(&part.path)?.into();
                    about["freed"] = page_files(&opened.place).iter().map(|(_, size)| size).sum::<u64>().into();
                    about["back"] = crate::stage::Undo::load(&opened.place.join(crate::stage::UNDO)).is_some().into();
                    about["list"] = found(&opened.place, "C", &part.uuid);
                } else if is_start(&opened.place) {
                    about["kind"] = "start".into();
                } else {
                    about["kind"] = "files".into();
                }
                package_here = package_here.or_else(|| package(&opened.place).map(|list| (part.path.clone(), list)));
            }
        }
        parts.push(about);
    }
    let others = all.iter().filter(|other| other.id != disk.id && other.problem.is_none()).flat_map(|other| &other.parts);
    for part in others.filter(|part| is_ntfs(&part.format)) {
        if package_here.is_none() {
            package_here = Opened::new(&part.path, &place, false).ok().and_then(|opened| package(&opened.place)).map(|list| (part.path.clone(), list));
        }
    }
    let package = package_here.map(|(path, list)| json!({ "path": path, "list": list }));
    Ok(json!({ "parts": parts, "package": package }))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sample(PathBuf);

    impl Sample {
        fn new(name: &str, files: &[(&str, usize)]) -> Self {
            let root = std::env::temp_dir().join(format!("uos-moving-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            for (path, size) in files {
                let path = root.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, vec![7; *size]).unwrap();
            }
            fs::create_dir_all(&root).unwrap();
            Sample(root)
        }
    }

    impl Drop for Sample {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn windows() -> Vec<(&'static str, usize)> {
        vec![
            ("WINDOWS/system32/config/SYSTEM", 1),
            ("Program Files/VLC/vlc.exe", 1),
            ("ProgramData/Microsoft/Windows/Start Menu/Programs/VLC/VLC media player.lnk", 1),
            ("ProgramData/Microsoft/Windows/Start Menu/Programs/VLC/Uninstall VLC.lnk", 1),
            ("ProgramData/Microsoft/Windows/Start Menu/Programs/Accessories/Paint.lnk", 1),
            ("Users/Default/Documents/x", 1),
            ("Users/Mona/Desktop/vlc media player.lnk", 1),
            ("Users/Mona/Desktop/Postman.lnk", 1),
            ("Users/Mona/Videos/a.mp4", 100),
            ("Users/Mona/Videos/Trip/b.mp4", 1000),
            ("Users/Mona/فيديو/c.mp4", 10_000),
            ("Users/Mona/AppData/Roaming/x/y", 5),
            ("Users/Mona/NTUSER.DAT", 9),
            ("Users/Public/Documents/z", 2),
            ("pagefile.sys", 50),
            ("film.mkv", 20),
            ("Work/plan.txt", 30),
            ("Universal OS Undo/undo.json", 1),
        ]
    }

    #[test]
    fn nothing_of_a_person_is_left_out() {
        let sample = Sample::new("files", &windows());
        assert!(is_windows(&sample.0));
        let all = files(&sample.0, "C");
        let to = |from: &str| all.iter().find(|file| file["from"] == from).and_then(|file| file["to"].as_str()).unwrap_or_default().to_owned();
        assert_eq!(to(r"C:\Users\Mona\Videos"), "~/Videos");
        assert_eq!(to(r"C:\Users\Mona\فيديو"), "~/From Windows/Mona/فيديو");
        assert_eq!(to(r"C:\Users\Public\Documents"), "~/From Windows/Public/Documents");
        assert_eq!(to(r"C:\film.mkv"), "~/From Windows/film.mkv");
        assert_eq!(to(r"C:\Work"), "~/From Windows/Work");
        assert!(to(r"C:\Users\Mona\AppData").contains("from-windows"));
        assert!(all.iter().all(|file| file["keep"] == true));
        let paths = all.iter().filter_map(|file| file["from"].as_str()).collect::<Vec<_>>().join("|").to_lowercase();
        for own in ["c:\\windows", "pagefile", "undo", "default", "ntuser", "program files"] {
            assert!(!paths.contains(own), "{own} in {paths}");
        }
    }

    #[test]
    fn programs_come_from_the_start_menu_once() {
        let sample = Sample::new("programs", &windows());
        let names: Vec<Value> = programs(&sample.0).iter().map(|program| program["name"].clone()).collect();
        assert_eq!(names, ["Postman", "VLC media player"]);
    }

    #[test]
    fn the_longest_path_decides_what_is_kept() {
        let sample = Sample::new("sizes", &windows());
        let count = |files: Value| Choices::read(&files, "C").count(&sample.0);
        assert_eq!(size(&sample.0, r"C:\Users\Mona\Videos", "C"), json!({ "bytes": 1100, "count": 2 }));
        assert_eq!(count(json!([{ "from": r"C:\users\mona\VIDEOS", "keep": true }, { "from": r"C:\Users\Mona\Videos\Trip", "keep": false }])), (100, 1));
        assert_eq!(count(json!([{ "from": r"C:\Users\Mona\Videos", "keep": false }, { "from": r"C:\Users\Mona\Videos\Trip\b.mp4", "keep": true }])), (1000, 1));
        assert_eq!(count(json!([{ "from": r"D:\Users\Mona\Videos", "keep": true }, { "from": r"C:\gone", "keep": true }])), (0, 0));
        assert_eq!(page_files(&sample.0).iter().map(|(_, size)| *size).collect::<Vec<_>>(), [50]);
    }

    #[test]
    fn a_path_never_leads_out_of_the_drive() {
        for bad in [r"C:\..\etc", r"C:\Users\..\..\etc", "C:/etc", "/etc", r"C:\", r"C:\a\\b", r"C:\a/../b", "", "C:", r"D:\x"] {
            assert_eq!(names_in(bad, "C"), None, "{bad}");
        }
        assert_eq!(names_in(r"c:\Users\A B", "C"), Some(vec!["Users", "A B"]));
        let sample = Sample::new("links", &[("Users/Mona/a", 1)]);
        std::os::unix::fs::symlink("/etc", sample.0.join("Users/Mona/out")).unwrap();
        assert_eq!(find(&sample.0, &["Users", "Mona", "out", "passwd"]), None);
        assert!(inside(&sample.0, r"C:\Users\Mona\out", "C").is_err());
        assert_eq!(inside(&sample.0, r"C:\Users\Mona", "C").unwrap()["items"], json!([{ "from": r"C:\Users\Mona\a", "folder": false }]));
        assert_eq!(size(&sample.0, r"C:\Users\Mona", "C")["count"], 1);
    }

    #[test]
    fn only_a_partition_without_files_of_a_person_is_the_start() {
        let good = Sample::new("start", &[("Boot/BCD", 1), ("bootmgr", 1), ("BOOTNXT", 1), ("System Volume Information/x", 1)]);
        assert!(is_start(&good.0) && !is_windows(&good.0));
        let more = Sample::new("start-more", &[("Boot/BCD", 1), ("bootmgr", 1), ("photo.jpg", 1)]);
        assert!(!is_start(&more.0));
        assert!(!is_start(&Sample::new("start-none", &[("Boot/BCD", 1)]).0));
    }

    #[test]
    fn a_package_is_read_only_when_it_is_understood() {
        let sample = Sample::new("package", &[]);
        fs::create_dir_all(sample.0.join(PACKAGE)).unwrap();
        let put = |text: &str| {
            fs::write(sample.0.join(PACKAGE).join(LIST), text).unwrap();
            package(&sample.0)
        };
        assert!(put("{").is_none());
        assert!(put(r#"{"version":2,"files":[],"programs":[],"from":{"drive":"C"}}"#).is_none());
        assert!(put(r#"{"version":1,"files":[],"programs":[]}"#).is_none());
        assert!(put(r#"{"version":1,"files":[],"programs":[],"from":{"drive":"C"}}"#).is_some());
    }

    #[test]
    fn what_the_page_does_not_name_is_kept() {
        let list = json!({ "version": 1, "files": [
            { "from": r"C:\Users\Mona\Videos", "keep": true, "to": "~/Videos", "place": "stays" }, { "from": r"C:\Work", "keep": true, "to": "~/From Windows/Work", "place": "stays" },
        ], "programs": [{ "id": "vlc", "name": "VLC", "keep": true, "data": true, "parts": [] }] });
        let wanted = json!({
            "files": [{ "from": r"c:\work", "keep": false }, { "from": r"C:\Users\Mona\Videos\Trip\a.mp4", "keep": false }, { "from": r"C:\Windows", "keep": true }],
            "programs": [{ "id": "vlc", "data": false }, { "id": "unknown", "keep": true }],
        });
        let chosen = choose(&list, &wanted);
        assert_eq!(chosen["files"].as_array().unwrap().len(), 3, "{chosen}");
        assert_eq!((&chosen["files"][0]["keep"], &chosen["files"][1]["keep"]), (&json!(true), &json!(false)));
        assert_eq!((&chosen["files"][2]["to"], &chosen["files"][2]["keep"]), (&json!("~/Videos/Trip/a.mp4"), &json!(false)));
        assert_eq!((&chosen["programs"][0]["keep"], &chosen["programs"][0]["data"]), (&json!(true), &json!(false)));
        assert_eq!(chosen["programs"].as_array().unwrap().len(), 1);
        assert_eq!(choose(&list, &Value::Null), list);
    }
}
