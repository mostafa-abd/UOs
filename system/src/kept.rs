//! Which files of Windows a person wants to keep, and whether all of them have arrived. The installer
//! counts them, and the keeper looks at them once more before Windows is erased.
//!
//! The part that moves the files is moving/kept.rs. It writes to the home folder what it has done:
//!
//! .local/share/universal-os/move/kept.json
//!   { "version": 1, "partition": { "drive", "serial" }, "list": "kept.sha256",
//!     "paths": [{ "from": "C:\\Users\\Mona\\Videos", "to": "~/Videos", "moved": true }],
//!     "given": ["C:\\Old"], "complete": true }
//! kept.sha256: "<sha256>  <path below the home folder>"
//!
//! Only a note about this very partition counts, and only with "complete". Even then nothing of it is
//! simply believed: every file that is kept is looked for at its new place.

use crate::undo::UNDO;
use ring::digest::{Context, SHA256};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, Metadata, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The folder of the program that ran in Windows, on whatever partition it is.
pub const PACKAGE: &str = "Universal OS Move";
/// In the home folder.
const NOTES: &str = ".local/share/universal-os/move";
const LONGEST: u64 = 8 << 20;
const LONGEST_LIST: u64 = 1 << 30;
/// So many files are named when something is missing.
const NAMED: usize = 5;
/// So many items on the list of what is still open.
const NAMED_OPEN: usize = 100;

/// Windows does not tell small and large letters apart, and ntfs-3g does. Links are not followed.
pub fn find(folder: &Path, path: &[&str]) -> Option<PathBuf> {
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
pub fn names_in<'a>(path: &'a str, drive: &str) -> Option<Vec<&'a str>> {
    let (letter, rest) = path.split_once(":\\")?;
    let names: Vec<&str> = rest.split('\\').collect();
    let good = letter.eq_ignore_ascii_case(drive) && names.iter().all(|name| !["", ".", ".."].contains(name) && !name.contains(['/', '\0']));
    good.then_some(names)
}

fn small(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_lowercase()).collect()
}

/// What was found at a path that is kept.
pub enum Found<'a> {
    File(&'a Path, &'a Metadata),
    /// Only Windows can open it, such as a file of OneDrive. It looks like a link that leads nowhere.
    Closed,
}

/// Windows has ways to keep a file that are unknown here. It looks like a link that leads nowhere, or
/// like a file with a size and no content.
fn is_closed(place: &Path, about: &Metadata) -> bool {
    if about.is_symlink() {
        return fs::read_link(place).is_ok_and(|to| to.to_string_lossy().starts_with("unsupported reparse"));
    }
    about.is_file() && about.len() > 4096 && about.blocks() == 0
}

/// The choices of a person by path, in small letters. The longest path that fits decides.
pub struct Choices(HashMap<Vec<String>, bool>);

impl Choices {
    /// `files` are the entries of move.json.
    pub fn read(files: &Value, drive: &str) -> Self {
        let entries = files.as_array().into_iter().flatten().filter_map(|file| {
            let names = names_in(file["from"].as_str()?, drive)?;
            Some((small(&names), file["keep"] != false))
        });
        Choices(entries.collect())
    }

    /// True when an entry speaks of this path, or of a folder that it lies in.
    pub fn knows(&self, path: &[String]) -> bool {
        (1..=path.len()).any(|end| self.0.contains_key(&path[..end]))
    }

    /// Tells about everything that is kept, with its path in small letters.
    pub fn each(&self, root: &Path, tell: &mut dyn FnMut(&[String], Found)) {
        let tops = self.0.keys().filter(|path| !self.knows(&path[..path.len() - 1]));
        for path in tops {
            let names: Vec<&str> = path.iter().map(String::as_str).collect();
            if let Some(place) = find(root, &names) {
                self.each_in(&place, path, false, tell);
            }
        }
    }

