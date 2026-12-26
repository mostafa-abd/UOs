//! Chrome and Edge let no other program put anything into them, and that stays so. Their own way in is
//! an extension that the person adds. This module lays a folder with one into the home folder, opens
//! the browser, and takes the folder away again.
//!
//! "Sign-Ins to Add"   brings a file with sign-ins into a browser. The file in it stays closed: only the
//!                     page of the extension opens it, in the memory of that browser, with the password
//! "Sign-Ins to Save"  the extension of "Move to Universal OS", which writes such a file

use super::browsers::{self, Browser, OPEN};
use super::package::open_plain;
use super::place;
use crate::files::{home, why};
use crate::run::Answer;
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

const ADD: &str = "Sign-Ins to Add";
const SAVE: &str = "Sign-Ins to Save";
const LARGEST: u64 = 256 << 20;
const NOTE: &str = "about.json";
/// Where the image keeps the extension that saves sign-ins.
const SAVER: &str = "/usr/share/universal-os/extension";
const PAGES: [(&str, &str); 7] = [
    ("manifest.json", include_str!("put/manifest.json")), ("open.js", include_str!("put/open.js")), ("page.html", include_str!("put/page.html")),
    ("page.css", include_str!("put/page.css")), ("page.js", include_str!("put/page.js")), ("rules.js", include_str!("put/rules.js")), ("ar.js", include_str!("put/ar.js")),
];

/// Which file goes into which profile: the number of it, and how many there are.
pub struct Turn<'a> {
    pub from: &'a str,
    pub file: &'a Path,
    pub profile: &'a str,
    pub name: &'a str,
    pub at: usize,
    pub count: usize,
}

/// Takes away one of the folders, but never one that the person made.
fn clear(folder: &Path) -> Answer<()> {
    if folder.symlink_metadata().is_err() {
        return Ok(());
    }
    // After a power cut it can be empty.
    if fs::remove_dir(folder).is_ok() {
        return Ok(());
    }
    if folder.is_symlink() || !folder.join(NOTE).is_file() {
        return Err(format!("There is already another folder with the name “{}” in your home folder. Please rename it first", folder.file_name().unwrap_or_default().to_string_lossy()));
    }
    fs::remove_dir_all(folder).map_err(why)
}

/// A new folder that only the person can read. The note comes first, so that a power cut leaves
/// nothing that cannot be taken away.
fn begin(folder: &Path, about: &Value) -> Answer<()> {
    clear(folder)?;
    fs::DirBuilder::new().mode(0o700).create(folder).map_err(why)?;
    write(folder, NOTE, about.to_string().as_bytes())
}

fn write(folder: &Path, name: &str, content: &[u8]) -> Answer<()> {
    crate::safe::write(&folder.join(name), content, 0o600).map_err(why)
}

/// The page of the browser for its extensions. A browser opens it only when the person types it.
fn page_of(browser: &Browser) -> &'static str {
    if browser.id == "edge" { "edge://extensions" } else { "chrome://extensions" }
}

fn add_in(home: &Path, to: &Browser, turn: &Turn, language: &str) -> Answer<Value> {
    // The file is only copied, and nobody can open it without the password.
    let mut closed = Vec::new();
    open_plain(turn.file).map_err(why)?.take(LARGEST).read_to_end(&mut closed).map_err(why)?;
    if !super::signin::is_closed(&closed) {
        return Err("This is not a file with sign-ins".into());
    }
    let about = json!({
        "way": "add", "from": turn.from, "browser": to.id, "browserName": to.name, "profile": turn.profile, "name": turn.name,
        "at": turn.at, "count": turn.count, "folder": ADD, "page": page_of(to), "language": language,
    });
    let folder = home.join(ADD);
    begin(&folder, &about)?;
    for (name, content) in PAGES {
        write(&folder, name, content.as_bytes())?;
    }
    write(&folder, "helper.js", browsers::HELPER.as_bytes())?;
    write(&folder, "sign-ins.uosmove", &closed)?;
    Ok(about)
}

pub fn add(to: &Browser, turn: &Turn, language: &str) -> Answer<Value> {
    let about = add_in(&home(), to, turn, language)?;
    to.show_in(turn.profile, None)?;
    Ok(about)
}

