//! Android apps, through Waydroid: a whole Android in a container on the same kernel. It is
//! downloaded when the user wants the first app, starts with the first app that is opened, and
//! stops a minute after the last one is closed.
//!
//! What needs root is asked from bin/universal-os-android, also by the part of Waydroid that runs
//! as the user (libexec/universal-os/waydroid). Names, labels and icons come from apps, so nothing
//! in them is trusted.

use crate::android_apk;
use crate::android_facts::{good_package, installed, sizes, Computer, ICONS, RUNNING, WAITING, WAITING_FILE};
use crate::apps::room;
use crate::files::{full_path, home};
use crate::handover::check_link;
use crate::run::{run, Answer};
use crate::socket;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, TryLockError};
use std::time::{Duration, Instant};

const HELPER: &str = "/run/universal-os-android.sock";
/// Waydroid with our changes.
const WAYDROID: &str = "/usr/libexec/universal-os/waydroid";
const PLAY: &str = "com.android.vending";
/// The first start on an old computer takes minutes.
const LONGEST_START: Duration = Duration::from_secs(420);
/// How long Android stays after the last window of an app was closed.
const STAYS: Duration = Duration::from_secs(60);
/// How long an app that was opened may take to show its first window.
const LONGEST_OPENING: Duration = Duration::from_secs(120);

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
/// Held while Android starts or stops, so nobody uses one that is about to end.
static CHANGES: Mutex<()> = Mutex::new(());
/// The part of Waydroid that runs as the user. It is there until it has ended completely.
static SESSION: Mutex<Option<Child>> = Mutex::new(None);
/// Until when an app that was opened may still show its first window.
static OPENS: Mutex<Option<Instant>> = Mutex::new(None);

fn tell(value: Value) {
    if let Some(sender) = NEWS.lock().unwrap().as_ref() {
        let _ = sender.send(value);
    }
}

fn helper(ask: &str) -> Answer<Value> {
    socket::ask(HELPER, &json!({ "ask": ask }), |_| ())
}

/// Stops everything in Android where it is, or lets it go on. See rest/.
pub fn rest(sleeps: bool) -> Answer<()> {
    helper(if sleeps { "rest" } else { "wake" }).map(drop)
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
        if installed().is_none() {
            return Err("Android is not set up yet".into());
        }
        NEEDED.fetch_add(1, Ordering::SeqCst);
        let needed = Needed;
        crate::rest::wake("android");
        // Also waits for the end of an Android that is stopping.
        let _one = CHANGES.lock().unwrap();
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
    end_session()?;
    helper("prepare")?;
    start_session()?;
    // A window for each app is a setting that Android can keep in its own data too.
    const WINDOWS: &str = "persist.waydroid.multi_windows";
    if waydroid(&["prop", "get", WINDOWS], 30)?.trim() == "true" {
        return Ok(());
    }
    waydroid(&["prop", "set", WINDOWS, "true"], 30)?;
    end_session()?;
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
    let number = child.id();
    *SESSION.lock().unwrap() = Some(child);
    let (sender, ready) = channel();
    std::thread::spawn(move || {
        // Reads until the end, because Waydroid writes as long as Android runs.
        for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line);
            if line.contains("Android with user 0 is ready") {
                RUNS.store(true, Ordering::SeqCst);
                tell(json!({ "runs": true }));
                let _ = sender.send(Ok(()));
            } else if let Some((_, reason)) = line.split_once("ERROR: ") {
                let _ = sender.send(Err(clean_reason(reason)));
            }
        }
        while has_session(number) {
            std::thread::sleep(Duration::from_millis(50));
        }
    });

    let result = ready.recv_timeout(LONGEST_START).unwrap_or_else(|reason| {
        Err(match reason {
            RecvTimeoutError::Timeout => "Android took too long to start".into(),
            RecvTimeoutError::Disconnected => "Android did not start. Restart the computer and try again".into(),
        })
    });
    if result.is_err() {
        let _ = end_session();
    }
    result
}

