//! Android apps, through Waydroid: a whole Android in a container on the same kernel. It is
//! downloaded when the user wants the first app, starts with the first app that is opened, and
//! stops a minute after the last one is closed.
//!
//! What needs root is asked from bin/universal-os-android. Names, labels and icons come from
//! apps, so nothing in them is trusted.

use crate::android_apk;
use crate::android_facts::{good_package, installed, sizes, Computer, Folder, DATA, WAITING};
use crate::apps::room;
use crate::files::{full_path, home};
use crate::run::{run, Answer};
use crate::socket;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const HELPER: &str = "/run/universal-os-android.sock";
const WAYDROID: &str = "waydroid";
const PLAY: &str = "com.android.vending";
/// The first start on an old computer takes minutes.
const LONGEST_START: Duration = Duration::from_secs(420);
/// How long Android stays after the last window of an app was closed.
const STAYS: Duration = Duration::from_secs(60);

/// F-Droid is a store of free apps. This version is part of our source with its hash, and it
/// keeps itself up to date after that.
const FDROID: &str = "org.fdroid.fdroid";
const FDROID_PLACES: [&str; 2] = ["https://f-droid.org/repo/", "https://f-droid.org/archive/"];
const FDROID_FILE: &str = "org.fdroid.fdroid_2000053.apk";
const FDROID_HASH: &str = "dac55a0d17b1edf7e7286b48cfbd70c7c52fbb32a00af062c68830a437c47959";
const FDROID_SIZE: u64 = 12_774_751;

static NEWS: Mutex<Option<Sender<Value>>> = Mutex::new(None);
static RUNS: AtomicBool = AtomicBool::new(false);
static SETTING_UP: AtomicBool = AtomicBool::new(false);
/// How many requests need Android right now, so it does not stop under them.
static NEEDED: AtomicUsize = AtomicUsize::new(0);

fn tell(value: Value) {
    if let Some(sender) = NEWS.lock().unwrap().as_ref() {
        let _ = sender.send(value);
    }
}

fn helper(ask: &str) -> Answer<Value> {
    socket::ask(HELPER, &json!({ "ask": ask }), |_| ())
}

/* ---------- Android itself ---------- */

pub fn status() -> Answer<Value> {
    let computer = Computer::look();
    let choice = |google: bool| {
        let sizes = sizes(google);
        json!({ "download": sizes.download, "disk": sizes.disk, "problem": computer.no_room(google) })
    };
    let kind = installed();
    Ok(json!({
        "installed": kind.is_some(), "google": kind == Some(true),
        "runs": RUNS.load(Ordering::SeqCst), "busy": SETTING_UP.load(Ordering::SeqCst),
        "problem": computer.problem(), "warning": computer.warning(),
        "free": choice(false), "play": choice(true), "fdroid": FDROID_SIZE,
    }))
}

pub fn setup(google: bool, mut progress: impl FnMut(Value)) -> Answer<Value> {
    if SETTING_UP.swap(true, Ordering::SeqCst) {
        return Err("Android is already being set up".into());
    }
    let result = socket::ask(HELPER, &json!({ "ask": "setup", "google": google }), |step| {
        progress(json!({ "id": "android", "percent": step["percent"] }));
    });
    SETTING_UP.store(false, Ordering::SeqCst);
    tell(json!({ "changed": true }));
    result
}

/// Deletes Android with all its apps.
pub fn delete() -> Answer<Value> {
    helper("remove")?;
    for (file, _) in entries() {
        let _ = fs::remove_file(file);
    }
    tell(json!({ "changed": true }));
    Ok(Value::Null)
}

/* ---------- Starting and stopping ---------- */

/// Keeps Android running as long as it is held.
struct Needed;

impl Needed {
    /// Starts Android, unless it already runs.
    fn start() -> Answer<Self> {
        static STARTS: Mutex<()> = Mutex::new(());
        if installed().is_none() {
            return Err("Android is not set up yet".into());
        }
        NEEDED.fetch_add(1, Ordering::SeqCst);
        let needed = Needed;
        let _one = STARTS.lock().unwrap();
        if !RUNS.load(Ordering::SeqCst) {
            start_android()?;
        }
        Ok(needed)
    }
}

impl Drop for Needed {
    fn drop(&mut self) {
        NEEDED.fetch_sub(1, Ordering::SeqCst);
    }
}