fn save_in(home: &Path, saver: &Path, from: &Browser) -> Answer<Value> {
    if !saver.join("manifest.json").is_file() {
        return Err("The extension for this is not part of this version yet".into());
    }
    let about = json!({ "way": "save", "browser": from.id, "browserName": from.name, "folder": SAVE, "page": page_of(from) });
    let folder = home.join(SAVE);
    begin(&folder, &about)?;
    for entry in fs::read_dir(saver).map_err(why)?.flatten().filter(|entry| entry.path().is_file()) {
        write(&folder, &entry.file_name().to_string_lossy(), &fs::read(entry.path()).map_err(why)?)?;
    }
    Ok(about)
}

pub fn save(from: &Browser) -> Answer<Value> {
    if !from.is_installed() {
        return Err(format!("{} is not installed", from.name));
    }
    let about = save_in(&home(), Path::new(SAVER), from)?;
    // Here the browser may be open, because nothing is written into its files.
    from.show(None)?;
    Ok(about)
}

fn folders() -> [PathBuf; 2] {
    [ADD, SAVE].map(|name| home().join(name))
}

/// What the person is in the middle of, also after a new start.
pub fn now() -> Value {
    let about = |folder: PathBuf| serde_json::from_str::<Value>(&fs::read_to_string(folder.join(NOTE)).ok()?).ok();
    folders().into_iter().filter(|folder| !folder.is_symlink()).find_map(about).unwrap_or_default()
}

/// Everything of it goes away, whether it is done or not.
pub fn end() -> Answer<()> {
    folders().iter().filter(|folder| folder.join(NOTE).is_file()).try_for_each(|folder| clear(folder))
}

/// The browser has to be closed before its profile is made.
pub fn check(to: &Browser) -> Answer<()> {
    if !to.takes_files() || to.id == "firefox" {
        return Err(format!("{} does not allow other programs to add anything to it", to.name));
    }
    if to.runs() { Err(OPEN.into()) } else if place::room(&home()) < 2 * LARGEST { Err(place::FULL.into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::super::package::tests::Made;
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_folder_holds_only_a_closed_file() {
        let made = Made::new("hand", &json!({ "version": 1 }), &[]);
        let (home, file) = (made.home(), made.0.join("a.uosmove"));
        let chrome = browsers::find("chrome").unwrap();
        fs::write(&file, super::super::signin::tests::close(&json!({ "version": 1, "cookies": ["made-up-secret"] }), "word", 1)).unwrap();
        let turn = Turn { from: "edge", file: &file, profile: "Profile 1", name: "Work", at: 0, count: 2 };
        let about = add_in(&home, chrome, &turn, "ar").unwrap();
        assert_eq!((&about["page"], &about["count"], &about["folder"]), (&json!("chrome://extensions"), &json!(2), &json!(ADD)));
        let folder = home.join(ADD);
        assert_eq!(folder.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            assert_eq!(entry.metadata().unwrap().permissions().mode() & 0o777, 0o600);
            assert!(!String::from_utf8_lossy(&fs::read(entry.path()).unwrap()).contains("made-up-secret"));
        }
        // Every file that the page asks for is there.
        let page = fs::read_to_string(folder.join("page.html")).unwrap();
        for name in ["helper.js", "page.js", "page.css"] {
            assert!(page.contains(name) && folder.join(name).is_file());
        }
        assert!(folder.join("rules.js").is_file() && folder.join("ar.js").is_file());
        // Once more takes the place of it.
        add_in(&home, chrome, &Turn { at: 1, ..turn }, "en").unwrap();
        fs::write(&file, "text").unwrap();
        assert!(add_in(&home, chrome, &Turn { from: "edge", file: &file, profile: "Default", name: "", at: 0, count: 1 }, "en").is_err());
        clear(&folder).unwrap();
        assert!(!folder.exists());
    }

    #[test]
    fn a_folder_of_the_person_stays() {
        let made = Made::new("hand-own", &json!({ "version": 1 }), &[]);
        let own = made.home().join(SAVE);
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("letter"), "x").unwrap();
        let saver = made.0.join("saver");
        let edge = browsers::find("edge").unwrap();
        assert!(save_in(&made.home(), &saver, edge).is_err());
        fs::create_dir_all(&saver).unwrap();
        fs::write(saver.join("manifest.json"), "{}").unwrap();
        assert!(save_in(&made.home(), &saver, edge).is_err());
        assert!(own.join("letter").is_file());
        fs::remove_dir_all(&own).unwrap();
        assert_eq!(save_in(&made.home(), &saver, edge).unwrap()["page"], "edge://extensions");
        assert!(own.join("manifest.json").is_file());
    }
}
