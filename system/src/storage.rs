//! What takes the room on the disk, for System Settings: by kind, the big files, and files that
//! are there twice. It walks through the home folder once for each question, and never by itself.

use crate::files::{self, home, page_path};
use crate::run::Answer;
use crate::{apps, traces};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const BIG: u64 = 50 << 20;
const MOST: usize = 200;
/// Twice the same small file wastes nothing worth a question.
const WORTH: u64 = 1 << 20;
const STEP: usize = 128 << 10;

static STOPS: AtomicBool = AtomicBool::new(false);

struct Found {
    path: PathBuf,
    size: u64,
    time: i64,
}

/// Every file below a folder with its size on the disk. Links and other disks are left out, and a
/// file with two names counts once.
fn walk(top: &Path, mut each: impl FnMut(&Path, &fs::Metadata)) {
    let Ok(device) = top.symlink_metadata().map(|about| about.dev()) else { return };
    let mut twins = std::collections::HashSet::new();
    let mut folders = vec![top.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else { continue };
            if about.dev() != device || (about.nlink() > 1 && about.is_file() && !twins.insert(about.ino())) {
                continue;
            }
            if about.is_dir() {
                folders.push(entry.path());
            } else if about.is_file() {
                each(&entry.path(), &about);
            }
        }
    }
}

/// Where a file in the home folder belongs. Hidden folders are the data of apps.
fn part_of(rest: &Path) -> &'static str {
    let text = rest.to_string_lossy();
    let under = |start: &str| text.starts_with(start);
    if under(".local/share/Trash/") {
        return "trash";
    }
    if under(".local/share/universal-os/windows/") {
        return "windows";
    }
    if under(".local/share/waydroid/") {
        return "android";
    }
    if under(".local/share/flatpak/") || under(".var/app/") {
        return "apps";
    }
    if under(".cache/") {
        return "cache";
    }
    if under(".") {
        return "data";
    }
    match files::kind_of(rest, false) {
        "picture" => "pictures",
        "audio" => "music",
        "video" => "videos",
        _ if under("Downloads/") => "downloads",
        _ => "documents",
    }
}

fn describe(found: &Found) -> Option<Value> {
    let path = page_path(&found.path)?;
    let kind = files::kind_of(&found.path, false);
    Some(json!({ "path": path, "name": found.path.file_name()?.to_str()?, "size": found.size, "time": found.time, "kind": kind }))
}

fn is_own(rest: &Path) -> bool {
    !rest.components().any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
}

fn disk(place: &Path) -> (u64, u64) {
    let path = std::ffi::CString::new(place.as_os_str().as_encoded_bytes()).unwrap_or_default();
    let mut about = unsafe { std::mem::zeroed::<libc::statvfs>() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut about) } != 0 {
        return (0, 0);
    }
    (about.f_blocks * about.f_frsize, about.f_bavail * about.f_frsize)
}

/// { disk, room, parts: { pictures: bytes, … }, big: [files] }. What is left of the disk is the
/// system with the versions that it keeps.
pub fn look() -> Answer<Value> {
    let top = home();
    let mut parts: HashMap<&str, u64> = HashMap::new();
    let mut big: Vec<Found> = Vec::new();
    walk(&top, |path, about| {
        let Ok(rest) = path.strip_prefix(&top) else { return };
        // A file with holes, such as the disk of a virtual computer, takes less than it says.
        let size = about.blocks() * 512;
        *parts.entry(part_of(rest)).or_default() += size;
        if size >= BIG && is_own(rest) {
            big.push(Found { path: path.to_owned(), size, time: about.atime().max(about.mtime()) });
        }
    });
    big.sort_by_key(|found| std::cmp::Reverse(found.size));
    big.truncate(MOST);
    let (all, room) = disk(&top);
    // Flathub apps can also be installed for the whole computer.
    let shared = Path::new("/var/lib/flatpak");
    if shared.exists() {
        *parts.entry("apps").or_default() += traces::size(shared);
    }
    let known = parts.values().sum::<u64>();
    parts.insert("system", all.saturating_sub(room).saturating_sub(known));
    Ok(json!({ "disk": all, "room": room, "parts": parts, "big": big.iter().filter_map(describe).collect::<Vec<_>>(), "unused": apps::unused() }))
}

/* ---------- Files that are there twice ---------- */

fn start_of(path: &Path) -> Option<Vec<u8>> {
    let mut start = Vec::new();
    File::open(path).ok()?.take(STEP as u64).read_to_end(&mut start).ok()?;
    Some(start)
}

