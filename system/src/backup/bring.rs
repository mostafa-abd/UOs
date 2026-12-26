//! Takes everything back from a backup: on this computer, or on a new one. Files come at once.
//! Settings, accounts and what apps have written lie beside the present ones until the next start,
//! because open programs would write over them.

use super::store::{self, Store};
use super::{room, show, store_on, BUSY, NOW, ONE};
use crate::apps;
use crate::files::{home, why};
use crate::run::Answer;
use crate::{past, safe};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// In here is "new", what has come, "ready" once all of it is there, and "old", what it has replaced.
const BRINGING: &str = ".local/share/universal-os/bringing";
/// A list of the apps from the Store. The apps themselves are not in the backup.
const APPS: &str = ".local/share/universal-os/backup-apps.json";
/// The ones that are not here yet, after everything was taken back.
const WANTED: &str = ".local/share/universal-os/wanted-apps.json";
/// So much stays free on this computer, in bytes.
const LEAST_LEFT: u64 = 500_000_000;
const WEEK: Duration = Duration::from_secs(7 * 24 * 3600);

/// These folders belong to many programs. In all others the files belong together, as in the profile
/// of a browser, so they are replaced as a whole.
const SHARED: [&str; 10] = [
    "", ".config", ".config/universal-os", ".config/BraveSoftware", ".local", ".local/share", ".local/share/universal-os",
    ".local/state", ".var", ".var/app",
];
/// These stay as they are on this computer.
const STAYS: [&str; 3] = [".config/universal-os/backup", ".local/state/universal-os", BRINGING];

fn ids(path: &Path) -> Vec<String> {
    let list: Option<Vec<String>> = fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
    list.unwrap_or_default().into_iter().filter(|id| apps::good_id(id).is_ok()).collect()
}

fn installed() -> Vec<String> {
    let list = apps::list().unwrap_or_default();
    list.as_array().into_iter().flatten().filter_map(|app| app["id"].as_str().map(str::to_owned)).collect()
}

/// Before each backup.
pub fn list_apps() {
    let _ = safe::write(&home().join(APPS), json!(installed()).to_string().as_bytes(), 0o600);
}

/// What was on the old computer and is not here.
pub fn missing_apps() -> Vec<String> {
    let mut wanted = ids(&home().join(WANTED));
    if !wanted.is_empty() {
        let here = installed();
        wanted.retain(|id| !here.contains(id));
    }
    wanted
}

pub fn forget_apps() -> Answer<Value> {
    let _ = fs::remove_file(home().join(WANTED));
    Ok(Value::Null)
}

/// Whether settings come at the next start.
pub fn is_waiting() -> bool {
    home().join(BRINGING).join("ready").exists()
}

/// Files that are there already and are different get the content from the backup. Nothing is deleted,
/// and a version of now is kept before. Without one, only older files are replaced.
pub fn bring(disk: &str, name: &str, password: &str, time: u64, with_files: bool, with_settings: bool) -> Answer<Value> {
    let _one = ONE.try_lock().map_err(|_| BUSY)?;
    let store = store_on(disk, name, password)?;
    store::begin();
    show("look", None);
    let result = bring_now(&store, time, with_files, with_settings);
    *NOW.lock().unwrap() = None;
    super::tell();
    result.map(|()| Value::Null)
}

pub(super) fn bring_now(store: &Store, time: u64, with_files: bool, with_settings: bool) -> Answer<()> {
    let version = store.name_of(time)?;
    let home = home();
    let kept = past::is_on() && past::keep().is_ok();
    let overwrite = if kept { "if-changed" } else { "if-newer" };
    let restore = |step: &str, to: &Path, more: &[&str]| -> Answer<()> {
        let to = to.to_string_lossy();
        let args = [&["restore", &version, "--no-lock", "--target", &to][..], more].concat();
        // First a rehearsal, because half of the files would help nobody. What is the same is not counted.
        let mut needed = LEAST_LEFT;
        store.run(&[&args[..], &["--dry-run"]].concat(), None, |line| {
            if line["message_type"] == "summary" {
                needed += line["total_bytes"].as_u64().unwrap_or(0);
            }
        })?;
        let missing = needed.saturating_sub(room(&home).0);
        if missing > 0 {
            return Err(format!("There is not enough space on this computer. {} GB are missing", missing.div_ceil(1_000_000_000)));
        }
        store.run(&args, None, |line| {
            if line["message_type"] == "status" {
                show(step, line["percent_done"].as_f64().map(|done| (done * 100.0) as u64));
            }
        })?;
        Ok(())
    };
    if with_files {
        show("files", None);
        restore("files", &home, &["--exclude", "/.*", "--overwrite", overwrite])?;
    }
    if with_settings {
        show("settings", None);
        let place = home.join(BRINGING);
        let _ = fs::remove_dir_all(&place);
        fs::create_dir_all(place.join("new")).map_err(why)?;
        restore("settings", &place.join("new"), &["--include", "/.*"]).inspect_err(|_| drop(fs::remove_dir_all(&place)))?;
        safe::write(&place.join("ready"), b"", 0o600).map_err(why)?;
    }
    Ok(())
}