    fn each_in(&self, place: &Path, path: &[String], above: bool, tell: &mut dyn FnMut(&[String], Found)) {
        let keep = self.0.get(path).copied().unwrap_or(above);
        let Ok(about) = place.symlink_metadata() else {
            return if keep { tell(path, Found::Closed) };
        };
        if keep && is_closed(place, &about) {
            return tell(path, Found::Closed);
        }
        if keep && about.is_file() {
            tell(path, Found::File(place, &about));
        }
        // Without a choice inside of it, nothing in there can count.
        if !about.is_dir() || !keep && !self.0.keys().any(|other| other.len() > path.len() && other.starts_with(path)) {
            return;
        }
        let Ok(inside) = fs::read_dir(place) else {
            return if keep { tell(path, Found::Closed) };
        };
        for entry in inside {
            let Ok(entry) = entry else {
                if keep {
                    tell(path, Found::Closed);
                }
                continue;
            };
            let mut path = path.to_vec();
            path.push(entry.file_name().to_string_lossy().to_lowercase());
            self.each_in(&entry.path(), &path, keep, tell);
        }
    }
}

/* ---------- What can hold something of a person ---------- */

pub fn is_one_of(name: &str, list: &[&str]) -> bool {
    list.contains(&name.to_lowercase().as_str())
}

/// Items of a folder in the order of their names. Real links are left out: what they lead to has its
/// own place.
pub fn items(folder: &Path) -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.metadata().ok()?, entry.path())))
        .filter(|(_, about, place)| about.is_dir() || about.is_file() || is_closed(place, about))
        .map(|(name, about, _)| (name, about.is_dir()))
        .collect();
    all.sort_by_key(|(name, is_folder)| (!is_folder, name.to_lowercase()));
    all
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
        } else if !is_one_of(&name, &OF_WINDOWS) && !name.eq_ignore_ascii_case("Users") && name != PACKAGE && name != UNDO {
            add(&[&name], format!("~/From Windows/{name}"), "drive", "");
        }
    }
    all
}

/// The list of the package, and everything on the drive that it says nothing about. Windows can have
/// got new files since the package was made. They are kept.
pub fn with_rest(package: &Value, root: &Path) -> Value {
    let mut list = package.clone();
    let drive = list["from"]["drive"].as_str().unwrap_or("C").to_owned();
    let known = Choices::read(&list["files"], &drive);
    let is_new = |file: &Value| {
        let names = file["from"].as_str().and_then(|from| names_in(from, &drive)).unwrap_or_default();
        !known.knows(&names.iter().map(|name| name.to_lowercase()).collect::<Vec<_>>())
    };
    let rest = files(root, &drive).into_iter().filter(is_new);
    if let Some(all) = list["files"].as_array_mut() {
        all.extend(rest);
    }
    list
}

/* ---------- Whether they have arrived ---------- */

/// What the keeper has seen itself, and what is missing.
#[derive(Debug, Default, PartialEq)]
pub struct Look {
    /// Files on the old partition that are kept.
    pub files: u64,
    /// Their content was compared here, on both sides.
    pub compared: u64,
    /// The person has changed them since. The old content was right when it was moved.
    pub changed: u64,
    /// Everything that keeps Windows, in words for people. Empty when it can go.
    pub problems: Vec<String>,
}

/// Opens a file, and nothing that a link leads to.
fn open(path: &Path) -> Option<fs::File> {
    let file = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK).open(path).ok()?;
    file.metadata().is_ok_and(|about| about.is_file()).then_some(file)
}

fn text_of(path: &Path, owner: u32, most: u64) -> Option<String> {
    let file = open(path)?;
    let about = file.metadata().ok()?;
    let mut text = String::new();
    (about.uid() == owner && about.len() <= most).then_some(())?;
    file.take(most).read_to_string(&mut text).ok()?;
    Some(text)
}

fn sum_of(path: &Path) -> Option<String> {
    let mut file = open(path)?;
    let mut sum = Context::new(&SHA256);
    let mut bytes = vec![0; 1 << 20];
    loop {
        match file.read(&mut bytes).ok()? {
            0 => return Some(sum.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect()),
            length => sum.update(&bytes[..length]),
        }
    }
}