/// Whether the session with this number has not ended yet. Whoever sees the end first tells it.
fn has_session(number: u32) -> bool {
    let mut session = SESSION.lock().unwrap();
    if session.as_mut().is_some_and(|child| !matches!(child.try_wait(), Ok(None))) {
        *session = None;
        RUNS.store(false, Ordering::SeqCst);
        tell(json!({ "runs": false }));
    }
    session.as_ref().is_some_and(|child| child.id() == number)
}

/// Stops Android and returns when nothing of it is left, so a new one can start at once.
fn end_session() -> Answer<()> {
    helper("stop")?;
    let Some(number) = SESSION.lock().unwrap().as_ref().map(Child::id) else { return Ok(()) };
    let ends_within = |seconds| {
        let end = Instant::now() + Duration::from_secs(seconds);
        while has_session(number) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
        !has_session(number)
    };
    if !ends_within(20) {
        // It leads a group of its own, and it was not waited for yet, so the number is still its own.
        unsafe { libc::kill(-(number as i32), libc::SIGKILL) };
        if !ends_within(5) {
            return Err("Android did not stop. Restart the computer and try again".into());
        }
    }
    Ok(())
}

/// Stops Android because the user wants that, also in the middle of a start.
pub fn stop() -> Answer<Value> {
    match CHANGES.try_lock() {
        Ok(_one) => {
            // Stores inside Android may have changed icons.
            let _ = helper("icons");
            end_session()?;
        }
        // The start that is under way fails with this, and cleans up after itself.
        Err(TryLockError::WouldBlock) => drop(helper("stop")?),
        Err(TryLockError::Poisoned(error)) => return Err(error.to_string()),
    }
    Ok(Value::Null)
}

/// Stops Android unless it is needed again by now.
fn stop_unused() {
    let Ok(_one) = CHANGES.try_lock() else { return };
    // Whoever needs it from here on waits for the end, and starts a new one.
    if NEEDED.load(Ordering::SeqCst) == 0 {
        crate::rest::wake("android");
        let _ = helper("icons");
        let _ = end_session();
    }
}

