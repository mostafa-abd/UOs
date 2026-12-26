//! Moving between the browsers of one person: bookmarks and history go directly, where a browser lets
//! the program that started it speak to it. Sign-ins only leave a browser through the extension that
//! the person added to it, and passwords through the export of the browser itself.

use super::pipe::Pipe;
use super::{package::safe, signin};
use crate::engine;
use crate::files::{home, why};
use crate::run::Answer;
use crate::secrets::sqlite;
use crate::traces;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const HELPER: &str = include_str!("helper.js");
pub const OPEN: &str = "Please close this browser and all of its windows first";

pub struct Browser {
    pub id: &'static str,
    pub name: &'static str,
    /// Its id on Flathub, or where its program is.
    place: &'static str,
    /// Its data, below the home folder.
    data: &'static str,
    /// Whether it lets the program that started it speak to it. Chrome and Edge do that only for data
    /// that is not the one of the person, and that is theirs to decide.
    speaks: bool,
}

pub const ALL: [Browser; 5] = [
    Browser { id: "brave", name: "Brave", place: "/opt/brave.com/brave/brave", data: ".config/BraveSoftware/Brave-Browser", speaks: true },
    Browser { id: "chrome", name: "Google Chrome", place: "/opt/google/chrome/chrome", data: ".config/google-chrome", speaks: false },
    Browser { id: "edge", name: "Microsoft Edge", place: "/opt/microsoft/msedge/msedge", data: ".config/microsoft-edge", speaks: false },
    Browser { id: "chromium", name: "Chromium", place: "org.chromium.Chromium", data: ".var/app/org.chromium.Chromium/config/chromium", speaks: true },
    Browser { id: "firefox", name: "Firefox", place: "org.mozilla.firefox", data: ".var/app/org.mozilla.firefox", speaks: false },
];

pub fn find(id: &str) -> Answer<&'static Browser> {
    ALL.iter().find(|browser| browser.id == id).ok_or_else(|| "This browser is not known".into())
}

impl Browser {
    fn is_flatpak(&self) -> bool {
        !self.place.starts_with('/')
    }

    pub fn is_installed(&self) -> bool {
        if self.is_flatpak() { traces::flatpaks().join("app").join(self.place).join("current").exists() } else { Path::new(self.place).exists() }
    }

    fn is_it(&self, program: &str, line: &str) -> bool {
        let is_helper = line.split(['\0', ' ']).any(|arg| arg.starts_with("--type=") || arg == "-contentproc");
        let name = match self.id {
            "chromium" => "/app/chromium/chrome",
            "firefox" => "/app/lib/firefox/firefox",
            _ => self.place,
        };
        program.trim_end_matches(" (deleted)") == name && !is_helper
    }

    pub fn runs(&self) -> bool {
        if self.id == "brave" {
            return engine::runs();
        }
        let entries = fs::read_dir("/proc").into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).any(|place| {
            let (Ok(program), Ok(line)) = (fs::read_link(place.join("exe")), fs::read(place.join("cmdline"))) else { return false };
            self.is_it(&program.to_string_lossy(), &String::from_utf8_lossy(&line))
        })
    }

    pub fn view(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "installed": self.is_installed(), "open": self.runs(), "speaks": self.speaks })
    }

    /// Opens a window for the person, with a page if there is one.
    pub fn show(&self, url: Option<&str>) -> Answer<()> {
        let page = url.filter(|url| url.starts_with("https://") || url.starts_with("http://"));
        let more: Vec<&str> = page.into_iter().collect();
        match self.id {
            "brave" => crate::run::start(engine::START, &more),
            _ if self.is_flatpak() => crate::run::start("flatpak", &[&["run", "--user", self.place], &more[..]].concat()),
            "chrome" => crate::run::start("/usr/bin/google-chrome-stable", &more),
            _ => crate::run::start("/usr/bin/microsoft-edge-stable", &more),
        }
    }

    /// Starts it without a window and with the data of the person, only when it is closed.
    fn begin(&self, helper: bool) -> Answer<Pipe> {
        if !self.speaks {
            return Err(format!("{} does not allow other programs to add anything to it", self.name));
        }
        if !self.is_installed() {
            return Err(format!("{} is not installed", self.name));
        }
        if self.runs() {
            return Err(OPEN.into());
        }
        let mut args = vec!["--no-startup-window"];
        if helper {
            args.push("--enable-unsafe-extension-debugging");
        }
        if self.is_flatpak() { Pipe::start("flatpak", &[&["run", "--user", self.place], &args[..]].concat()) } else { Pipe::start(engine::START, &args) }
    }
}