/// The time of the last change. NTFS counts in steps of 100 nanoseconds.
fn time(about: &Metadata) -> (i64, i64) {
    (about.mtime(), about.mtime_nsec() / 100)
}

/// Where a kept folder went: its old path in small letters, and its new one below the home folder.
struct Went {
    from: Vec<String>,
    to: PathBuf,
}

struct Pair {
    old: PathBuf,
    new: PathBuf,
    sum: String,
    /// Size and time are the same on both sides.
    is_same: bool,
}

/// What the moving part has written about this very partition, finished or not.
fn note_of(folder: &Path, serial: &str, drive: &str, owner: u32) -> Option<Value> {
    let note: Value = serde_json::from_str(&text_of(&folder.join("kept.json"), owner, LONGEST)?).ok()?;
    let end = serial.get(serial.len().checked_sub(8)?..)?;
    let same = |value: &Value, text: &str| value.as_str().is_some_and(|value| value.replace('-', "").eq_ignore_ascii_case(text));
    let good = note["version"] == 1 && serial.len() == 16 && same(&note["partition"]["serial"], end) && same(&note["partition"]["drive"], drive);
    good.then_some(note)
}

/// The same, when it says that everything is there.
fn notes(folder: &Path, serial: &str, drive: &str, owner: u32) -> Option<(Value, HashMap<String, String>)> {
    let note = note_of(folder, serial, drive, owner).filter(|note| note["complete"] == true)?;
    if note["list"] != "kept.sha256" || !note["paths"].is_array() {
        return None;
    }
    let list = text_of(&folder.join("kept.sha256"), owner, LONGEST_LIST)?;
    let line = |line: &str| {
        let (sum, name) = (line.get(..64)?, line.get(66..)?);
        sum.bytes().all(|byte| byte.is_ascii_hexdigit()).then(|| (name.to_owned(), sum.to_lowercase()))
    };
    Some((note, list.lines().filter_map(line).collect()))
}

/// Whether the moving part says that everything is there. It is only for the page.
pub fn is_moved(home: &Path, owner: u32, serial: &str, drive: &str) -> bool {
    notes(&home.join(NOTES), serial, drive, owner).is_some()
}

/// The programs, sign-ins and files that are not in place yet, with the reason, for the page. The
/// first ones are named, and the number says how many there are.
pub fn open_items(home: &Path, owner: u32, serial: &str, drive: &str) -> (Vec<Value>, usize) {
    let note = note_of(&home.join(NOTES), serial, drive, owner).unwrap_or_default();
    let left = note["left"].as_array().cloned().unwrap_or_default();
    let named = left.iter().take(NAMED_OPEN).map(|item| json!({ "from": item["from"], "why": item["why"] })).collect();
    (named, left.len())
}

