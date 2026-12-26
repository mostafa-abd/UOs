//! Which files of Windows a person wants to keep, and whether all of them have arrived. The installer
//! counts them, and the keeper looks at them once more before Windows is erased.
//!
//! The part that moves the files writes what it has done to `kept.json`, in this form:
//!
//! { "version": 1, "items": [
//!   { "from": "C:\\Users\\Mona\\Videos", "to": "/home/mona/Videos", "state": "moved", "list": "1.list" },
//!   { "program": "browser", "state": "waiting" } ] }
//!
//! There is one item for each entry of move.json with "keep": files by "from", and programs with "data"
//! by "program", which is their "id". "moved" means: copied, written to the disk, and compared. Any other
//! state keeps Windows. "why" can say what is missing. The list of an item lies next to kept.json. It has
//! a line for every file: ["sha256", bytes, "seconds since 1970 of its last change", "path below from"],
//! with "/" between the names of the path.

use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, Metadata, OpenOptions};
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const LONGEST: u64 = 8 << 20;
/// So many files are named when something is missing.
const NAMED: usize = 5;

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
    File(&'a Metadata),
    /// Only Windows can open it, such as a file of OneDrive. It looks like a link that leads nowhere.
    Closed,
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
        let Ok(about) = place.symlink_metadata() else { return };
        if about.is_file() && keep {
            tell(path, Found::File(&about));
        }
        if about.is_symlink() && keep && fs::read_link(place).is_ok_and(|to| to.to_string_lossy().starts_with("unsupported reparse")) {
            tell(path, Found::Closed);
        }
        // Without a choice inside of it, nothing in there can count.
        if !about.is_dir() || !keep && !self.0.keys().any(|other| other.len() > path.len() && other.starts_with(path)) {
            return;
        }
        let Ok(inside) = fs::read_dir(place) else {
            return if keep { tell(path, Found::Closed) };
        };
        for entry in inside.flatten() {
            let mut path = path.to_vec();
            path.push(entry.file_name().to_string_lossy().to_lowercase());
            self.each_in(&entry.path(), &path, keep, tell);
        }
    }
}

/* ---------- Whether they have arrived ---------- */

/// Opens a file of the person who moves the files, and nothing else.
fn open(path: &Path, owner: u32) -> Option<fs::File> {
    let file = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK).open(path).ok()?;
    let about = file.metadata().ok()?;
    (about.is_file() && about.uid() == owner).then_some(file)
}

/// Size and time of every file on a list, by its path on the drive.
fn arrived(list: impl Read, from: &[String], all: &mut HashMap<Vec<String>, (u64, i64)>) -> Option<()> {
    for line in BufReader::new(list).lines() {
        let line: Value = serde_json::from_str(&line.ok()?).ok()?;
        let sum = line[0].as_str()?;
        if sum.len() != 64 || !sum.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        // An item can be one file. Then there is no path below it.
        let below = line[3].as_str()?.split('/').filter(|name| !name.is_empty()).map(str::to_lowercase);
        let path = from.iter().cloned().chain(below).collect();
        all.insert(path, (line[1].as_u64()?, line[2].as_i64()?));
    }
    Some(())
}