fn start_android() -> Answer<()> {
    tell(json!({ "starting": true }));
    // Something from an earlier desktop could still be there, with a display that is gone.
    helper("stop")?;
    helper("prepare")?;
    start_session()?;
    // A window for each app is a setting that Android can keep in its own data too.
    const WINDOWS: &str = "persist.waydroid.multi_windows";
    if waydroid(&["prop", "get", WINDOWS], 30)?.trim() == "true" {
        return Ok(());
    }
    waydroid(&["prop", "set", WINDOWS, "true"], 30)?;
    stop()?;
    start_session()
}

fn start_session() -> Answer<()> {
    let mut command = Command::new(WAYDROID);
    command
        .args(["session", "start"])
        .env("LC_ALL", "C.UTF-8")
        .env("PYTHONUNBUFFERED", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = command.spawn().map_err(|error| format!("Waydroid did not start: {error}"))?;
    let output = child.stderr.take().ok_or("No output")?;
    let (sender, ready) = channel();
    std::thread::spawn(move || {
        // Reads until the end, because Waydroid writes as long as Android runs.
        for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
            if String::from_utf8_lossy(&line).contains("Android with user 0 is ready") {
                RUNS.store(true, Ordering::SeqCst);
                tell(json!({ "runs": true }));
                let _ = sender.send(());
            }
        }
        let _ = child.wait();
        RUNS.store(false, Ordering::SeqCst);
        tell(json!({ "runs": false }));
    });

    ready.recv_timeout(LONGEST_START).map_err(|reason| {
        let _ = helper("stop");
        match reason {
            RecvTimeoutError::Timeout => "Android took too long to start".into(),
            RecvTimeoutError::Disconnected => "Android did not start. Restart the computer and try again".into(),
        }
    })
}

pub fn stop() -> Answer<Value> {
    helper("stop")?;
    let end = Instant::now() + Duration::from_secs(20);
    while RUNS.load(Ordering::SeqCst) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(Value::Null)
}

/// Waydroid often only writes a note about an error, and ends as if all went well.
fn has_failed(notes: &str) -> bool {
    ["session is stopped", "Failed to ", "ERROR: "].iter().any(|sign| notes.contains(sign))
}

fn waydroid(args: &[&str], seconds: u64) -> Answer<String> {
    let output = Command::new("timeout")
        .args([&seconds.to_string(), WAYDROID])
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("Waydroid did not start: {error}"))?;
    if !output.status.success() || has_failed(&String::from_utf8_lossy(&output.stderr)) {
        return Err("Android did not answer. Try again".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn is_window(app: &str) -> bool {
    app == "Waydroid" || app.starts_with("waydroid.")
}

/// Passes on what happens to Android apps, and stops Android when nobody uses it.
pub fn listen(has_window: impl Fn() -> bool + Send + 'static, mut on_news: impl FnMut(Value)) {
    let (sender, news) = channel();
    *NEWS.lock().unwrap() = Some(sender);
    std::thread::spawn(move || {
        // Left by a desktop that ended without a word.
        if Path::new("/sys/class/net/waydroid0").exists() {
            let _ = helper("stop");
        }
        let (mut used, mut before) = (Instant::now(), list_apps());
        loop {
            std::thread::sleep(Duration::from_secs(3));
            if !RUNS.load(Ordering::SeqCst) {
                used = Instant::now();
                continue;
            }
            // Stores inside Android install and remove apps on their own.
            let now = list_apps();
            if now != before {
                before = now;
                tell(json!({ "changed": true }));
            }
            if NEEDED.load(Ordering::SeqCst) > 0 || has_window() {
                used = Instant::now();
            } else if used.elapsed() > STAYS {
                let _ = stop();
            }
        }
    });
    news.into_iter().for_each(|value| on_news(value));
}

/* ---------- Apps ---------- */

/// Labels come from the app, so nothing in them may confuse the screen.
fn clean(name: &str) -> String {
    let hidden = |letter: &char| {
        letter.is_control() || matches!(letter, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let plain: String = name.chars().filter(|letter| !hidden(letter)).take(60).collect();
    plain.trim().to_owned()
}

/// Waydroid writes "a\nb" with a backslash, like all such files.
fn unescape(text: &str) -> String {
    let mut plain = String::new();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('s') => plain.push(' '),
                Some('n' | 't' | 'r') => plain.push(' '),
                Some(other) => plain.push(other),
                None => {}
            },
            _ => plain.push(letter),
        }
    }
    plain
}

/// The label of an app, or nothing for apps that belong to Android and are not shown.
fn label(entry: &str) -> Option<String> {
    let main = entry.split("\n[").next()?;
    let value = |key: &str| main.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('='));
    if value("NoDisplay") == Some("true") {
        return None;
    }
    Some(clean(&unescape(value("Name")?)))
}