/// Waydroid often only writes a note about an error, and ends as if all went well. While Android
/// is not ready for a question, it asks once a second and writes that down too.
fn has_failed(notes: &str) -> bool {
    let mut notes = notes.lines().filter(|line| !line.ends_with("trying again..."));
    notes.any(|line| ["session is stopped", "Failed to ", "ERROR: "].iter().any(|sign| line.contains(sign)))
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
        return Err("Android did not respond. Try again".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn is_window(app: &str) -> bool {
    app == "Waydroid" || app.starts_with("waydroid.")
}

/// Whether somebody uses Android now. An app that was opened counts until its first window shows,
/// which takes long on a slow computer.
fn is_used(needed: bool, window: bool, opens: &mut Option<Instant>, now: Instant) -> bool {
    if window || opens.is_some_and(|end| now >= end) {
        *opens = None;
    }
    needed || window || opens.is_some()
}

/// Passes on what happens to Android apps, and stops Android when nobody uses it.
pub fn listen(has_window: impl Fn() -> bool + Send + 'static, mut on_news: impl FnMut(Value)) {
    let (sender, news) = channel();
    *NEWS.lock().unwrap() = Some(sender);
    std::thread::spawn(move || {
        // Left by a desktop that ended without a word.
        if Path::new(RUNNING).exists() {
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
            if list_apps() != before {
                let _ = helper("icons");
                before = list_apps();
                tell(json!({ "changed": true }));
            }
            let needed = NEEDED.load(Ordering::SeqCst) > 0;
            if is_used(needed, has_window(), &mut OPENS.lock().unwrap(), Instant::now()) {
                used = Instant::now();
            } else if used.elapsed() > STAYS {
                stop_unused();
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

/// The words of a reason come from the helper or from Waydroid, which can put anything into it.
fn clean_reason(reason: &str) -> String {
    reason.chars().filter(|letter| !letter.is_control()).take(200).collect::<String>().trim().to_owned()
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

/// The helper has checked these, and only root can change them.
fn icon(package: &str) -> Option<String> {
    let file = format!("{ICONS}/{package}.png");
    Path::new(&file).is_file().then_some(file)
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

/// Notes that a window is on its way. Called while Android is still held.
fn opens() {
    *OPENS.lock().unwrap() = Some(Instant::now() + LONGEST_OPENING);
}

pub fn launch(package: &str) -> Answer<Value> {
    known(package)?;
    let _needed = Needed::start()?;
    waydroid(&["app", "launch", package], 60)?;
    opens();
    Ok(Value::Null)
}

/// Opens the page of an app in Google Play, which is the only place that can install it.
pub fn show_in_play(package: &str) -> Answer<Value> {
    if !good_package(package) {
        return Err("This is not the name of an Android app".into());
    }
    known(PLAY).map_err(|_| "Google Play is not installed here".to_owned())?;
    let _needed = Needed::start()?;
    waydroid(&["app", "intent", "android.intent.action.VIEW", &format!("market://details?id={package}")], 60)?;
    opens();
    Ok(Value::Null)
}

/// Opens what Android itself says about an app: its rights, its storage and its notices.
pub fn show_rights(package: &str) -> Answer<Value> {
    known(package)?;
    let _needed = Needed::start()?;
    waydroid(&["app", "intent", "android.settings.APPLICATION_DETAILS_SETTINGS", &format!("package:{package}")], 60)?;
    opens();
    Ok(Value::Null)
}

pub fn is_here() -> bool {
    installed().is_some()
}

/// Opens a link in Android, which asks when more than one app takes it. Android has no way to the
/// files of the user, so links are all that it can be given.
pub fn open_link(link: &str) -> Answer<Value> {
    if !check_link(link) {
        return Err("Android cannot open this link".into());
    }
    if !is_here() {
        return Err("Android is not set up on this computer. It is available in the Store".into());
    }
    let _needed = Needed::start()?;
    waydroid(&["app", "intent", "android.intent.action.VIEW", link], 60)?;
    opens();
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
    // It is copied for the helper and again for Android, which unpacks it.
    if room() < size * 4 + 200_000_000 {
        return Err("There is not enough free space".into());
    }
    let _needed = Needed::start()?;
    let before = list_apps();
    let waiting = put_in_place(file)?;
    let result = helper("install");
    let _ = fs::remove_file(waiting);
    let package = result?;
    // An app that is updated was in the list before, so what Android says counts more.
    let installed = || match package.as_str() {
        Some(package) => find(package),
        None => list_apps().into_iter().find(|app| !before.contains(app)),
    };
    wait_for(|| installed().is_some());
    let _ = helper("icons");
    tell(json!({ "changed": true }));
    Ok(installed().unwrap_or(Value::Null))
}

/// Copies an app to where the helper looks for it.
fn put_in_place(file: &Path) -> Answer<PathBuf> {
    let folder = home().join(WAITING);
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let place = folder.join(WAITING_FILE);
    let _ = fs::remove_file(&place);
    let mut from = File::open(file).map_err(|error| error.to_string())?;
    let mut to = File::create_new(&place).map_err(|error| error.to_string())?;
    std::io::copy(&mut from, &mut to).and_then(|_| to.flush()).map_err(|error| error.to_string())?;
    Ok(place)
}

/* ---------- Stores ---------- */

pub fn add_fdroid() -> Answer<Value> {
    if let Some(app) = find(FDROID) {
        return Ok(app);
    }
    let folder = home().join(WAITING);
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
        return Err("The downloaded file is not the verified F-Droid, so it was not installed".into());
    }
    Ok(())
}

/// The number that the user tells Google, so that Google Play accepts this computer.
pub fn number() -> Answer<Value> {
    if installed() != Some(true) {
        return Err("Google Play is not installed here".into());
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
        assert!(!has_failed("[10:30:01] Failed to get service waydroidplatform, trying again...\n"));
    }

    #[test]
    fn an_opened_app_gets_time_for_its_first_window() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut opens = Some(at(120));
        assert!(is_used(false, false, &mut opens, at(119)));
        assert!(!is_used(false, false, &mut opens, at(120)) && opens.is_none());
        // After the first window only windows count.
        opens = Some(at(120));
        assert!(is_used(false, true, &mut opens, at(5)));
        assert!(!is_used(false, false, &mut opens, at(6)));
        assert!(is_used(true, false, &mut opens, at(500)));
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
