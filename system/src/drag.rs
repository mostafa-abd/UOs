//! Files on their way between the shell and other apps, held with the mouse.
//!
//! The shell is a page, and a page can neither offer files to other apps nor see where files are
//! that it gets. Brave can do both: what it has in a field for files, it offers to every app, also
//! to the ones in a closed room, and it knows the path of a file that was dropped. So the bridge
//! puts files into such a field and asks Brave for paths. The page never says a path that was not
//! checked, and it names a file from outside only by its number.

use crate::browser::Browser;
use crate::files;
use crate::paste::full_paths;
use crate::run::Answer;
use crate::{base64, fresh};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;

/// The field in shell/index.html.
const FIELD: &str = "drag-files";
const MOST: usize = 500;
/// A picture out of a web page has no path, so its bytes come along.
const LARGEST: usize = 48 << 20;
const GONE: &str = "This file no longer exists";

/// Where the files are that were dropped last.
static DROPPED: Mutex<Vec<Option<PathBuf>>> = Mutex::new(Vec::new());

/// Gets files ready, before they leave the shell.
pub fn ready(browser: &Browser, paths: &Value) -> Answer<Value> {
    let paths = full_paths(paths)?;
    if paths.is_empty() || paths.len() > MOST {
        return Err("This number of files cannot be dragged at the same time".into());
    }
    browser.choose(FIELD, &paths).map(|()| Value::Null)
}

/// What was dropped on the page: `path` when it is one of the files of the user, `outside` when it
/// lies elsewhere, and neither when it has no place at all.
pub fn dropped(browser: &Browser, count: u64) -> Answer<Value> {
    let count = usize::try_from(count).unwrap_or(MOST).min(MOST);
    let places: Vec<_> = (0..count).map(|at| browser.path_of(&format!("uosDropped[{at}]")).map(PathBuf::from)).collect();
    let views = places.iter().map(view).collect();
    *DROPPED.lock().unwrap() = places;
    Ok(views)
}

fn view(place: &Option<PathBuf>) -> Value {
    let known = place.as_ref().map(|full| files::page_path_of(full));
    json!({ "path": known.clone().flatten(), "outside": known.is_some_and(|path| path.is_none()) })
}

/// Copies a dropped file from outside into a folder and returns its name there.
pub fn take(at: u64, folder: &str) -> Answer<Value> {
    let place = DROPPED.lock().unwrap().get(at as usize).cloned().flatten().ok_or(GONE)?;
    files::copy_in(&place, folder)
}

/// Makes a file of something that came without a place, and returns its name.
pub fn write(folder: &str, name: &str, data: &str) -> Answer<Value> {
    if data.len() > LARGEST {
        return Err("This is too large".into());
    }
    let bytes = base64::read(data).ok_or("Unknown request")?;
    fresh::put(folder, name, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_hears_what_can_be_done_with_a_file() {
        assert_eq!(view(&None), json!({ "path": null, "outside": false }));
        assert_eq!(view(&Some(PathBuf::from("/usr/share/a.png"))), json!({ "path": null, "outside": true }));
    }

    #[test]
    fn only_what_was_dropped_is_taken() {
        DROPPED.lock().unwrap().clear();
        assert_eq!(take(0, "").unwrap_err(), GONE);
        *DROPPED.lock().unwrap() = vec![None];
        assert_eq!(take(0, "").unwrap_err(), GONE);
        assert_eq!(take(u64::MAX, "").unwrap_err(), GONE);
        assert!(write("", "a.png", "no base64!").is_err());
    }
}