/// Everything that is still missing, in words for people. Empty when Windows can go. `list` is move.json,
/// `root` the partition of Windows, and `folder` the place of kept.json, which belongs to `owner`.
pub fn missing(list: &Value, root: &Path, folder: &Path, owner: u32) -> Vec<String> {
    let drive = list["from"]["drive"].as_str().unwrap_or("C");
    let mut text = String::new();
    let read = open(&folder.join("kept.json"), owner).and_then(|file| file.take(LONGEST).read_to_string(&mut text).ok());
    let done: Value = read.and_then(|_| serde_json::from_str(&text).ok()).filter(|done: &Value| done["version"] == 1).unwrap_or_default();
    let items: Vec<&Value> = done["items"].as_array().into_iter().flatten().collect();
    let mut missing = Vec::new();
    let mut all = HashMap::new();
    let is_moved = |item: Option<&&Value>| item.is_some_and(|item| item["state"] == "moved");

    for file in list["files"].as_array().into_iter().flatten().filter(|file| file["keep"] != false) {
        let from = file["from"].as_str().unwrap_or_default();
        // Other drives stay as they are.
        let Some(names) = names_in(from, drive) else { continue };
        if find(root, &names).is_none() {
            continue;
        }
        let item = items.iter().find(|item| item["from"].as_str().is_some_and(|other| other.to_lowercase() == from.to_lowercase()));
        let name = item.and_then(|item| item["list"].as_str()).filter(|name| !name.contains('/') && name.ends_with(".list"));
        let list = name.filter(|_| is_moved(item)).and_then(|name| open(&folder.join(name), owner));
        if list.and_then(|list| arrived(list, &small(&names), &mut all)).is_none() {
            missing.push(format!("{from} has not been moved completely"));
        }
    }
    for program in list["programs"].as_array().into_iter().flatten().filter(|program| program["keep"] != false && program["data"] == true) {
        // Without parts, there is nothing of it to move.
        if program["parts"].as_array().is_none_or(Vec::is_empty) {
            continue;
        }
        if !is_moved(items.iter().find(|item| item["program"].is_string() && item["program"] == program["id"])) {
            missing.push(format!("The data of {} has not been moved completely", program["name"].as_str().unwrap_or("a program")));
        }
    }
    if !missing.is_empty() {
        return missing;
    }

    // What the lists say is compared with what is there now. Windows could have been started since.
    let (mut files, mut count) = (Vec::new(), 0);
    Choices::read(&list["files"], drive).each(root, &mut |path, found| {
        let is_there = match found {
            Found::File(about) => all.get(path) == Some(&(about.len(), about.mtime())),
            Found::Closed => false,
        };
        if !is_there {
            count += 1;
            if files.len() < NAMED {
                files.push(format!("{drive}:\\{} has not been moved", path.join("\\")));
            }
        }
    });
    if count > files.len() {
        files.push(format!("{} more files have not been moved", count - files.len()));
    }
    files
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

    /// Windows, its list of choices, and the notes about what has arrived.
    fn all_moved(test: &str) -> (Sample, Sample, Value) {
        let windows = Sample::new(&format!("{test}-windows"), &[("Users/Mona/Videos/a.mp4", 10), ("Users/Mona/Videos/Trip/B.mp4", 20), ("film.mkv", 5), ("Work/no.txt", 1)]);
        let list = json!({ "from": { "drive": "C" }, "files": [
            { "from": r"C:\Users\Mona\Videos", "keep": true }, { "from": r"C:\film.mkv", "keep": true }, { "from": r"C:\Work", "keep": false },
            { "from": r"D:\Music", "keep": true }, { "from": r"C:\Gone", "keep": true },
        ], "programs": [
            { "id": "chat", "name": "Chat", "keep": true, "data": true, "parts": [{}] }, { "id": "old", "name": "Old", "keep": true, "data": false, "parts": [{}] },
        ] });
        let notes = Sample::new(&format!("{test}-notes"), &[]);
        let line = |path: &str, below: &str| {
            let about = windows.0.join(path).metadata().unwrap();
            json!(["a".repeat(64), about.len(), about.mtime(), below]).to_string()
        };
        fs::write(notes.0.join("1.list"), [line("Users/Mona/Videos/a.mp4", "a.mp4"), line("Users/Mona/Videos/Trip/B.mp4", "Trip/B.mp4")].join("\n")).unwrap();
        fs::write(notes.0.join("2.list"), line("film.mkv", "")).unwrap();
        let kept = json!({ "version": 1, "items": [
            { "from": r"C:\users\Mona\Videos", "state": "moved", "list": "1.list" }, { "from": r"C:\film.mkv", "state": "moved", "list": "2.list" },
            { "program": "chat", "state": "moved" },
        ] });
        fs::write(notes.0.join("kept.json"), kept.to_string()).unwrap();
        (windows, notes, list)
    }

    fn me() -> u32 {
        unsafe { libc::geteuid() }
    }

    #[test]
    fn windows_goes_only_when_every_file_has_arrived() {
        let (windows, notes, list) = all_moved("goes");
        let now = || missing(&list, &windows.0, &notes.0, me());
        assert_eq!(now(), Vec::<String>::new());
        assert_eq!(missing(&list, &windows.0, &notes.0, me() + 1).len(), 3, "the notes of somebody else do not count");

        fs::write(windows.0.join("Users/Mona/Videos/new.mp4"), "x").unwrap();
        assert_eq!(now(), [r"C:\users\mona\videos\new.mp4 has not been moved"]);
        fs::remove_file(windows.0.join("Users/Mona/Videos/new.mp4")).unwrap();
        fs::write(windows.0.join("film.mkv"), "longer than before").unwrap();
        assert_eq!(now().len(), 1);
        fs::remove_file(windows.0.join("film.mkv")).unwrap();
        std::os::unix::fs::symlink("unsupported reparse tag 0x9000601a", windows.0.join("Users/Mona/Videos/cloud.mp4")).unwrap();
        assert_eq!(now(), [r"C:\users\mona\videos\cloud.mp4 has not been moved"], "only Windows can read it");
        for number in 0..9 {
            fs::write(windows.0.join(format!("Users/Mona/Videos/{number}")), "x").unwrap();
        }
        assert_eq!(now().last().unwrap(), "5 more files have not been moved");
    }

    #[test]
    fn notes_that_are_not_whole_keep_windows() {
        let (windows, notes, list) = all_moved("stays");
        let good = fs::read_to_string(notes.0.join("kept.json")).unwrap();
        let now = |text: &str| {
            fs::write(notes.0.join("kept.json"), text).unwrap();
            missing(&list, &windows.0, &notes.0, me()).len()
        };
        assert_eq!(now(&good), 0);
        assert_eq!(now("{"), 3);
        assert_eq!(now(&good.replace("\"version\":1", "\"version\":2")), 3);
        assert_eq!(now(&good.replacen("moved", "waiting", 1)), 1);
        assert_eq!(now(&good.replace("1.list", "../1.list")), 1);
        assert_eq!(now(&good.replace("1.list", "3.list")), 1);
        assert_eq!(now(&good.replace("chat", "other")), 1);
        fs::write(notes.0.join("1.list"), "[\"short\",1,1,\"a.mp4\"]").unwrap();
        assert_eq!(now(&good), 1);
        fs::remove_file(notes.0.join("kept.json")).unwrap();
        assert_eq!(missing(&list, &windows.0, &notes.0, me()).len(), 3);
    }
}