/// Puts what has come in its place, before the browser and the apps start. It can be stopped at any
/// moment and goes on with the rest at the next start.
pub fn settle() {
    let (home, place) = (home(), home().join(BRINGING));
    if place.join("ready").exists() {
        if let Err(reason) = settle_in(&home, &place, Path::new("")) {
            eprintln!("Not everything from the backup is in its place: {reason}");
            return;
        }
        let _ = fs::copy(home.join(APPS), home.join(WANTED));
        let _ = fs::remove_dir_all(place.join("new"));
        let _ = fs::remove_file(place.join("ready"));
    }
    // For the case that something is missing afterwards.
    let is_old = |folder: PathBuf| folder.metadata().and_then(|about| about.modified()).is_ok_and(|time| time.elapsed().is_ok_and(|age| age > WEEK));
    if place.exists() && !place.join("ready").exists() && is_old(place.clone()) {
        let _ = fs::remove_dir_all(place);
    }
}

fn settle_in(home: &Path, place: &Path, folder: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(place.join("new").join(folder))? {
        let entry = entry?;
        let path = folder.join(entry.file_name());
        let (now, old) = (home.join(&path), place.join("old").join(&path));
        if STAYS.iter().any(|stays| path == Path::new(stays)) {
            continue;
        }
        let is_shared = SHARED.iter().any(|shared| path == Path::new(shared));
        if is_shared && entry.file_type()?.is_dir() && now.is_dir() {
            settle_in(home, place, &path)?;
            continue;
        }
        if now.symlink_metadata().is_ok() {
            fs::create_dir_all(old.parent().unwrap_or(place))?;
            // Only when this was done before, with another backup.
            let _ = if old.is_dir() { fs::remove_dir_all(&old) } else { fs::remove_file(&old) };
            fs::rename(&now, &old)?;
        }
        fs::rename(entry.path(), &now)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_take_their_places() {
        let home = std::env::temp_dir().join(format!("uos-bring-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let place = home.join(BRINGING);
        let write = |path: PathBuf, text: &str| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let read = |path: &str| fs::read_to_string(home.join(path)).ok();
        write(home.join(".config/app/a"), "now");
        write(home.join(".config/app/only-now"), "now");
        write(home.join(".config/other"), "now");
        write(home.join(".config/universal-os/backup/choices.json"), "now");
        write(home.join(".local/share/flatpak/app"), "now");
        write(place.join("new/.config/app/a"), "then");
        write(place.join("new/.config/universal-os/backup/choices.json"), "then");
        write(place.join("new/.config/universal-os/input.json"), "then");
        write(place.join("new/.var/app/org.x/data/b"), "then");
        write(place.join("new/.bashrc"), "then");
        settle_in(&home, &place, Path::new("")).unwrap();
        assert_eq!(read(".config/app/a").as_deref(), Some("then"));
        assert_eq!(read(".config/app/only-now"), None, "files of two times are not mixed");
        assert_eq!(read(".config/other").as_deref(), Some("now"));
        assert_eq!(read(".config/universal-os/backup/choices.json").as_deref(), Some("now"));
        assert_eq!(read(".config/universal-os/input.json").as_deref(), Some("then"));
        assert_eq!(read(".local/share/flatpak/app").as_deref(), Some("now"));
        assert_eq!(read(".var/app/org.x/data/b").as_deref(), Some("then"));
        assert_eq!(read(".bashrc").as_deref(), Some("then"));
        assert_eq!(fs::read_to_string(place.join("old/.config/app/only-now")).unwrap(), "now");
        // After a power cut it goes on: what was moved already is not there a second time.
        settle_in(&home, &place, Path::new("")).unwrap();
        assert_eq!(read(".config/app/a").as_deref(), Some("then"));
        fs::remove_dir_all(home).unwrap();
    }
}
