//! What Files shows beside the names: files of many folders in one list, the size of a folder with
//! all that is in it, and how much room a disk has.

use crate::files::{self, why};
use crate::run::Answer;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::time::{Duration, Instant};

const MOST: usize = 2000;
/// A walk through a very large folder, or one that is far away, ends after this time.
const LONGEST: Duration = Duration::from_secs(90);

/// What is known of files in different folders. Those that are gone are left out.
pub fn about(paths: &Value) -> Answer<Value> {
    let look = |path: &str| {
        let full = files::inside(path).ok()?;
        // On another disk nothing behind a link is looked at.
        if path.starts_with(files::DISK) && full.is_symlink() {
            return None;
        }
        let mut item = files::describe(&full)?;
        item["path"] = path.into();
        Some(item)
    };
    let paths = paths.as_array().ok_or("Unknown request")?;
    Ok(paths.iter().filter_map(Value::as_str).take(MOST).filter_map(look).collect())
}

/// All bytes of the files in a folder. A file with several names counts once, and links are not
/// followed.
pub fn size(path: &str) -> Answer<Value> {
    let top = files::listable(path)?;
    let disk = top.metadata().map_err(why)?.dev();
    let (mut all, mut seen, mut folders, start) = (0, HashSet::new(), vec![top], Instant::now());
    unsafe { libc::setpriority(0, 0, 10) };
    while let Some(folder) = folders.pop() {
        if start.elapsed() > LONGEST {
            return Err("This folder contains too many items to count".into());
        }
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else { continue };
            if about.is_dir() {
                if about.dev() == disk {
                    folders.push(entry.path());
                }
            } else if about.is_file() && (about.nlink() < 2 || seen.insert(about.ino())) {
                all += about.len();
            }
        }
    }
    Ok(all.into())
}

/// The room on the disk that a folder is on.
pub fn space(path: &str) -> Answer<Value> {
    let full = CString::new(files::listable(path)?.as_os_str().as_bytes()).unwrap_or_default();
    let mut about = unsafe { std::mem::zeroed::<libc::statvfs>() };
    if unsafe { libc::statvfs(full.as_ptr(), &mut about) } != 0 {
        return Err(why(std::io::Error::last_os_error()));
    }
    // Servers that do not know how much room they have say that it is endless.
    let total = about.f_blocks * about.f_frsize;
    let is_known = total > 0 && total < 1 << 50;
    Ok(if is_known { json!({ "free": about.f_bavail * about.f_frsize, "total": total }) } else { Value::Null })
}