fn icon(package: &str) -> Option<String> {
    let icons = format!("{DATA}/icons");
    Folder::open(&home(), &icons)?;
    let file = home().join(icons).join(format!("{package}.png"));
    let about = file.symlink_metadata().ok()?;
    let mut start = [0; 8];
    if !about.is_file() || about.len() > 2_000_000 || File::open(&file).ok()?.read_exact(&mut start).is_err() {
        return None;
    }
    (start == *b"\x89PNG\r\n\x1a\n").then(|| file.to_str().map(str::to_owned))?
}

/// The files that Waydroid keeps for each app, also while Android is stopped.
fn entries() -> Vec<(PathBuf, String)> {
    let files = fs::read_dir(home().join(".local/share/applications")).into_iter().flatten().flatten();
    files
        .filter_map(|file| {
            let name = file.file_name().into_string().ok()?;
            let package = name.strip_prefix("waydroid.")?.strip_suffix(".desktop")?;
            good_package(package).then(|| (file.path(), package.to_owned()))
        })
        .collect()
}

fn list_apps() -> Vec<Value> {
    if installed().is_none() {
        return Vec::new();
    }
    let mut apps: Vec<Value> = entries()
        .into_iter()
        .filter_map(|(file, package)| {
            let label = label(&fs::read_to_string(file).ok()?)?;
            let name = if label.is_empty() { package.clone() } else { label };
            Some(json!({ "id": format!("android-{package}"), "package": package, "name": name, "icon": icon(&package) }))
        })
        .collect();
    apps.sort_by_key(|app| app["package"].as_str().unwrap_or_default().to_owned());
    apps
}

pub fn list() -> Answer<Value> {
    Ok(list_apps().into())
}

fn find(package: &str) -> Option<Value> {
    list_apps().into_iter().find(|app| app["package"] == package)
}

fn known(package: &str) -> Answer<&str> {
    let there = good_package(package) && find(package).is_some();
    there.then_some(package).ok_or_else(|| "This Android app is not installed".into())
}

pub fn launch(package: &str) -> Answer<Value> {
    known(package)?;
    let _needed = Needed::start()?;
    waydroid(&["app", "launch", package], 60)?;
    Ok(Value::Null)
}

/// Opens the page of an app in Google Play, which is the only place that can install it.
pub fn show_in_play(package: &str) -> Answer<Value> {
    if !good_package(package) {
        return Err("This is not the name of an Android app".into());
    }
    known(PLAY).map_err(|_| "Google Play is not here".to_owned())?;
    let _needed = Needed::start()?;
    waydroid(&["app", "intent", "android.intent.action.VIEW", &format!("market://details?id={package}")], 60)?;
    Ok(Value::Null)
}

