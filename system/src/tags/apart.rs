//! Tags of items on disks that have no place for them, such as sticks with FAT or exFAT and some
//! servers. This computer remembers them, by the number of the disk and the path there. Other
//! computers do not know them.

use super::ours;
use crate::backup;
use crate::files::why;
use crate::run::Answer;
use crate::safe;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// By disk and by path: the names of the tags, with commas.
type Disks = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Default)]
struct List {
    disks: Disks,
    changed: bool,
    is_waiting: bool,
}

static LIST: Mutex<Option<List>> = Mutex::new(None);

fn file() -> PathBuf {
    ours().join("disk-tags.json")
}

fn load() -> List {
    let disks = fs::read_to_string(file()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    List { disks, ..List::default() }
}

fn with<T>(work: impl FnOnce(&mut List) -> T) -> T {
    work(LIST.lock().unwrap().get_or_insert_with(load))
}

fn is_empty() -> bool {
    with(|list| list.disks.is_empty())
}

/* ---------- Where an item is ---------- */

/// The folder that was asked about last. A listing asks about all items of one folder.
type Known = (PathBuf, Option<(String, PathBuf)>, Instant);
static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

/// The disk of a folder, and its path there. The disk can be another one a moment later.
fn folder_place(folder: &Path) -> Option<(String, PathBuf)> {
    #[cfg(test)]
    if let Some(top) = tests::bare_top(folder) {
        return Some((top.to_string_lossy().into_owned(), folder.strip_prefix(&top).ok()?.into()));
    }
    let mut known = KNOWN.lock().unwrap();
    if let Some((_, place, _)) = known.as_ref().filter(|(path, _, time)| path == folder && time.elapsed() < Duration::from_secs(1)) {
        return place.clone();
    }
    let place = (|| {
        let disk = folder.metadata().ok()?.dev();
        let top = folder.ancestors().take_while(|path| path.metadata().is_ok_and(|about| about.dev() == disk)).last()?;
        Some((backup::disk_name(top)?, folder.strip_prefix(top).ok()?.to_owned()))
    })();
    *known = Some((folder.into(), place.clone(), Instant::now()));
    place
}

fn place(path: &Path) -> Option<(String, String)> {
    let (disk, folder) = folder_place(path.parent()?)?;
    Some((disk, folder.join(path.file_name()?).to_str()?.to_owned()))
}

/* ---------- Reading and writing ---------- */

pub fn get(path: &Path, has_place: impl Fn(&Path) -> bool) -> Option<String> {
    if is_empty() || has_place(path) {
        return None;
    }
    let (disk, path) = place(path)?;
    with(|list| list.disks.get(&disk)?.get(&path).cloned())
}

/// `names` can be empty. `flush` brings it to the disk.
pub fn set(path: &Path, names: &str) -> Answer<()> {
    let Some((disk, path)) = place(path) else {
        return if names.is_empty() { Ok(()) } else { Err("This disk does not support tags".into()) };
    };
    with(|list| {
        let items = list.disks.entry(disk).or_default();
        if names.is_empty() { items.remove(&path) } else { items.insert(path, names.into()) };
        noted(list);
    });
    Ok(())
}

/// An item has another name or folder on its disk now, with everything in it.
pub fn moved(from: &Path, to: &Path) {
    if is_empty() {
        return;
    }
    let (Some((disk, old)), Some((other, new))) = (place(from), place(to)) else { return };
    with(|list| {
        let taken = list.disks.get_mut(&disk).map(|items| take(items, &old)).unwrap_or_default();
        if !taken.is_empty() {
            list.disks.entry(other).or_default().extend(taken.into_iter().map(|(rest, names)| (format!("{new}{rest}"), names)));
            noted(list);
        }
    });
}

/// An item is not there any more. A new one with its name has no tags.
pub fn gone(path: &Path) {
    if is_empty() {
        return;
    }
    let Some((disk, path)) = place(path) else { return };
    with(|list| {
        if list.disks.get_mut(&disk).is_some_and(|items| !take(items, &path).is_empty()) {
            noted(list);
        }
    });
}

/// Takes out an item and what is in it: the rest of each path, and the names.
fn take(items: &mut BTreeMap<String, String>, path: &str) -> Vec<(String, String)> {
    let is_it = |one: &str| one.strip_prefix(path).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    let keys: Vec<String> = items.keys().filter(|key| is_it(key)).cloned().collect();
    keys.into_iter().filter_map(|key| items.remove(&key).map(|names| (key[path.len()..].to_owned(), names))).collect()
}

pub fn tidy(better: impl Fn(&str) -> String) {
    with(|list| {
        for items in list.disks.values_mut() {
            items.values_mut().for_each(|names| *names = better(names));
            items.retain(|_, names| !names.is_empty());
        }
        noted(list);
    });
    flush();
}

/// A copy with many items changes the list many times, and it is written once.
fn noted(list: &mut List) {
    list.disks.retain(|_, items| !items.is_empty());
    list.changed = true;
    if !std::mem::replace(&mut list.is_waiting, true) {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(1));
            with(|list| list.is_waiting = false);
            flush();
        });
    }
}

/// Before an original is deleted for its copy, the list has to be on the disk.
pub fn flush() {
    with(|list| {
        if !list.changed {
            return;
        }
        let written = fs::create_dir_all(ours()).and_then(|()| safe::write(&file(), json!(list.disks).to_string().as_bytes(), 0o600));
        match written {
            Ok(()) => list.changed = false,
            Err(error) => eprintln!("The tags of other disks were not saved: {}", why(error)),
        }
    });
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Folders that behave like disks without a place for tags.
    static BARE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    pub fn pretend(folder: &Path) {
        BARE.lock().unwrap().push(folder.into());
    }

    pub fn bare_top(folder: &Path) -> Option<PathBuf> {
        BARE.lock().unwrap().iter().find(|top| folder.starts_with(top)).cloned()
    }

    pub fn is_bare(path: &Path) -> bool {
        bare_top(path).is_some()
    }

    #[test]
    fn a_folder_takes_everything_in_it_along() {
        let list = [("a", "Red"), ("a/b/c.txt", "Work"), ("ab", "Blue")];
        let mut items = list.iter().map(|(path, names)| ((*path).to_owned(), (*names).to_owned())).collect();
        let mut taken = take(&mut items, "a");
        taken.sort();
        assert_eq!(taken, [("".to_owned(), "Red".to_owned()), ("/b/c.txt".to_owned(), "Work".to_owned())]);
        assert_eq!(items.into_keys().collect::<Vec<_>>(), ["ab"]);
    }
}
