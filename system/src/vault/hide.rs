//! Folders that the user does not want to see. The mark is on the folder itself, so it still counts
//! after the folder was renamed or moved. It only tidies up: whoever looks for the folder finds it,
//! and nothing in it is encrypted.

use super::{dress, short, OF_THE_SYSTEM};
use crate::files::{self, home, why};
use crate::run::Answer;
use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::fs;
use std::io::Error;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

const MARK: &CStr = c"user.universal-os.hidden";
/// The search for hidden folders ends here, so that it is quick on an old disk too.
const MOST_FOLDERS: usize = 20_000;
const DEEPEST: usize = 10;

fn c_path(path: &Path) -> CString {
    CString::new(path.as_os_str().as_bytes()).unwrap_or_default()
}

/// Only asked for folders. A disk that knows no marks has no hidden ones.
pub fn is_hidden(folder: &Path) -> bool {
    unsafe { libc::lgetxattr(c_path(folder).as_ptr(), MARK.as_ptr(), std::ptr::null_mut(), 0) >= 0 }
}

pub fn set(path: &str, hide: bool) -> Answer<Value> {
    let full = files::folder_at_home(path)?;
    let short = short(&full).ok_or("Your home folder cannot be hidden")?;
    if hide && OF_THE_SYSTEM.contains(&short.as_str()) {
        return Err(format!("Apps save files in “{short}”, so it is always visible"));
    }
    if short.split('/').any(|part| part.starts_with('.')) {
        return Err("This folder belongs to the system".into());
    }
    dress(&full, || mark(&full, hide))
}

fn mark(full: &Path, hide: bool) -> Answer<Value> {
    if is_hidden(full) == hide {
        return Ok(Value::Null);
    }
    let path = c_path(full);
    let result = unsafe {
        if hide {
            libc::lsetxattr(path.as_ptr(), MARK.as_ptr(), b"1".as_ptr().cast(), 1, 0)
        } else {
            libc::lremovexattr(path.as_ptr(), MARK.as_ptr())
        }
    };
    if result == 0 { Ok(Value::Null) } else { Err(why(Error::last_os_error())) }
}

/// Every hidden folder on the disk of the system. It looks for them only when somebody asks, so
/// there is no list that could forget one.
pub fn list() -> Answer<Value> {
    let home = home().canonicalize().map_err(why)?;
    let disk = home.metadata().map_err(why)?.dev();
    let mut found = Vec::new();
    let mut folders = vec![(home, 0)];
    let mut seen = 0;
    while let Some((folder, depth)) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if !is_folder || entry.file_name().as_bytes().starts_with(b".") || seen >= MOST_FOLDERS {
                continue;
            }
            seen += 1;
            let full = entry.path();
            if is_hidden(&full) {
                found.push(json!({ "path": files::page_path(&full), "name": files::name_of(&full) }));
            }
            // What is in a locked folder, or on the disk of a phone, is not looked through.
            if depth < DEEPEST && entry.metadata().is_ok_and(|about| about.dev() == disk) {
                folders.push((full, depth + 1));
            }
        }
    }
    found.sort_by_key(|item| item["name"].as_str().unwrap_or_default().to_lowercase());
    Ok(found.into())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::search;

    /// Called by the test in files.rs, because there is only one home folder for all tests.
    pub fn the_whole_way(home: &Path) {
        fs::create_dir_all(home.join("Documents/Tidy/deep")).unwrap();
        fs::write(home.join("Documents/Tidy/a.txt"), "a").unwrap();
        let names = |folder: &str| -> Vec<String> {
            files::list(folder, false).unwrap().as_array().unwrap().iter().map(|item| item["name"].as_str().unwrap().to_owned()).collect()
        };
        let found = || -> Vec<String> {
            list().unwrap().as_array().unwrap().iter().map(|item| item["path"].as_str().unwrap().to_owned()).collect()
        };
        if set("Documents/Tidy", true).is_err_and(|reason| reason.contains("not supported")) {
            return;
        }
        assert!(!names("Documents").contains(&"Tidy".to_owned()));
        assert_eq!(found(), ["Documents/Tidy"]);
        // It is only in a list that shows what is hidden, and a search does the same.
        let all = files::list("Documents", true).unwrap();
        assert!(all.as_array().unwrap().iter().any(|item| item["name"] == "Tidy" && item["hidden"] == true));
        assert!(search::tests::paths("Documents", json!({ "words": ["tidy"] })).is_empty());
        assert_eq!(search::tests::paths("Documents", json!({ "words": ["tidy"], "hidden": true })), ["Documents/Tidy"]);
        assert!(!search::tests::paths("Documents", json!({ "words": ["a.txt"] })).contains(&"Documents/Tidy/a.txt".to_owned()));
        // Its files are all there, and whoever knows the way can go in.
        assert_eq!(names("Documents/Tidy"), ["a.txt", "deep"]);
        // It stays hidden under another name, and the list still finds it.
        files::rename("Documents/Tidy", "Tidier").unwrap();
        assert!(!names("Documents").contains(&"Tidier".to_owned()));
        assert_eq!(found(), ["Documents/Tidier"]);
        // In the Trash everything can be seen, or it could never be put back.
        files::throw_away("Documents/Tidier").unwrap();
        assert!(files::list_trash().unwrap().as_array().unwrap().iter().any(|item| item["name"] == "Tidier"));
        assert!(found().is_empty());
        files::put_back("Tidier", None).unwrap();
        set("Documents/Tidier", false).unwrap();
        set("Documents/Tidier", false).unwrap();
        assert!(names("Documents").contains(&"Tidier".to_owned()));
        assert!(found().is_empty());
        for path in ["", "Documents", "Downloads", "../..", "/etc", ".config", "Documents/Tidier/a.txt", "Documents/nothing"] {
            assert!(set(path, true).is_err(), "{path:?} cannot be hidden");
        }
        fs::remove_dir_all(home.join("Documents/Tidier")).unwrap();
    }
}