/// Waits for Waydroid to write down what Android did.
fn wait_for(done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(15);
    while !done() {
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    true
}

pub fn remove(package: &str) -> Answer<Value> {
    known(package)?;
    let _needed = Needed::start()?;
    let answer = waydroid(&["app", "remove", package], 120);
    if answer.is_err() || !wait_for(|| find(package).is_none()) {
        return Err("Android did not remove this app. It may be a part of Android itself".into());
    }
    tell(json!({ "changed": true }));
    Ok(Value::Null)
}

/// Whether a file can be installed, before anything is downloaded for it.
pub fn look(path: &str) -> Answer<Value> {
    let full = full_path(path)?;
    let about = fs::metadata(&full).map_err(|error| error.to_string())?;
    if !about.is_file() {
        return Err("This is not an Android app, or the file is damaged".into());
    }
    let file = File::open(&full).map_err(|error| error.to_string())?;
    android_apk::check(file, Computer::look().is_wide())?;
    Ok(json!({ "size": about.len() }))
}

pub fn install(path: &str) -> Answer<Value> {
    look(path)?;
    install_file(Path::new(&full_path(path)?))
}

/// Answers with the new app, or with nothing when the app has no window of its own.
fn install_file(file: &Path) -> Answer<Value> {
    static INSTALLS: Mutex<()> = Mutex::new(());
    let _one = INSTALLS.lock().unwrap();
    let size = fs::metadata(file).map_err(|error| error.to_string())?.len();
    if room() < size * 3 + 200_000_000 {
        return Err("There is not enough free space".into());
    }
    let _needed = Needed::start()?;
    let before = list_apps();
    let waiting = put_in_place(file)?;
    let result = helper("install");
    let _ = fs::remove_file(waiting.path("base.apk"));
    result?;
    let new = || list_apps().into_iter().find(|app| !before.contains(app));
    wait_for(|| new().is_some());
    tell(json!({ "changed": true }));
    Ok(new().unwrap_or(Value::Null))
}

/// Copies an app to where Android looks for it. Android can put links into its own data, so
/// they are never followed, and a file that is already there is never written to.
fn put_in_place(file: &Path) -> Answer<Folder> {
    let lost = "Android did not keep a place for the app";
    let data = Folder::open(&home(), DATA).ok_or(lost)?;
    let _ = fs::create_dir(data.path("waydroid_tmp"));
    let folder = Folder::open(&home(), WAITING).ok_or(lost)?;
    let place = folder.path("base.apk");
    let _ = fs::remove_file(&place);
    let mut from = File::open(file).map_err(|error| error.to_string())?;
    let mut to = File::create_new(&place).map_err(|error| error.to_string())?;
    std::io::copy(&mut from, &mut to).and_then(|_| to.flush()).map_err(|error| error.to_string())?;
    Ok(folder)
}

/* ---------- Stores ---------- */

pub fn add_fdroid() -> Answer<Value> {
    if let Some(app) = find(FDROID) {
        return Ok(app);
    }
    let folder = home().join(".cache/universal-os");
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let file = folder.join(FDROID_FILE);
    let result = load_fdroid(&file).and_then(|()| install_file(&file));
    let _ = fs::remove_file(&file);
    result
}

fn load_fdroid(file: &Path) -> Answer<()> {
    let to = file.to_str().ok_or("This name cannot be used")?;
    let most = FDROID_SIZE.to_string();
    let get = |place: &&str| {
        let url = format!("{place}{FDROID_FILE}");
        run("curl", &["--fail", "--silent", "--proto", "=https", "--max-filesize", &most, "--max-time", "900", "--output", to, &url], 910)
    };
    // The old place is for versions that a newer one replaced.
    if !FDROID_PLACES.iter().any(|place| get(place).is_ok()) {
        return Err("F-Droid cannot be downloaded. Check the internet connection and try again".into());
    }
    let sum = run("sha256sum", &["--", to], 60)?;
    if sum.split_whitespace().next() != Some(FDROID_HASH) {
        return Err("What arrived is not the F-Droid that was checked, so it was not installed".into());
    }
    Ok(())
}

/// The number that the user tells Google, so that Google Play accepts this computer.
pub fn number() -> Answer<Value> {
    if installed() != Some(true) {
        return Err("Google Play is not here".into());
    }
    let _needed = Needed::start()?;
    // A new Android gets its number a while after its first start.
    let end = Instant::now() + Duration::from_secs(120);
    loop {
        match helper("number") {
            Err(_) if Instant::now() < end => std::thread::sleep(Duration::from_secs(5)),
            answer => return answer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_read_and_cleaned() {
        let entry = |name: &str| format!("[Desktop Entry]\nType=Application\nName={name}\n\n[Desktop Action app-settings]\nName=App Settings\nNoDisplay=true\n");
        assert_eq!(label(&entry("F-Droid")).unwrap(), "F-Droid");
        assert_eq!(label(&entry("\\sTwo\\nlines\\\\")).unwrap(), "Two lines\\");
        assert_eq!(label(&entry("a\u{202e}b\u{200b}")).unwrap(), "ab");
        assert_eq!(label(&entry(&"x".repeat(500))).unwrap().len(), 60);
        assert_eq!(label("[Desktop Entry]\nName=Settings\nNoDisplay=true\n"), None);
        assert_eq!(label("[Desktop Entry]\n"), None);
    }

    #[test]
    fn notes_about_errors_are_noticed() {
        assert!(has_failed("[10:30:01] WayDroid session is stopped\n"));
        assert!(has_failed("[10:30:01] Failed to access IPlatform service\n"));
        assert!(!has_failed("[10:30:01] Starting\n") && !has_failed(""));
    }

    #[test]
    fn windows_of_android_are_known() {
        for app in ["Waydroid", "waydroid.org.fdroid.fdroid"] {
            assert!(is_window(app), "{app}");
        }
        for app in ["", "org.waydroid", "waydroidx"] {
            assert!(!is_window(app), "{app}");
        }
    }
}