/// Compares the old partition, open at `root`, with the home folder. `list` is move.json, `serial` the
/// number of the partition. Every file is looked at. Their content is compared until `end`, in an order
/// that nobody knows before. `tell` hears how many are done, of how many, and can stop it.
pub fn look(list: &Value, root: &Path, home: &Path, owner: u32, serial: &str, end: Option<Instant>, tell: &mut dyn FnMut(u64, u64) -> bool) -> Look {
    let mut result = Look::default();
    let drive = list["from"]["drive"].as_str().unwrap_or("C");
    let Some((note, sums)) = notes(&home.join(NOTES), serial, drive, owner) else {
        result.problems.push("The files and programs that you keep have not all been transferred yet".into());
        return result;
    };
    let given: Vec<Vec<String>> = note["given"].as_array().into_iter().flatten().filter_map(|from| Some(small(&names_in(from.as_str()?, drive)?))).collect();
    let paths = note["paths"].as_array().into_iter().flatten().filter(|path| path["moved"] == true);
    let went: Vec<Went> = paths
        .filter_map(|path| {
            let to = path["to"].as_str()?.strip_prefix("~/")?;
            let good = to.split('/').all(|name| !["", ".", ".."].contains(&name));
            good.then_some(Went { from: small(&names_in(path["from"].as_str()?, drive)?), to: to.into() })
        })
        .collect();

    let (mut pairs, mut missing) = (Vec::new(), Vec::new());
    // Also what came to the drive after the list was made.
    Choices::read(&with_rest(list, root)["files"], drive).each(root, &mut |path, found| {
        if given.iter().any(|given| path.starts_with(given)) {
            return;
        }
        result.files += 1;
        let mut pair = || {
            let Found::File(old, about) = found else { return None };
            let went = went.iter().filter(|went| path.starts_with(&went.from)).max_by_key(|went| went.from.len())?;
            // The names as they are written on the disk.
            let names: Vec<_> = old.strip_prefix(root).ok()?.components().skip(went.from.len()).collect();
            let below = names.iter().fold(went.to.clone(), |path, name| path.join(name));
            let (new, sum) = (home.join(&below), sums.get(below.to_str()?)?.clone());
            let now = open(&new)?.metadata().ok()?;
            let is_same = now.len() == about.len() && time(&now) == time(about);
            let is_newer = now.len() > 0 && time(&now) > time(about);
            (is_same || is_newer || now.len() == about.len()).then(|| {
                result.changed += u64::from(!is_same && is_newer);
                Pair { old: old.to_owned(), new, sum, is_same: is_same || !is_newer }
            })
        };
        match pair() {
            Some(pair) => pairs.push(pair),
            None => missing.push(path.join("\\")),
        }
    });

    // Nobody can tell which files a short look will compare.
    let mut order = std::hash::RandomState::new();
    let by = &mut order;
    pairs.sort_by_cached_key(|pair| std::hash::BuildHasher::hash_one(by, &pair.new));
    let all = pairs.len() as u64;
    for (done, pair) in pairs.iter().enumerate() {
        if end.is_some_and(|end| Instant::now() > end) || !tell(done as u64, all) {
            break;
        }
        let is_right = sum_of(&pair.old).as_ref() == Some(&pair.sum) && (!pair.is_same || sum_of(&pair.new).as_ref() == Some(&pair.sum));
        if is_right {
            result.compared += 1;
        } else {
            missing.push(pair.old.strip_prefix(root).unwrap_or(&pair.old).to_string_lossy().replace('/', "\\"));
        }
    }
    missing.sort();
    result.problems = missing.iter().take(NAMED).map(|path| format!("{drive}:\\{path} is missing at its new location, or is different there")).collect();
    if missing.len() > NAMED {
        result.problems.push(format!("The same applies to {} more files", missing.len() - NAMED));
    }
    result
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    pub struct Sample(pub PathBuf);

    impl Sample {
        pub fn new(name: &str, files: &[(&str, usize)]) -> Self {
            let root = std::env::temp_dir().join(format!("uos-kept-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            for (path, size) in files {
                let path = root.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, vec![7; *size]).unwrap();
            }
            Sample(root)
        }
    }

    impl Drop for Sample {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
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
    }

    const SERIAL: &str = "01D7AAAAAABBCCDD";

    struct Moved {
        windows: Sample,
        home: Sample,
        list: Value,
    }

    impl Moved {
        fn new(test: &str) -> Self {
            let windows = Sample::new(&format!("{test}-windows"), &[("users/Mona/Videos/a.mp4", 10), ("users/Mona/Videos/Trip/B.mp4", 20), ("film.mkv", 5), ("Work/no.txt", 1), ("Old/x", 1)]);
            let list = json!({ "from": { "drive": "C" }, "files": [
                { "from": r"C:\Users\Mona\Videos", "keep": true }, { "from": r"C:\film.mkv", "keep": true }, { "from": r"C:\Work", "keep": false },
                { "from": r"D:\Music", "keep": true }, { "from": r"C:\Gone", "keep": true }, { "from": r"C:\Old", "keep": true },
            ] });
            let home = Sample::new(&format!("{test}-home"), &[]);
            let mut lines = String::new();
            for (from, to) in [("users/Mona/Videos/a.mp4", "Videos/a.mp4"), ("users/Mona/Videos/Trip/B.mp4", "Videos/Trip/B.mp4"), ("film.mkv", "From Windows/film.mkv")] {
                let (from, new) = (windows.0.join(from), home.0.join(to));
                fs::create_dir_all(new.parent().unwrap()).unwrap();
                fs::copy(&from, &new).unwrap();
                fs::File::options().write(true).open(&new).unwrap().set_modified(from.metadata().unwrap().modified().unwrap()).unwrap();
                lines += &format!("{}  {to}\n", sum_of(&from).unwrap());
            }
            let moved = Moved { windows, home, list };
            fs::create_dir_all(moved.notes()).unwrap();
            fs::write(moved.notes().join("kept.sha256"), lines).unwrap();
            moved.note(|_| ());
            moved
        }

        fn notes(&self) -> PathBuf {
            self.home.0.join(".local/share/universal-os/move")
        }

        fn note(&self, change: impl Fn(&mut Value)) {
            let mut note = json!({ "version": 1, "partition": { "drive": "C", "serial": "AABB-CCDD" }, "list": "kept.sha256", "paths": [
                { "from": r"C:\Users\Mona\Videos", "to": "~/Videos", "moved": true }, { "from": r"C:\film.mkv", "to": "~/From Windows/film.mkv", "moved": true },
            ], "given": [r"C:\old"], "complete": true });
            change(&mut note);
            fs::write(self.notes().join("kept.json"), note.to_string()).unwrap();
        }

        fn look(&self) -> Look {
            look(&self.list, &self.windows.0, &self.home.0, unsafe { libc::geteuid() }, SERIAL, None, &mut |_, _| true)
        }
    }

    #[test]
    fn windows_goes_only_when_every_file_has_arrived() {
        let moved = Moved::new("goes");
        assert_eq!(moved.look(), Look { files: 3, compared: 3, changed: 0, problems: vec![] });
        let (old, new) = (moved.windows.0.join("users/Mona/Videos"), moved.home.0.join("Videos"));
        let bad = |what: &str| assert_eq!(moved.look().problems.len(), 1, "{what}");

        fs::write(old.join("new.mp4"), "x").unwrap();
        assert_eq!(moved.look().problems, [r"C:\users\mona\videos\new.mp4 is missing at its new location, or is different there"]);
        fs::remove_file(old.join("new.mp4")).unwrap();
        std::os::unix::fs::symlink("unsupported reparse tag 0x9000601a", old.join("cloud.mp4")).unwrap();
        bad("only Windows can read it");
        fs::remove_file(old.join("cloud.mp4")).unwrap();

        // The same size and time, and another content.
        let time = |path: &Path| path.metadata().unwrap().modified().unwrap();
        let set = |path: &Path, time| fs::File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
        let (file, was) = (new.join("a.mp4"), time(&new.join("a.mp4")));
        fs::write(&file, "0123456789").unwrap();
        set(&file, was);
        bad("damaged");
        // Changed later by the person, but not emptied, and not with an old time.
        set(&file, was + std::time::Duration::from_secs(60));
        let look = moved.look();
        assert_eq!((look.changed, look.compared, look.problems.len()), (1, 3, 0));
        fs::write(&file, "012").unwrap();
        set(&file, was - std::time::Duration::from_secs(60));
        bad("shorter and older");
        fs::write(&file, "").unwrap();
        bad("empty");
        fs::remove_file(&file).unwrap();
        bad("gone");
        std::os::unix::fs::symlink(old.join("a.mp4"), &file).unwrap();
        bad("only a link to the old one");
        for number in 0..9 {
            fs::write(old.join(format!("{number}")), "x").unwrap();
        }
        assert_eq!(moved.look().problems.last().unwrap(), "The same applies to 5 more files");
    }

    #[test]
    fn notes_that_do_not_count_keep_windows() {
        let moved = Moved::new("notes");
        type Change = fn(&mut Value);
        let changes: [Change; 9] = [
            |note| note["version"] = 2.into(),
            |note| note["complete"] = false.into(),
            |note| note["complete"] = "true".into(),
            |note| note["partition"]["serial"] = "11223344".into(),
            |note| note["partition"]["serial"] = Value::Null,
            |note| note["partition"]["drive"] = "D".into(),
            |note| note["partition"] = Value::Null,
            |note| note["list"] = "../other".into(),
            |note| note["paths"] = Value::Null,
        ];
        for change in changes {
            moved.note(change);
            assert_eq!(moved.look().problems, ["The files and programs that you keep have not all been transferred yet"]);
        }
        moved.note(|note| note["given"] = json!([]));
        assert_eq!(moved.look().problems.len(), 1, "nobody has said that C:\\Old may go");
        moved.note(|note| note["paths"][0]["moved"] = false.into());
        assert_eq!(moved.look().problems.len(), 2);
        moved.note(|note| note["paths"][0]["to"] = "~/../Videos".into());
        assert_eq!(moved.look().problems.len(), 2);
        moved.note(|_| ());
        let me = unsafe { libc::geteuid() };
        let with = |owner, serial| look(&moved.list, &moved.windows.0, &moved.home.0, owner, serial, None, &mut |_, _| true).problems.len();
        assert_eq!((with(me, SERIAL), with(me + 1, SERIAL), with(me, "AABBCCDD"), with(me, "")), (0, 1, 1, 1));
        let list = fs::read_to_string(moved.notes().join("kept.sha256")).unwrap();
        fs::write(moved.notes().join("kept.sha256"), list.lines().skip(1).map(|line| format!("{line}\n")).collect::<String>()).unwrap();
        assert_eq!(moved.look().problems.len(), 1);
        fs::remove_file(moved.notes().join("kept.json")).unwrap();
        assert_eq!(moved.look().problems.len(), 1);
    }

    #[test]
    fn what_is_still_open_has_a_name() {
        let moved = Moved::new("open");
        let me = unsafe { libc::geteuid() };
        let open = |owner, serial| open_items(&moved.home.0, owner, serial, "C");
        assert_eq!(open(me, SERIAL), (vec![], 0));
        moved.note(|note| {
            note["complete"] = false.into();
            note["left"] = json!([{ "from": "Telegram", "why": "Sign in once" }, { "from": r"C:\a.txt", "why": "x", "more": 1 }]);
        });
        assert_eq!(open(me, SERIAL), (vec![json!({ "from": "Telegram", "why": "Sign in once" }), json!({ "from": r"C:\a.txt", "why": "x" })], 2));
        assert_eq!(open(me, "01D7AAAA11223344").1, 0, "another partition");
        assert_eq!(open(me + 1, SERIAL).1, 0);
        moved.note(|note| note["left"] = (0..300).map(|_| json!({ "from": "x" })).collect());
        let (named, all) = open(me, SERIAL);
        assert_eq!((named.len(), all), (NAMED_OPEN, 300));
    }

    #[test]
    fn a_short_look_says_what_it_did_not_compare() {
        let moved = Moved::new("short");
        let me = unsafe { libc::geteuid() };
        let now = look(&moved.list, &moved.windows.0, &moved.home.0, me, SERIAL, Some(Instant::now() - std::time::Duration::from_secs(1)), &mut |_, _| true);
        assert_eq!((now.files, now.compared, now.problems.len()), (3, 0, 0));
        let stopped = look(&moved.list, &moved.windows.0, &moved.home.0, me, SERIAL, None, &mut |done, all| {
            assert_eq!(all, 3);
            done < 2
        });
        assert_eq!((stopped.files, stopped.compared), (3, 2));
    }
}