fn is_same(one: &Path, other: &Path) -> bool {
    let (Ok(mut one), Ok(mut other)) = (File::open(one), File::open(other)) else { return false };
    let (mut left, mut right) = (vec![0; STEP], vec![0; STEP]);
    loop {
        if STOPS.load(Ordering::Relaxed) {
            return false;
        }
        let Ok(count) = fill(&mut one, &mut left) else { return false };
        if fill(&mut other, &mut right).ok() != Some(count) || left[..count] != right[..count] {
            return false;
        }
        if count == 0 {
            return true;
        }
    }
}

/// Reads as much as there is, as one read can bring less.
fn fill(file: &mut File, into: &mut [u8]) -> std::io::Result<usize> {
    let mut count = 0;
    while count < into.len() {
        match file.read(&mut into[count..])? {
            0 => break,
            more => count += more,
        }
    }
    Ok(count)
}

/// Sorts files of the same size into groups that are the same from the first to the last byte.
fn groups(files: Vec<Found>) -> Vec<Vec<Found>> {
    let mut starts: HashMap<Vec<u8>, Vec<Found>> = HashMap::new();
    for found in files {
        if let Some(start) = start_of(&found.path) {
            starts.entry(start).or_default().push(found);
        }
    }
    let mut groups: Vec<Vec<Found>> = Vec::new();
    for files in starts.into_values().filter(|files| files.len() > 1) {
        let mut own: Vec<Vec<Found>> = Vec::new();
        for found in files {
            match own.iter_mut().find(|group| is_same(&group[0].path, &found.path)) {
                Some(group) => group.push(found),
                None => own.push(vec![found]),
            }
        }
        groups.extend(own.into_iter().filter(|group| group.len() > 1));
    }
    groups
}

/// Compares only files of the user, and reads only those with the same size. `tell` hears the
/// percent.
pub fn twins(mut tell: impl FnMut(Value)) -> Answer<Value> {
    STOPS.store(false, Ordering::Relaxed);
    let top = home();
    let mut sizes: HashMap<u64, Vec<Found>> = HashMap::new();
    walk(&top, |path, about| {
        if about.len() >= WORTH && path.strip_prefix(&top).is_ok_and(is_own) {
            sizes.entry(about.len()).or_default().push(Found { path: path.to_owned(), size: about.len(), time: about.mtime() });
        }
    });
    sizes.retain(|_, files| files.len() > 1);
    let all: u64 = sizes.iter().map(|(size, files)| size * files.len() as u64).sum();
    let (mut done, mut told) = (0, 0);
    let mut found = Vec::new();
    for (size, files) in sizes {
        done += size * files.len() as u64;
        found.extend(groups(files));
        if STOPS.load(Ordering::Relaxed) {
            return Err("Stopped".into());
        }
        let percent = done * 100 / all.max(1);
        if percent > told {
            told = percent;
            tell(json!({ "percent": percent }));
        }
    }
    found.sort_by_key(|group| std::cmp::Reverse(group[0].size * (group.len() as u64 - 1)));
    found.truncate(MOST);
    Ok(found.iter_mut().map(|group| {
        // The oldest is most likely the one that was there first.
        group.sort_by_key(|found| found.time);
        json!({ "size": group[0].size, "files": group.iter().filter_map(describe).collect::<Vec<_>>() })
    }).collect())
}

pub fn stop() {
    STOPS.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_have_a_kind() {
        let part = |path: &str| part_of(Path::new(path));
        assert_eq!([part("Pictures/a.JPG"), part("Desktop/film.mkv"), part("Downloads/a.zip"), part("Bill.pdf")], ["pictures", "videos", "downloads", "documents"]);
        assert_eq!([part(".var/app/org.x/data/a.png"), part(".local/share/Trash/files/a.png"), part(".cache/x"), part(".bashrc")], ["apps", "trash", "cache", "data"]);
        assert!(is_own(Path::new("Music/a.mp3")) && !is_own(Path::new("Projects/.git/a.pack")));
    }

    #[test]
    fn only_equal_files_are_twins() {
        let folder = std::env::temp_dir().join(format!("universal-os-twins-{}", std::process::id()));
        fs::create_dir_all(folder.join("more")).unwrap();
        let long = vec![7u8; STEP * 2 + 5];
        let mut other = long.clone();
        *other.last_mut().unwrap() = 8;
        for (name, bytes) in [("a", &long), ("b", &other), ("more/c", &long)] {
            fs::write(folder.join(name), bytes).unwrap();
        }
        std::os::unix::fs::symlink(folder.join("a"), folder.join("link")).unwrap();
        let mut found = Vec::new();
        walk(&folder, |path, about| found.push(Found { path: path.to_owned(), size: about.len(), time: 0 }));
        assert_eq!(found.len(), 3);
        let groups = groups(found);
        assert_eq!(groups.len(), 1);
        let mut names: Vec<_> = groups[0].iter().map(|found| found.path.file_name().unwrap().to_str().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["a", "c"]);
        fs::remove_dir_all(folder).unwrap();
    }
}
