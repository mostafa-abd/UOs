//! The app Cleaner: files that programs can make again, data of apps that are gone, and the Trash.
//! Files of the user are never a part of it, only what they threw away themselves.

use crate::android_facts::WAITING;
use crate::files::{self, home};
use crate::run::Answer;
use crate::{apps, engine, traces, web_apps, wine};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Prepared fonts and drawings. Without them every app would start slower for a while, and that
/// is the opposite of what people want from a cleaner.
const FASTER: [&str; 6] = ["fontconfig", "mesa_shader_cache", "mesa_shader_cache_db", "radv_builtin_shaders", "nvidia", "gstreamer-1.0"];

fn children(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect()
}

fn is_worth_keeping(path: &Path) -> bool {
    path.file_name().is_some_and(|name| FASTER.iter().any(|fast| name.to_string_lossy().starts_with(fast)))
}

/// What may be deleted in a home folder. Caches of open apps stay, because they are in use.
fn caches(home: &Path, open: &HashSet<String>, browser_runs: bool) -> Vec<PathBuf> {
    let own = home.join(WAITING);
    let mut all = children(&home.join(".cache"));
    all.retain(|path| *path != own && !(browser_runs && path.ends_with("BraveSoftware")));
    for app in children(&home.join(".var/app")) {
        if app.file_name().is_some_and(|name| !open.contains(&*name.to_string_lossy())) {
            all.extend(children(&app.join("cache")));
        }
    }
    // A link is small, and what it leads to can be anything.
    all.retain(|path| !is_worth_keeping(path) && path.symlink_metadata().is_ok_and(|about| !about.is_symlink()));
    all.sort();
    all
}

fn caches_now() -> Vec<PathBuf> {
    caches(&home(), &apps::open_now(), engine::runs())
}

fn disk() -> u64 {
    let path = std::ffi::CString::new(home().as_os_str().as_encoded_bytes()).unwrap_or_default();
    let mut about = unsafe { std::mem::zeroed::<libc::statvfs>() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut about) } != 0 {
        return 0;
    }
    about.f_blocks * about.f_frsize
}

/// How much there is to clean, in bytes. Nothing is deleted.
pub fn look() -> Answer<Value> {
    let cache = caches_now().iter().map(|path| traces::size(path)).sum::<u64>() + wine::temporary(false);
    let left: Vec<Value> =
        traces::left_behind().iter().map(|(id, folder)| json!({ "id": id, "size": traces::size(folder) })).collect();
    let parts = apps::unused();
    Ok(json!({ "cache": cache, "parts": parts, "left": left, "trash": files::trash_size(), "room": apps::room(), "disk": disk() }))
}

/// Deletes only what was chosen: { cache: true, parts: true, trash: true, left: [ids] }.
pub fn clean(chosen: &Value) -> Answer<Value> {
    let _work = apps::Work::begin("clean").map_err(|_| "It is already cleaning")?;
    let before = apps::room();
    let mut problem = Value::Null;
    let mut note = |result: Answer<()>| {
        if let Err(reason) = result {
            problem = reason.into();
        }
    };
    if chosen["cache"] == true {
        for path in caches_now() {
            // What an app is writing at this moment can stay. It is only a cache.
            let _ = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        }
        wine::temporary(true);
        note(web_apps::clear());
    }
    if chosen["parts"] == true {
        apps::drop_unused();
    }
    let wanted: HashSet<&str> = chosen["left"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    // The list is made anew, so nothing but the data of an app that is gone can be named here.
    for (id, folder) in traces::left_behind().into_iter().filter(|(id, _)| wanted.contains(&**id)) {
        traces::forget(&id, &[format!("{id}.desktop")]);
        note(traces::erase(&folder));
    }
    if chosen["trash"] == true {
        note(files::empty_trash().map(|_| ()));
    }
    let room = apps::room();
    Ok(json!({ "freed": room.saturating_sub(before), "room": room, "problem": problem }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_that_come_back_by_themselves_are_cleaned() {
        let home = std::env::temp_dir().join(format!("uos-cleaner-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        for path in [
            ".cache/thumbnails/a", ".cache/fontconfig/a", ".cache/mesa_shader_cache_db/a", ".cache/BraveSoftware/a", ".cache/universal-os/a.apk",
            ".var/app/org.a.Open/cache/a", ".var/app/org.a.Closed/cache/a", ".var/app/org.a.Closed/data/a", "Documents/a", ".config/a",
        ] {
            fs::create_dir_all(home.join(path).parent().unwrap()).unwrap();
            fs::write(home.join(path), "a").unwrap();
        }
        std::os::unix::fs::symlink(home.join("Documents"), home.join(".cache/link")).unwrap();
        let open = HashSet::from(["org.a.Open".to_owned()]);
        let names = |browser: bool| -> Vec<String> {
            caches(&home, &open, browser).iter().map(|path| path.strip_prefix(&home).unwrap().to_str().unwrap().to_owned()).collect()
        };
        assert_eq!(names(true), [".cache/thumbnails", ".var/app/org.a.Closed/cache/a"]);
        assert_eq!(names(false), [".cache/BraveSoftware", ".cache/thumbnails", ".var/app/org.a.Closed/cache/a"]);
        fs::remove_dir_all(home).unwrap();
    }
}