/* ---------- The helper for bookmarks and history ---------- */

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// It may read and write bookmarks and the history, and nothing else.
fn manifest() -> Value {
    json!({
        "manifest_version": 3, "name": "Universal OS Move", "version": "1", "description": "Moves bookmarks and history, and is removed afterwards",
        "permissions": ["bookmarks", "history"], "background": { "service_worker": "helper.js" },
    })
}

fn make_helper(browser: &Browser) -> Answer<Folder> {
    // An app of Flathub sees only its own folders.
    let own = home().join(".var/app").join(browser.place).join("cache");
    let base = if browser.is_flatpak() { own } else { std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from) };
    let folder = Folder(base.join("universal-os-move-helper"));
    let _ = fs::remove_dir_all(&folder.0);
    fs::create_dir_all(&folder.0).map_err(why)?;
    fs::write(folder.0.join("manifest.json"), manifest().to_string()).map_err(why)?;
    fs::write(folder.0.join("helper.js"), HELPER).map_err(why)?;
    Ok(folder)
}

fn helper_target(pipe: &mut Pipe, id: &str) -> Answer<String> {
    let start = format!("chrome-extension://{id}/");
    for _ in 0..50 {
        let targets = pipe.ask("Target.getTargets", json!({}))?;
        let own = targets["targetInfos"].as_array().into_iter().flatten()
            .find(|one| one["type"] == "service_worker" && one["url"].as_str().is_some_and(|url| url.starts_with(&start)));
        if let Some(target) = own.and_then(|one| one["targetId"].as_str()) {
            // It is listed a moment before its code has run.
            if pipe.run_in(target, "typeof uosAddHistory === 'function' && Boolean(chrome.bookmarks && chrome.history)", 10).is_ok_and(|ready| ready == true) {
                return Ok(target.to_owned());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err(super::pipe::SILENT.into())
}

/// Does something with the helper in the browser, and takes the helper out again in any case.
fn with_helper<T>(browser: &Browser, pipe: &mut Pipe, work: impl FnOnce(&mut Pipe, &str) -> Answer<T>) -> Answer<T> {
    let folder = make_helper(browser)?;
    let loaded = pipe.ask("Extensions.loadUnpacked", json!({ "path": folder.0 }))?;
    let id = loaded["id"].as_str().unwrap_or_default().to_owned();
    let done = helper_target(pipe, &id).and_then(|target| work(pipe, &target));
    pipe.ask("Extensions.uninstall", json!({ "id": id }))?;
    done
}

/* ---------- Reading ---------- */

/// { bookmarks, history }, as an extension would see them.
fn read(browser: &Browser) -> Answer<Value> {
    if browser.id == "firefox" {
        if browser.runs() {
            return Err(OPEN.into());
        }
        let profile = firefox_profile(&home().join(browser.data)).ok_or("Firefox does not have any bookmarks or history yet")?;
        // While Firefox is closed, everything is in this one file.
        return places(&fs::read(profile.join("places.sqlite")).map_err(why)?).ok_or_else(|| "The history of Firefox cannot be read".into());
    }
    if !browser.speaks {
        return Err(format!("{} does not allow other programs to read from it. Please use the extension in that browser", browser.name));
    }
    let mut pipe = browser.begin(true)?;
    let found = with_helper(browser, &mut pipe, |pipe, target| pipe.run_in(target, "uosRead()", 60))?;
    pipe.end()?;
    Ok(found)
}

/// The folder of the profile that Firefox opens by itself.
fn firefox_profile(data: &Path) -> Option<PathBuf> {
    [".mozilla/firefox", "config/mozilla/firefox"].iter().map(|base| data.join(base)).find_map(|base| {
        let list = fs::read_to_string(base.join("profiles.ini")).ok()?;
        let paths = |start: &str, key: &str| -> Vec<String> {
            let parts = list.split("\n[").filter(|part| part.trim_start_matches('[').starts_with(start));
            parts.filter_map(|part| part.lines().find_map(|line| line.strip_prefix(key))).map(str::to_owned).collect()
        };
        let chosen = paths("Install", "Default=").into_iter().chain(paths("Profile", "Path="));
        chosen.filter_map(|path| Some(base.join(safe(path.trim())?))).find(|path| path.join("places.sqlite").is_file())
    })
}

/// The things in a folder of bookmarks, and in the folders below it.
fn below(id: i64, deep: usize, all: &dyn Fn(i64) -> Vec<(i64, Value)>) -> Vec<Value> {
    let own = if deep > 0 { all(id) } else { Vec::new() };
    own.into_iter().map(|(id, mut node)| {
        if node["url"].is_null() {
            node["children"] = below(id, deep - 1, all).into();
        }
        node
    }).collect()
}

/// The bookmarks and the history of Firefox, in the form that the others use.
fn places(file: &[u8]) -> Option<Value> {
    // Firefox writes new rows into a second file first. Closed, it has moved them all here.
    let mut file = file.to_vec();
    if file.get(18..20)? == [2, 2] {
        file[18..20].copy_from_slice(&[1, 1]);
    }
    let (sites, marks) = (sqlite::table(&file, "moz_places")?, sqlite::table(&file, "moz_bookmarks")?);
    let (url, title, last) = (sites.column("url")?, sites.column("title")?, sites.column("last_visit_date")?);
    let text = |row: &[sqlite::Cell], column: usize| row.get(column).map(sqlite::Cell::text).unwrap_or_default();
    let number = |row: &[sqlite::Cell], column: usize| row.get(column).map_or(0, |cell| cell.number);
    let mut urls = std::collections::HashMap::new();
    let mut history = Vec::new();
    for (id, row) in &sites.rows {
        // Millionths of a second here, thousandths everywhere else.
        let time = number(row, last) / 1000;
        if time > 0 {
            history.push(json!({ "url": text(row, url), "title": text(row, title), "lastVisitTime": time }));
        }
        urls.insert(*id, text(row, url));
    }
    let (kind, parent, at) = (marks.column("type")?, marks.column("parent")?, marks.column("position")?);
    let (place, name, guid) = (marks.column("fk")?, marks.column("title")?, marks.column("guid")?);
    let children = |id: i64| -> Vec<(i64, Value)> {
        let mut own: Vec<_> = marks.rows.iter().filter(|(_, row)| number(row, parent) == id).collect();
        own.sort_by_key(|(_, row)| number(row, at));
        own.into_iter().filter_map(|(id, row)| match number(row, kind) {
            // "place:" is a search of Firefox and no page.
            1 => Some((*id, json!({ "title": text(row, name), "url": urls.get(&number(row, place)).filter(|url| !url.starts_with("place:"))? }))),
            2 => Some((*id, json!({ "title": text(row, name) }))),
            _ => None,
        }).collect()
    };
    let root = |mark: &str| marks.rows.iter().find(|(_, row)| text(row, guid) == mark).map(|(id, _)| *id);
    let tree: Vec<Value> = ["toolbar_____", "menu________", "unfiled_____", "mobile______"].iter()
        .map(|mark| json!({ "title": "", "children": root(mark).map(|id| below(id, 40, &children)).unwrap_or_default() })).collect();
    Some(json!({ "bookmarks": [{ "children": tree }], "history": history }))
}

/* ---------- Writing ---------- */

#[derive(Clone, Copy)]
pub struct Parts {
    pub bookmarks: bool,
    pub history: bool,
    pub sign_ins: bool,
}

impl Parts {
    pub fn read(value: &Value) -> Self {
        Parts { bookmarks: value["bookmarks"] == true, history: value["history"] == true, sign_ins: value["signins"] == true }
    }
}

/// Adds bookmarks and history. Says how many were added, and how many the browser did not want.
fn add(browser: &Browser, pipe: &mut Pipe, all: &Value, parts: Parts) -> Answer<Value> {
    let (roots, visits) = (signin::roots(&all["bookmarks"]), signin::visits(&all["history"]));
    let (has_marks, has_visits) = (parts.bookmarks && signin::count_bookmarks(&roots) > 0, parts.history && !visits.is_empty());
    if !has_marks && !has_visits {
        return Ok(json!({}));
    }
    with_helper(browser, pipe, |pipe, target| {
        let mut done = json!({});
        if has_marks {
            done["bookmarks"] = pipe.run_in(target, &format!("uosAddBookmarks({roots})"), 120)?;
        }
        if has_visits {
            let mut added = 0;
            // In parts, so that the browser answers in between.
            for part in visits.chunks(500) {
                added += pipe.run_in(target, &format!("uosAddHistory({})", Value::from(part.to_vec())), 120)?.as_u64().unwrap_or(0);
            }
            done["history"] = json!({ "added": added, "all": visits.len() });
        }
        Ok(done)
    })
}

/// Bookmarks and history from one browser here to another one.
pub fn between(from: &str, to: &str, parts: Parts) -> Answer<Value> {
    let (from, to) = (find(from)?, find(to)?);
    if from.id == to.id {
        return Err("Please choose two different browsers".into());
    }
    if !to.speaks {
        return Err(format!("{} does not allow other programs to add anything to it", to.name));
    }
    if to.runs() || from.runs() {
        return Err(OPEN.into());
    }
    let all = read(from)?;
    let mut pipe = to.begin(true)?;
    let done = add(to, &mut pipe, &all, parts)?;
    pipe.end()?;
    Ok(done)
}

/// What an opened file with sign-ins gives a browser. The browser is started once more after it, and
/// only what is still there then counts.
pub fn take_in(mut all: Value, to: &str, parts: Parts) -> Answer<Value> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |time| time.as_secs_f64());
    let (cookies, ended) = signin::cookies(&mut all, now);
    let result = (|| {
        let to = find(to)?;
        let mut pipe = to.begin(true)?;
        let mut done = add(to, &mut pipe, &all, parts)?;
        if parts.sign_ins {
            signin::put(&mut pipe, &cookies)?;
        }
        pipe.end()?;
        if parts.sign_ins {
            done["ended"] = ended.into();
            done["sites"] = check_twice(to, &cookies)?.into();
        }
        done["extensions"] = signin::extensions(&all, all["browser"].as_str().unwrap_or_default()).into();
        Ok(done)
    })();
    cookies.into_iter().for_each(super::pipe::forget);
    super::pipe::forget(all);
    result
}

/// Right after its start a browser can still be reading its files, so an empty answer is asked again.
fn check_twice(browser: &Browser, cookies: &[Value]) -> Answer<Vec<Value>> {
    let kept = |sites: &[Value]| sites.iter().filter_map(|site| site["kept"].as_u64()).sum::<u64>();
    let mut pipe = browser.begin(false)?;
    let mut sites = signin::check(&mut pipe, cookies)?;
    for _ in 0..5 {
        if kept(&sites) as usize >= cookies.len() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        let again = signin::check(&mut pipe, cookies)?;
        if kept(&again) > kept(&sites) {
            sites = again;
        }
    }
    pipe.end()?;
    Ok(sites)
}

/* ---------- Staying signed in ---------- */

/// Some sites end a sign-in when the browser closes. With this file, the start script of Brave tells
/// it to go on with all of it where it stopped.
fn stay_file() -> PathBuf {
    home().join(".config/universal-os/stay-signed-in")
}

pub fn stays() -> bool {
    stay_file().exists()
}

/// Counts from the next start of Brave on. Brave has a setting for a part of it.
pub fn set_stay(on: bool) -> Answer<()> {
    if engine::runs() {
        return Err(OPEN.into());
    }
    engine::go_on_where_it_stopped(on).map_err(why)?;
    if on {
        fs::create_dir_all(home().join(".config/universal-os")).map_err(why)?;
        return traces::replace(&stay_file(), "on\n").map_err(why);
    }
    match fs::remove_file(stay_file()) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(why(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_helper_never_gets_a_right_to_cookies() {
        assert_eq!(manifest()["permissions"], json!(["bookmarks", "history"]));
        assert!(manifest()["host_permissions"].is_null() && !HELPER.contains("chrome.cookies"));
    }

    #[test]
    fn a_browser_is_known_by_its_program() {
        let edge = find("edge").unwrap();
        assert!(edge.is_it("/opt/microsoft/msedge/msedge", "msedge\0") && edge.is_it("/opt/microsoft/msedge/msedge (deleted)", "msedge\0"));
        assert!(!edge.is_it("/opt/microsoft/msedge/msedge", "msedge --type=renderer") && !edge.is_it("/usr/bin/foot", ""));
        assert!(find("opera").is_err());
    }

    #[test]
    fn chrome_and_edge_are_left_alone() {
        let parts = Parts { bookmarks: true, history: true, sign_ins: false };
        for id in ["chrome", "edge", "firefox"] {
            assert!(find(id).unwrap().begin(true).is_err());
            assert!(between("brave", id, parts).unwrap_err().contains("does not allow"));
        }
        assert!(between("brave", "brave", parts).is_err());
        assert!(read(find("edge").unwrap()).unwrap_err().contains("extension"));
    }

    #[test]
    fn the_profile_of_firefox_is_found() {
        let data = std::env::temp_dir().join(format!("uos-firefox-{}", std::process::id()));
        let base = data.join(".mozilla/firefox");
        fs::create_dir_all(base.join("b.release")).unwrap();
        fs::create_dir_all(base.join("a.default")).unwrap();
        fs::write(base.join("b.release/places.sqlite"), "").unwrap();
        fs::write(base.join("profiles.ini"), "[Profile0]\nName=default\nIsRelative=1\nPath=a.default\n\n[InstallABC]\nDefault=b.release\nLocked=1\n").unwrap();
        assert_eq!(firefox_profile(&data), Some(base.join("b.release")));
        fs::write(base.join("profiles.ini"), "[InstallABC]\nDefault=../../..\n").unwrap();
        assert_eq!(firefox_profile(&data), None);
        fs::remove_dir_all(data).unwrap();
        assert!(places(b"no database").is_none());
    }

    /// Closes the window of Brave as the end of a session does.
    fn close_brave() {
        let _ = crate::run::run("pkill", &["--full", "--oldest", "^/opt/brave.com/brave/brave --profile-directory"], 5);
        for _ in 0..40 {
            if !engine::runs() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        panic!("Brave did not end");
    }

    /// Needs a home folder that nobody uses, a display, and the site of the script that starts it. It
    /// writes down which cookies it gets.
    #[test]
    #[ignore = "starts Brave, with the home folder that HOME names"]
    fn sign_ins_reach_a_real_browser() {
        assert!(home().starts_with("/tmp"), "only with a home folder for this");
        let day = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() + 86400.0;
        let cookie = |name: &str, more: Value| {
            let mut one = json!({ "name": name, "value": "made-up-secret", "domain": "site.localhost", "hostOnly": true, "path": "/", "secure": false, "httpOnly": true, "sameSite": "lax", "session": true });
            more.as_object().unwrap().iter().for_each(|(key, value)| one[key] = value.clone());
            one
        };
        let all = json!({ "version": 1, "browser": "edge",
            "cookies": [
                cookie("short", json!({})), cookie("long", json!({ "session": false, "expirationDate": day })), cookie("strict", json!({ "sameSite": "strict" })),
                cookie("ended", json!({ "session": false, "expirationDate": 1000 })),
                cookie("wide", json!({ "domain": ".wide.example", "hostOnly": false, "secure": true, "sameSite": "no_restriction", "session": false, "expirationDate": day })),
                cookie("apart", json!({ "domain": "in.example", "secure": true, "sameSite": "no_restriction", "session": false, "expirationDate": day, "partitionKey": { "topLevelSite": "https://out.example", "hasCrossSiteAncestor": true } })),
            ],
            "bookmarks": [{ "children": [{ "title": "Bar", "children": [{ "title": "Shop", "url": "https://shop.example/" }, { "title": "Folder", "children": [{ "title": "Deep", "url": "https://deep.example/" }] }] }, { "title": "Other", "children": [] }] }],
            "history": [{ "url": "https://seen.example/", "title": "Seen", "lastVisitTime": 1 }],
            "extensions": [{ "id": "a".repeat(32), "name": "Good", "enabled": true }] });
        let file = home().join("edge.uosmove");
        fs::write(&file, signin::tests::close(&all, "a made-up word", signin::ROUNDS)).unwrap();
        assert!(signin::open(&file, "another").is_err());
        // One that the extension itself has closed, if the script brought it.
        if let Ok(own) = std::env::var("UOS_FILE") {
            println!("from the extension: {}", signin::open(Path::new(&own), "a made-up word").unwrap());
        }
        engine::prepare();
        set_stay(true).unwrap();
        let every = Parts { bookmarks: true, history: true, sign_ins: true };
        let done = take_in(signin::open(&file, "a made-up word").unwrap(), "brave", every).unwrap();
        println!("taken in: {done}");
        for turn in 1..=3 {
            find("brave").unwrap().show(Some(&format!("http://site.localhost:8099/turn-{turn}"))).unwrap();
            std::thread::sleep(std::time::Duration::from_secs(8));
            assert!(matches!(find("brave").unwrap().begin(false), Err(reason) if reason == OPEN));
            close_brave();
        }
        // Without it, what lasts only as long as the browser is open is gone.
        set_stay(false).unwrap();
        find("brave").unwrap().show(Some("http://site.localhost:8099/turn-without")).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(8));
        close_brave();
        println!("from Firefox: {:?}", between("firefox", "brave", Parts { sign_ins: false, ..every }));
        println!("once more: {:?}", between("firefox", "brave", Parts { sign_ins: false, ..every }));
        println!("in Brave: {}", read(find("brave").unwrap()).unwrap());
    }
}
