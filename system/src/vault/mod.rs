//! Folders with a password. A locked folder is really encrypted: without its password or its
//! recovery key nobody can read it, on this computer or on another one. cipher.rs talks to the
//! program that encrypts, convert.rs turns a folder into a locked one and back, and here is what
//! the page asks and what Files has to know.
//!
//! What stays true whatever happens:
//! - A closed folder cannot be written, so no app can put a plain file into it by mistake.
//! - Files that leave an open folder by themselves (Trash, copies of the whole folder) stay in it.
//! - A password is never kept after a folder is open, and it is in no message, log or argument.

pub mod cipher;
mod convert;
pub mod hide;
pub mod twin;

pub use convert::is_locked;

use crate::files::{self, home, why};
use crate::recovery_key::{looks_like_one, Key};
use crate::run::Answer;
use crate::{app_lock, drawing, notices, owner, pictures, recent, search, text};
use cipher::{all_open, is_open, Fail, How, BUSY};
pub use convert::{id_of, keep, set_mode, ABOUT_INSIDE};
use convert::{parts, Found, Ground, Keys};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const CLOSED: &str = "This folder is locked. First unlock it with its password";
pub const WRONG_PASSWORD: &str = "This is not the password of this folder";
pub const WRONG_KEY: &str = "This is not the recovery key of this folder";
const SHORTEST: usize = 8;
const LONGEST: usize = 128;
/// Folders that apps write to by themselves all the time.
const OF_THE_SYSTEM: [&str; 6] = ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"];

type Tell = Box<dyn Fn(Value) + Send + Sync>;
static TELL: OnceLock<Tell> = OnceLock::new();

pub fn tell(value: Value) {
    if let Some(tell) = TELL.get() {
        tell(value);
    }
}

fn ground() -> Ground {
    let run = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    Ground { jobs: home().join(".local/share/universal-os/locked-folders"), views: run.join("universal-os-locked") }
}

/* ---------- When a folder closes by itself ---------- */

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stay {
    /// Until the screen locks or the computer sleeps.
    Lock,
    /// That, or when nobody used it for so many minutes.
    Minutes(u64),
    /// Until somebody closes it, or the session ends.
    Close,
}

impl Stay {
    fn read(value: &Value) -> Self {
        match value {
            Value::Number(minutes) => Stay::Minutes(minutes.as_u64().unwrap_or(15).clamp(1, 1440)),
            Value::String(word) if word == "close" => Stay::Close,
            _ => Stay::Lock,
        }
    }

    fn view(self) -> Value {
        match self {
            Stay::Lock => "lock".into(),
            Stay::Minutes(minutes) => minutes.into(),
            Stay::Close => "close".into(),
        }
    }
}

/* ---------- The locked folders that we know ---------- */

/// { "Documents/Secret": "lock" }: how long each one stays open. The folders themselves say
/// whether they are locked, so nothing is lost with this list but the choice.
static KNOWN: Mutex<()> = Mutex::new(());

fn list_file() -> PathBuf {
    home().join(".config/universal-os/locked-folders.json")
}

fn known() -> Value {
    let list = std::fs::read(list_file()).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok());
    list.filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn change_known(change: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let _one = KNOWN.lock().unwrap();
    let mut list = known();
    let before = list.clone();
    change(list.as_object_mut().expect("it was checked"));
    if list != before {
        if let Err(reason) = keep(&list_file(), &list.to_string()) {
            eprintln!("The list of locked folders was not kept: {reason}");
        }
    }
}

/// How the list calls a folder: from the home folder on.
fn short(full: &Path) -> Option<String> {
    let home = home().canonicalize().ok()?;
    full.strip_prefix(home).ok()?.to_str().filter(|path| !path.is_empty()).map(str::to_owned)
}

fn stay_of(full: &Path) -> Stay {
    short(full).map_or(Stay::Lock, |path| Stay::read(&known()[path]))
}

fn remember(full: &Path, stay: Stay) {
    if let Some(path) = short(full) {
        change_known(|list| drop(list.insert(path, stay.view())));
    }
}

/* ---------- The work that is running ---------- */

struct Work {
    folder: PathBuf,
    kind: &'static str,
    part: f64,
}

static WORK: Mutex<Option<Work>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);

struct Turn;

impl Turn {
    fn begin(folder: &Path, kind: &'static str) -> Answer<Self> {
        let mut work = WORK.lock().unwrap();
        if work.is_some() {
            return Err("Another folder is currently being locked or unlocked".into());
        }
        *work = Some(Work { folder: folder.into(), kind, part: 0.0 });
        STOP.store(false, Ordering::Relaxed);
        Ok(Turn)
    }

    /// The page hears about every hundredth, not about every megabyte.
    fn progress(&self, part: f64) {
        let mut work = WORK.lock().unwrap();
        let Some(work) = work.as_mut().filter(|work| part >= work.part + 0.01 || part >= 1.0 && work.part < 1.0) else { return };
        work.part = part;
        tell(json!({ "work": view_work(work) }));
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        *WORK.lock().unwrap() = None;
        tell(json!({ "work": null, "changed": true }));
    }
}

fn view_work(work: &Work) -> Value {
    json!({ "path": files::page_path(&work.folder), "kind": work.kind, "part": work.part })
}

/// Whether this place is in the folder that is being worked on, or around it.
fn is_worked_on(full: &Path) -> bool {
    WORK.lock().unwrap().as_ref().is_some_and(|work| work.folder.starts_with(full) || full.starts_with(&work.folder))
}

const WORKED_ON: &str = "A folder with a password is being prepared here. Wait until this is finished";

/* ---------- Wrong passwords ---------- */

#[derive(Default)]
struct Guesses {
    wrong: u32,
    last: Option<Instant>,
    is_trying: bool,
}

static GUESSES: Mutex<Option<HashMap<PathBuf, Guesses>>> = Mutex::new(None);

/// Seconds to wait after so many wrong passwords in a row, the same as for the screen.
fn wait_after(wrong: u32) -> u64 {
    match wrong {
        0..=2 => 0,
        3 => 5,
        4 => 15,
        5 => 30,
        _ => 60,
    }
}

fn wait_for(guesses: &Guesses, now: Instant) -> u64 {
    let passed = guesses.last.map_or(f64::MAX, |last| now.saturating_duration_since(last).as_secs_f64());
    (wait_after(guesses.wrong) as f64 - passed).max(0.0).ceil() as u64
}

/// Tries a password. One try at a time, and slower after each wrong one.
pub fn attempt<T>(folder: &Path, is_key: bool, work: impl FnOnce() -> Result<T, Fail>) -> Answer<T> {
    let with = |change: &mut dyn FnMut(&mut Guesses) -> Answer<()>| {
        change(GUESSES.lock().unwrap().get_or_insert_with(HashMap::new).entry(folder.into()).or_default())
    };
    with(&mut |guesses| match wait_for(guesses, Instant::now()) {
        _ if guesses.is_trying => Err("The last attempt has not ended yet".into()),
        0 => {
            guesses.is_trying = true;
            Ok(())
        }
        wait => Err(format!("Wait {wait} seconds before you try again")),
    })?;
    let result = work();
    with(&mut |guesses| {
        guesses.is_trying = false;
        match &result {
            Err(Fail::Password) => (guesses.wrong, guesses.last) = (guesses.wrong + 1, Some(Instant::now())),
            Err(Fail::Other(_)) => {}
            Ok(_) => guesses.wrong = 0,
        }
        Ok(())
    })?;
    result.map_err(|fail| match fail {
        Fail::Password => if is_key { WRONG_KEY } else { WRONG_PASSWORD }.into(),
        Fail::Other(reason) => reason,
    })
}

/// What opens a folder: { password } or { key }.
pub struct Secret {
    pub text: String,
    pub is_key: bool,
}

impl Secret {
    pub fn read(about: &Value) -> Answer<Self> {
        if let Some(key) = about["key"].as_str() {
            return Ok(Secret { text: Key::read(key)?.passphrase().to_owned(), is_key: true });
        }
        let text = about["password"].as_str().filter(|text| !text.is_empty()).ok_or("Type the password")?;
        // It goes to the program as one line.
        if text.len() > 4096 || text.contains(['\n', '\r', '\0']) {
            return Err(WRONG_PASSWORD.into());
        }
        Ok(Secret { text: text.to_owned(), is_key: false })
    }
}

/// The rules for a new password. The page explains them while somebody types.
pub fn check_new(password: &str) -> Answer<&str> {
    let letters = password.chars().count();
    if letters < SHORTEST {
        return Err(format!("The password needs at least {SHORTEST} letters"));
    }
    if letters > LONGEST || password.chars().any(char::is_control) {
        return Err("This password cannot be used".into());
    }
    if looks_like_one(password) {
        return Err("This looks like a recovery key. Choose another password".into());
    }
    Ok(password)
}

/* ---------- What the page asks ---------- */

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let path = args.first().and_then(Value::as_str).unwrap_or_default();
    let about = args.get(1).unwrap_or(&Value::Null);
    match name {
        "vault.list" => Ok(list()),
        "vault.look" => look(path),
        // Opens nothing until a folder is locked with it.
        "vault.key" => Ok(Key::new()?.shown().into()),
        "vault.lock" => lock(path, about),
        "vault.stop" => {
            STOP.store(true, Ordering::Relaxed);
            Ok(Value::Null)
        }
        "vault.open" => open(path, about),
        "vault.close" => close_asked(path, about == true),
        "vault.stay" => {
            let full = locked_folder(path)?;
            remember(&full, Stay::read(about));
            tell(json!({ "changed": true }));
            Ok(Value::Null)
        }
        "vault.password" => new_password(path, about),
        "vault.newKey" => new_key(path, about),
        "vault.free" => free(path, about),
        "vault.hide" => hide::set(path, about == true),
        "vault.hidden" => hide::list(),
        "vault.earlier" => Ok(has_earlier(Path::new("/home/.versions")).into()),
        // Without a password for the computer the page covers the screen by itself.
        "vault.covered" => {
            screen_locked();
            Ok(Value::Null)
        }
        _ => Err(format!("Unknown request: {name}")),
    }
}

fn list() -> Value {
    let trash = home().join(".local/share/Trash");
    let known = known();
    let folders: Vec<Value> = known.as_object().into_iter().flatten()
        .filter_map(|(path, stay)| {
            let full = home().join(path).canonicalize().ok()?;
            let state = state(&full).filter(|_| !full.starts_with(&trash))?;
            Some(json!({ "path": files::page_path(&full)?, "name": files::name_of(&full), "state": state, "stay": Stay::read(stay).view() }))
        })
        .collect();
    let work = WORK.lock().unwrap().as_ref().map(view_work);
    json!({ "here": cipher::is_here(), "folders": folders, "work": work, "news": std::mem::take(&mut *NEWS.lock().unwrap()) })
}

/// What happened while the computer started. The page shows it as soon as it asks for the list.
static NEWS: Mutex<Vec<Value>> = Mutex::new(Vec::new());

/// A folder on the disk of the system that may get a password.
fn may_lock(path: &str) -> Answer<PathBuf> {
    let full = files::folder_at_home(path)?;
    let short = short(&full).ok_or("Your whole home folder cannot have a password here. The disk itself can be encrypted during the installation of the system")?;
    if OF_THE_SYSTEM.contains(&short.as_str()) {
        return Err(format!("Apps save files in “{short}” all the time, so it stays open. Create a folder in it and lock that one"));
    }
    if short.split('/').any(|part| part.starts_with('.')) {
        return Err("This folder belongs to the system".into());
    }
    if state(&full).is_some() {
        return Err("This folder already has a password".into());
    }
    if around(&full).is_some() {
        return Err("This folder is in a locked folder, so it is already encrypted".into());
    }
    if is_worked_on(&full) {
        return Err(WORKED_ON.into());
    }
    Ok(full)
}

/// What the page can say before it asks for a password.
/// Whether earlier versions of the files are kept on this computer, each in a folder with its time
/// as the name. What was readable in them stays readable, whatever gets a password later.
fn has_earlier(versions: &Path) -> bool {
    let is_time = |name: &str| !name.is_empty() && name.bytes().all(|letter| letter.is_ascii_digit());
    std::fs::read_dir(versions).into_iter().flatten().flatten().any(|entry| entry.file_name().to_str().is_some_and(is_time))
}

fn look(path: &str) -> Answer<Value> {
    let full = may_lock(path)?;
    let size = twin::measure(&full)?;
    Ok(json!({ "files": size.files, "bytes": size.bytes, "room": twin::room(&full) }))
}

fn lock(path: &str, about: &Value) -> Answer<Value> {
    let full = may_lock(path)?;
    let password = check_new(about["password"].as_str().unwrap_or_default())?;
    let recovery = Key::read(about["key"].as_str().unwrap_or_default())?;
    let turn = Turn::begin(&full, "lock")?;
    let keys = Keys { password, recovery: recovery.passphrase() };
    // What the system keeps about its files elsewhere goes into it before.
    let outside = [pictures::take_into(&full)?, text::take_into(&full)?, drawing::take_into(&full)?].concat();
    let result = convert::lock(&ground(), &full, &keys, &STOP, &|part| turn.progress(part));
    if is_locked(&full) {
        remember(&full, Stay::read(&about["stay"]));
        recent::forget_below(&full);
        for place in outside {
            let _ = std::fs::remove_file(&place).or_else(|_| std::fs::remove_dir_all(&place));
        }
    }
    result.map_err(said).map(|()| Value::Null)
}

fn said(fail: Fail) -> String {
    match fail {
        Fail::Password => WRONG_PASSWORD.into(),
        Fail::Other(reason) => reason,
    }
}

/// A folder with a password that is closed.
fn locked_folder(path: &str) -> Answer<PathBuf> {
    let full = files::existing(path)?;
    if is_worked_on(&full) {
        return Err(WORKED_ON.into());
    }
    if is_open(&full) || is_locked(&full) { Ok(full) } else { Err("This folder has no password".into()) }
}

fn closed_folder(path: &str) -> Answer<PathBuf> {
    let full = locked_folder(path)?;
    if is_open(&full) {
        close(&full, false)?;
    }
    if is_locked(&full) { Ok(full) } else { Err("This folder has no password".into()) }
}

/// The folders under the open views. A tag or an icon is put on both, so a closed one shows it.
static UNDER: Mutex<Vec<(PathBuf, File)>> = Mutex::new(Vec::new());

fn open(path: &str, about: &Value) -> Answer<Value> {
    let full = locked_folder(path)?;
    if is_open(&full) {
        return Ok(Value::Null);
    }
    let secret = Secret::read(about)?;
    let stay = if about["stay"].is_null() { stay_of(&full) } else { Stay::read(&about["stay"]) };
    attempt(&full, secret.is_key, || mount(&full, &secret, stay))?;
    remember(&full, stay);
    watch();
    tell(json!({ "changed": true, "opened": path }));
    Ok(Value::Null)
}

/// The way to a folder that has its view above it. "/." is the folder, and not the link to it.
fn below(under: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}/.", under.as_raw_fd()))
}

fn mount(full: &Path, secret: &Secret, stay: Stay) -> Result<(), Fail> {
    let parts = parts(full);
    let config = if secret.is_key { &parts.recovery } else { &parts.config };
    let under = File::open(full).map_err(why)?;
    // Only a folder that may be written can have something mounted over it.
    set_mode(full, 0o700)?;
    let how = How { read_only: false, minutes: if let Stay::Minutes(minutes) = stay { Some(minutes) } else { None } };
    let view = cipher::mount(&parts.files, config, full, &secret.text, how);
    let closed = std::os::unix::fs::PermissionsExt::from_mode(0o500);
    let _ = under.set_permissions(closed);
    view?.leave();
    let _ = twin::copy_marks(&below(&under), full);
    let mut all = UNDER.lock().unwrap();
    all.retain(|(place, _)| place != full);
    all.push((full.into(), under));
    Ok(())
}

/// Closes a folder, and the ones that are open in it. Files of other apps are never cut off.
fn close(full: &Path, anyway: bool) -> Answer<()> {
    let mut all = all_open();
    all.retain(|open| open.starts_with(full));
    all.sort_by_key(|open| std::cmp::Reverse(open.components().count()));
    for open in all {
        search::stop_below(&open);
        cipher::unmount(&open, anyway).map_err(|reason| {
            let name = open.file_name().unwrap_or_default().to_string_lossy();
            if reason == BUSY { format!("{} is still using files in “{name}”", twin::list_of(&twin::users(&open))) } else { reason }
        })?;
        closed(&open);
    }
    Ok(())
}

/// What is left to do after a folder has closed, by us or by itself.
fn closed(full: &Path) {
    UNDER.lock().unwrap().retain(|(place, _)| place != full);
    recent::forget_below(full);
}

/// For the page: an app that still uses the folder is no mistake, but a question.
fn close_asked(path: &str, anyway: bool) -> Answer<Value> {
    let full = locked_folder(path)?;
    let result = close(&full, anyway);
    tell(json!({ "changed": true }));
    match result {
        Err(reason) if reason.contains(" is still using files in ") => Ok(json!({ "busy": reason })),
        result => result.map(|()| Value::Null),
    }
}

/// { password or key, new }: with the recovery key it also helps when the password is forgotten.
fn new_password(path: &str, about: &Value) -> Answer<Value> {
    let (secret, new) = (Secret::read(about)?, check_new(about["new"].as_str().unwrap_or_default())?);
    let full = closed_folder(path)?;
    let parts = parts(&full);
    let from = if secret.is_key { &parts.recovery } else { &parts.config };
    attempt(&full, secret.is_key, || cipher::rewrap(&parts.files, from, &secret.text, &parts.config, new))?;
    Ok(Value::Null)
}

/// { password, new }: another recovery key, which the page has shown already. The old one opens
/// nothing any more.
fn new_key(path: &str, about: &Value) -> Answer<Value> {
    let (secret, new) = (Secret::read(about)?, Key::read(about["new"].as_str().unwrap_or_default())?);
    let full = closed_folder(path)?;
    let parts = parts(&full);
    let from = if secret.is_key { &parts.recovery } else { &parts.config };
    attempt(&full, secret.is_key, || cipher::rewrap(&parts.files, from, &secret.text, &parts.recovery, new.passphrase()))?;
    Ok(Value::Null)
}

fn free(path: &str, about: &Value) -> Answer<Value> {
    let secret = Secret::read(about)?;
    let full = closed_folder(path)?;
    if short(&full).is_none() {
        return Err("This is only possible on the disk of the system".into());
    }
    let turn = Turn::begin(&full, "free")?;
    let result = attempt(&full, secret.is_key, || {
        convert::free_again(&ground(), &full, &secret.text, secret.is_key, &STOP, &|part| turn.progress(part))
    });
    if !is_locked(&full) {
        change_known(|list| drop(short(&full).and_then(|path| list.remove(&path))));
    }
    result.map(|()| Value::Null)
}

/* ---------- The data of an app with a password, for app_lock.rs ---------- */

/// These folders are not in the list of the user, and they close with their app.
fn is_app_data(full: &Path) -> bool {
    home().canonicalize().is_ok_and(|home| full.starts_with(home.join(".var/app")))
}

pub fn lock_data(full: &Path, password: &str, recovery: &str) -> Answer<()> {
    let turn = Turn::begin(full, "lock")?;
    convert::lock(&ground(), full, &Keys { password, recovery }, &STOP, &|part| turn.progress(part)).map_err(said)
}

pub fn open_data(full: &Path, password: &str) -> Answer<()> {
    if is_open(full) {
        return Ok(());
    }
    mount(full, &Secret { text: password.into(), is_key: false }, Stay::Close).map_err(said)?;
    watch();
    Ok(())
}

pub fn close_data(full: &Path) -> Answer<()> {
    close(full, false)
}

pub fn free_data(full: &Path, password: &str) -> Answer<()> {
    free_data_as(full, password, false)
}

/// For the day when the files of app_lock.rs are lost.
#[cfg(test)]
pub fn free_data_with_key(full: &Path, key: &str) -> Answer<()> {
    free_data_as(full, key, true)
}

fn free_data_as(full: &Path, password: &str, is_key: bool) -> Answer<()> {
    close(full, false)?;
    let turn = Turn::begin(full, "free")?;
    convert::free_again(&ground(), full, password, is_key, &STOP, &|part| turn.progress(part)).map_err(said)
}

pub fn new_data_key(full: &Path, password: &str, new: &str) -> Answer<()> {
    let parts = parts(full);
    cipher::rewrap(&parts.files, &parts.config, password, &parts.recovery, new).map_err(said)
}

/* ---------- What Files asks ---------- */

/// "locked" or "open" for a folder with a password, and nothing for any other one.
pub fn state(full: &Path) -> Option<&'static str> {
    if is_locked(full) {
        return Some("locked");
    }
    // Nothing is looked up while no folder is open, so a long list stays fast.
    (MAYBE_OPEN.load(Ordering::Relaxed) && is_open(full)).then_some("open")
}

/// Whether a path of the page leads into a folder that is locked now. What is in it cannot be found,
/// but it is not gone.
pub fn is_closed_around(path: &str) -> bool {
    let around = Path::new(path).ancestors().skip(1).filter_map(Path::to_str).find_map(|above| files::existing(above).ok());
    around.is_some_and(|folder| is_locked(&folder))
}

/// The open folder with a password in which something lies.
pub fn around(full: &Path) -> Option<PathBuf> {
    all_open().into_iter().filter(|open| full != open && full.starts_with(open)).max_by_key(|open| open.components().count())
}

/// Closes what is open in a place before it goes away as a whole.
pub fn close_below(full: &Path) -> Answer<()> {
    if is_worked_on(full) {
        return Err(WORKED_ON.into());
    }
    let is_there = all_open().iter().any(|open| open.starts_with(full));
    if is_there {
        close(full, false)?;
        tell(json!({ "changed": true }));
    }
    Ok(())
}

/// An item on its way to another place. A closed folder may not be written, and without that it
/// could not move, so it gets the right for as long as it takes.
pub struct Moving {
    from: PathBuf,
    is_locked: bool,
}

pub fn before_move(from: &Path) -> Answer<Moving> {
    close_below(from)?;
    let is_locked = is_locked(from) && from.symlink_metadata().is_ok_and(|about| about.is_dir());
    if is_locked {
        set_mode(from, 0o700)?;
    }
    Ok(Moving { from: from.into(), is_locked })
}

impl Moving {
    pub fn arrived(self, to: &Path) {
        if self.is_locked {
            let _ = set_mode(to, 0o500);
        }
        let (Some(old), Some(new)) = (gone_from(&self.from), short(to)) else { return };
        change_known(|list| {
            let moved: Vec<String> = list.keys().filter(|path| Path::new(path).starts_with(&old)).cloned().collect();
            for path in moved {
                let rest = Path::new(&path).strip_prefix(&old).unwrap_or(Path::new("")).to_string_lossy().into_owned();
                let stay = list.remove(&path).unwrap_or_default();
                list.insert(if rest.is_empty() { new.clone() } else { format!("{new}/{rest}") }, stay);
            }
        });
    }
}

/// The short name of a place that is not there any more.
fn gone_from(full: &Path) -> Option<String> {
    let folder = full.parent()?.canonicalize().ok()?;
    short(&folder.join(full.file_name()?))
}

impl Drop for Moving {
    fn drop(&mut self) {
        // It did not move.
        if self.is_locked && is_locked(&self.from) {
            let _ = set_mode(&self.from, 0o500);
        }
    }
}

/// Changes a mark on a folder, such as its tag, also when it is closed or has its view above it.
pub fn dress(full: &Path, change: impl FnOnce() -> Answer<Value>) -> Answer<Value> {
    if is_locked(full) {
        set_mode(full, 0o700)?;
        let result = change();
        set_mode(full, 0o500)?;
        return result;
    }
    let result = change()?;
    if let Some((_, under)) = UNDER.lock().unwrap().iter().find(|(place, _)| place == full) {
        let below = below(under);
        let _ = set_mode(&below, 0o700);
        let _ = twin::copy_marks(full, &below);
        let _ = set_mode(&below, 0o500);
    }
    Ok(result)
}

/* ---------- Closing by themselves ---------- */

/// The folders of this home that are open, with those of apps.
pub fn open_here() -> Vec<PathBuf> {
    all_open().into_iter().filter(|open| short(open).is_some()).collect()
}

/// The folders that close with the screen. The kernel also knows the ones of other people, and the
/// view of a folder that is being prepared. Only what is in this home folder counts.
fn leaving() -> Vec<PathBuf> {
    all_open().into_iter().filter(|open| short(open).is_some() && !is_app_data(open) && stay_of(open) != Stay::Close).collect()
}

/// Closes what may be closed, before the computer sleeps too. Returns what an app still uses.
pub fn close_for_lock() -> Vec<PathBuf> {
    app_lock::close_all();
    let mut busy = leaving();
    let before = busy.len();
    busy.retain(|open| close(open, false).is_err());
    if busy.len() < before {
        tell(json!({ "changed": true }));
    }
    busy
}

/// The screen is locked. A folder that an app still writes to stays open behind the lock, because
/// closing it could lose what is not saved yet. It is tried again until somebody comes back.
pub fn screen_locked() {
    app_lock::close_all();
    if leaving().is_empty() {
        return;
    }
    std::thread::spawn(|| {
        let mut busy = close_for_lock();
        while !busy.is_empty() {
            std::thread::sleep(Duration::from_secs(20));
            if !owner::is_locked() {
                break;
            }
            busy = close_for_lock();
        }
        for open in busy {
            let name = open.file_name().unwrap_or_default().to_string_lossy().into_owned();
            notices::say(&format!("“{name}” was not locked"), &format!("{} still uses files in it, so it was not locked.", twin::list_of(&twin::users(&open))));
        }
    });
}

static WATCHED: Mutex<bool> = Mutex::new(false);
static MAYBE_OPEN: AtomicBool = AtomicBool::new(true);

/// Follows the open folders, and ends with the last one.
fn watch() {
    let mut is_watched = WATCHED.lock().unwrap();
    MAYBE_OPEN.store(true, Ordering::Relaxed);
    if std::mem::replace(&mut *is_watched, true) {
        return;
    }
    std::thread::spawn(|| {
        let Ok(mut mounts) = File::open("/proc/self/mountinfo") else { return };
        let mut before = all_open();
        loop {
            {
                let mut is_watched = WATCHED.lock().unwrap();
                let now = all_open();
                let gone: Vec<&PathBuf> = before.iter().filter(|open| !now.contains(open)).collect();
                if !gone.is_empty() {
                    gone.into_iter().for_each(|open| closed(open));
                    tell(json!({ "changed": true }));
                }
                if now.is_empty() {
                    *is_watched = false;
                    MAYBE_OPEN.store(false, Ordering::Relaxed);
                    return;
                }
                before = now;
            }
            cipher::wait_for_change(&mut mounts);
            // The kernel says that something is new until the list was read to its end.
            let _ = std::io::Seek::rewind(&mut mounts).and_then(|()| std::io::copy(&mut mounts, &mut std::io::sink()));
        }
    });
}

/// Ends what a crash interrupted, and closes what the last session left open.
pub fn prepare(news: impl Fn(Value) + Send + Sync + 'static) {
    let _ = TELL.set(Box::new(news));
    // The page can ask before this is done, and before it can show a message.
    let say = |title: &str, text: &str| NEWS.lock().unwrap().push(json!({ "title": title, "text": text }));
    for found in convert::resume(&ground()) {
        let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match found {
            Found::AsBefore(folder) => {
                say(&format!("“{}” was not changed", name(&folder)), "The computer turned off while its password was being set or removed. No file was changed. You can try again.");
            }
            Found::Finished(_) => {}
            Found::Both(folder, old) => {
                let text = format!("The computer turned off while its password was being changed. The previous files are in “{}”. Compare both before you delete one.", name(&old));
                say(&format!("Two copies of “{}”", name(&folder)), &text);
            }
        }
    }
    for open in all_open() {
        // What an app still uses goes on.
        let _ = close(&open, false);
    }
    for path in known().as_object().into_iter().flatten().map(|(path, _)| home().join(path)) {
        if is_locked(&path) {
            let _ = set_mode(&path, 0o500);
        }
    }
    for app in std::fs::read_dir(home().join(".var/app")).into_iter().flatten().flatten() {
        if is_locked(&app.path()) {
            let _ = set_mode(&app.path(), 0o500);
        }
    }
    tell(json!({ "changed": true }));
    watch();
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::files::{copy, duplicate, empty_trash, make_folder, put_back, read_text, rename, throw_away};
    use crate::tags;
    use crate::text;

    /// Everything that the page and Files do with a locked folder. The test in files.rs calls it,
    /// because there is only one home folder for all tests.
    pub fn the_whole_way(home: &Path) {
        if cipher::tests::is_missing() {
            return;
        }
        const PASSWORD: &str = "open سمسم please";
        std::fs::create_dir_all(home.join("Documents/Secret/deep")).unwrap();
        std::fs::write(home.join("Documents/Secret/plan.txt"), "the plan").unwrap();
        let ask = |name: &str, path: &str, about: Value| call(&format!("vault.{name}"), &[path.into(), about]);
        let look = |folder: &str, name: &str| {
            let items = files::list(folder, false).unwrap();
            items.as_array().unwrap().iter().find(|item| item["name"] == name).cloned().unwrap()
        };
        let mode = |path: &str| std::os::unix::fs::MetadataExt::mode(&home.join(path).metadata().unwrap()) & 0o777;
        let known = |path: &str| list()["folders"].as_array().unwrap().iter().find(|folder| folder["path"] == path).cloned();

        for bad in ["", "Documents", "Documents/Secret/plan.txt", "../x", "Nothing"] {
            assert!(ask("look", bad, Value::Null).is_err(), "{bad}");
        }
        assert_eq!(ask("look", "Documents/Secret", Value::Null).unwrap()["files"], 1);
        let key = ask("key", "", Value::Null).unwrap();
        // Text that is not saved, and a picture that was changed.
        let unsaved = json!({ "id": 78, "path": "Documents/Secret/plan.txt", "text": "a better plan" });
        text::keep(78, &unsaved).unwrap();
        let picture = |text: &str| files::base64(format!("\u{89}PNG\r\n\u{1a}\n{text}").chars().map(|letter| letter as u8).collect::<Vec<_>>().as_slice());
        std::fs::write(home.join("Documents/Secret/cat.png"), "the first cat").unwrap();
        pictures::call("pictures.save", &["Documents/Secret/cat.png".into(), picture("cat").into()]).unwrap();
        let is_kept_outside = || text::kept().unwrap().as_array().unwrap().iter().any(|text| text["id"] == 78);
        assert!(is_kept_outside());
        assert!(ask("lock", "Documents/Secret", json!({ "password": "short", "key": key })).is_err());
        assert!(ask("lock", "Documents/Secret", json!({ "password": PASSWORD, "key": "BCDEF" })).is_err());
        ask("lock", "Documents/Secret", json!({ "password": PASSWORD, "key": key, "stay": 5 })).unwrap();
        assert_eq!(look("Documents", "Secret")["lock"], "locked");
        assert_eq!(files::list("Documents/Secret", true), Err(CLOSED.into()));
        // It went into the folder, and nothing new is kept outside while the folder is locked.
        assert!(!is_kept_outside() && text::keep(78, &unsaved) == Err(CLOSED.into()) && !is_kept_outside());
        assert_eq!(text::save("Documents/Secret/plan.txt", "x", ""), Err(CLOSED.into()));
        assert!(drawing::call("drawing.keep", &[5.into(), json!({ "path": "Documents/Secret/cat.png", "layers": [{ "file": "1-1.png" }] })]) == Err(CLOSED.into()));
        assert!(search::tests::paths("Documents", json!({ "words": ["plan"], "hidden": true })).is_empty(), "a closed folder is not searched");
        assert_eq!(search::start(1, &json!({ "in": "Documents/Secret", "words": ["plan"], "by": "all" }), &|_| ()), Err(CLOSED.into()));
        assert_eq!(known("Documents/Secret").unwrap()["stay"], 5);
        assert!(make_folder("Documents/Secret", "x").is_err(), "nothing plain can get into it");
        assert!(ask("look", "Documents/Secret", Value::Null).is_err());

        // It is renamed, tagged, copied, thrown away and brought back like any other folder.
        rename("Documents/Secret", "Private 1%").unwrap();
        assert_eq!((mode("Documents/Private 1%"), known("Documents/Secret")), (0o500, None));
        assert_eq!(known("Documents/Private 1%").unwrap()["state"], "locked");
        tags::set("Documents/Private 1%", &json!(["red"])).unwrap();
        assert_eq!(copy("Documents/Private 1%", "").unwrap(), "Private 1%");
        throw_away("Documents/Private 1%").unwrap();
        assert_eq!(known("Documents/Private 1%"), None);
        put_back("Private 1%", None).unwrap();
        assert_eq!((mode("Documents/Private 1%"), mode("Private 1%")), (0o500, 0o500));
        assert_eq!(known("Documents/Private 1%").unwrap()["stay"], 5);

        let path = "Documents/Private 1%";
        assert_eq!(ask("open", path, json!({ "password": "wrong one" })), Err(WRONG_PASSWORD.into()));
        assert_eq!(mode(path), 0o500);
        ask("open", path, json!({ "password": PASSWORD, "stay": "lock" })).unwrap();
        assert_eq!((look("Documents", "Private 1%")["lock"].clone(), look("Documents", "Private 1%")["tags"].clone()), ("open".into(), json!(["red"])));
        assert_eq!(read_text("Documents/Private 1%/plan.txt").unwrap(), "the plan");
        assert_eq!(leaving(), [home.join(path)]);
        assert!(is_kept_outside(), "it comes back with its folder");
        text::forget(78).unwrap();
        assert_eq!(pictures::call("pictures.changed", &["Documents/Private 1%/cat.png".into()]).unwrap(), true);
        pictures::call("pictures.revert", &["Documents/Private 1%/cat.png".into()]).unwrap();
        assert_eq!(read_text("Documents/Private 1%/cat.png").unwrap(), "the first cat");
        looked_at_while_open(home, path);
        // The copy has the same password, and is a folder of its own.
        ask("open", "Private 1%", json!({ "key": key })).unwrap();
        std::fs::write(home.join("Private 1%/other.txt"), "other").unwrap();
        assert!(!home.join(path).join("other.txt").exists());

        // What is thrown away in it stays encrypted.
        throw_away("Private 1%/other.txt").unwrap();
        let trash = files::list_trash().unwrap();
        let item = trash.as_array().unwrap().iter().find(|item| item["name"] == "other.txt").unwrap();
        assert!(item["path"].as_str().unwrap().starts_with("Private 1%/.Trash-"));
        assert!(!home.join(".local/share/Trash/files/other.txt").exists());
        put_back("other.txt", item["disk"].as_u64()).unwrap();
        assert_eq!(read_text("Private 1%/other.txt").unwrap(), "other");
        text::keep(77, &json!({ "id": 77, "path": "Private 1%/other.txt", "text": "not saved" })).unwrap();
        assert!(home.join("Private 1%/.universal-os/text-editor/77.json").exists());
        assert!(text::kept().unwrap().as_array().unwrap().iter().any(|text| text["id"] == 77));

        // A tag that is put on the open folder is there when it is closed.
        tags::set(path, &json!(["blue", "red"])).unwrap();
        assert_eq!(ask("close", path, Value::Null).unwrap(), Value::Null);
        assert_eq!((look("Documents", "Private 1%")["tags"].clone(), mode(path)), (json!(["blue", "red"]), 0o500));
        assert!(!home.join(path).join("plan.txt").exists());
        nothing_is_left(home, path);

        // An app that works in it is named, and nothing is closed.
        let mut child = std::process::Command::new("sleep").arg("30").current_dir(home.join("Private 1%")).spawn().unwrap();
        assert!(ask("close", "Private 1%", Value::Null).unwrap()["busy"].as_str().unwrap().starts_with("sleep is still using files in"));
        assert!(rename("Private 1%", "Moved").is_err() && throw_away("Private 1%").is_err());
        assert_eq!(close_for_lock(), [home.join("Private 1%")]);
        let _ = child.kill();
        let _ = child.wait();
        // A copy of an open folder is a locked one, not a plain one.
        assert_eq!(duplicate("Private 1%").unwrap(), "Private 1% copy");
        assert_eq!((look("", "Private 1% copy")["lock"].clone(), look("", "Private 1%")["lock"].clone()), ("locked".into(), "locked".into()));
        assert!(!home.join("Private 1% copy/other.txt").exists());

        let new = ask("key", "", Value::Null).unwrap();
        ask("password", path, json!({ "key": key, "new": "another password" })).unwrap();
        assert_eq!(ask("open", path, json!({ "password": PASSWORD })), Err(WRONG_PASSWORD.into()));
        ask("newKey", path, json!({ "password": "another password", "new": new })).unwrap();
        assert_eq!(ask("free", path, json!({ "key": key })), Err(WRONG_KEY.into()));
        ask("free", path, json!({ "key": new })).unwrap();
        assert_eq!(read_text("Documents/Private 1%/plan.txt").unwrap(), "the plan");
        assert_eq!((look("Documents", "Private 1%")["lock"].clone(), look("Documents", "Private 1%")["tags"].clone()), (Value::Null, json!(["blue", "red"])));

        for name in ["Private 1%", "Private 1% copy"] {
            throw_away(name).unwrap();
        }
        empty_trash().unwrap();
        assert!(files::list_trash().unwrap().as_array().unwrap().is_empty());
        assert_eq!(list()["folders"], json!([]));
    }

    const PDF: &str = "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
        3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]>>endobj\ntrailer<</Root 1 0 R>>\n";

    /// Search, small pictures, Quick Look and Recents work in an open folder.
    fn looked_at_while_open(home: &Path, path: &str) {
        let at = |name: &str| format!("{path}/{name}");
        std::fs::write(home.join(at("money.ods")), search::zip::pack(&[("content.xml", "<text:p>Rent and food</text:p>")])).unwrap();
        std::fs::write(home.join(at("page.pdf")), PDF).unwrap();
        std::fs::write(home.join("Documents/open.pdf"), PDF).unwrap();
        assert_eq!(search::tests::paths(path, json!({ "words": ["rent"] })), [at("money.ods")]);
        assert!(search::tests::is_kept(&home.join(at("money.ods"))));
        for name in ["plan.txt", "page.pdf"] {
            crate::history::opened(&at(name)).unwrap();
        }
        crate::history::opened("Documents/open.pdf").unwrap();
        if !["/usr/bin/pdftoppm", "/usr/bin/bwrap"].iter().all(|tool| Path::new(tool).exists()) {
            assert!(std::env::var_os("CI").is_none(), "poppler and bubblewrap have to be installed for the tests");
            return;
        }
        let small = crate::thumbs::thumb(&at("page.pdf"), false).unwrap();
        assert!(small.as_str().unwrap().starts_with("data:image/png;base64,iVBOR"), "{small}");
        let page = crate::glance::page(&at("page.pdf"), 1).unwrap();
        assert!(page["pages"] == 1 && page["picture"].as_str().unwrap().starts_with("data:image/jpeg;base64,/9j/"), "{page}");
        assert!(kept_pictures(home).is_empty(), "they are kept nowhere");
        // Those of other files are kept.
        assert!(crate::thumbs::thumb("Documents/open.pdf", false).unwrap().as_str().unwrap().starts_with(".cache/thumbnails/large/"));
        assert!(crate::glance::page("Documents/open.pdf", 1).unwrap()["picture"].as_str().unwrap().starts_with(".cache/universal-os/pages/"));
        assert_eq!(kept_pictures(home).len(), 2);
    }

    fn kept_pictures(home: &Path) -> Vec<PathBuf> {
        let folders = [".cache/thumbnails/large", ".cache/thumbnails/x-large", ".cache/universal-os/pages"];
        folders.iter().flat_map(|folder| std::fs::read_dir(home.join(folder)).into_iter().flatten().flatten()).map(|entry| entry.path()).collect()
    }

    /// Nothing outside of a closed folder tells what is in it.
    fn nothing_is_left(home: &Path, path: &str) {
        assert!(!search::tests::is_kept(&home.join(path).join("money.ods")));
        assert!(search::tests::paths("Documents", json!({ "words": ["rent"], "hidden": true })).is_empty());
        let opened = std::fs::read_to_string(home.join(".local/share/universal-os/opened.json")).unwrap();
        assert!(opened.contains("open.pdf") && !opened.contains("plan.txt") && !opened.contains("page.pdf"), "{opened}");
        assert_eq!(crate::history::list().unwrap().as_array().unwrap().len(), 1);
        assert!(crate::thumbs::thumb(&format!("{path}/page.pdf"), false).is_err());
        // The file next to it gets a password with its folder, and then its traces go too.
        recent::forget_below(&home.join("Documents"));
        assert!(kept_pictures(home).is_empty() && crate::history::list().unwrap().as_array().unwrap().is_empty());
        std::fs::remove_file(home.join("Documents/open.pdf")).unwrap();
    }

    #[test]
    fn a_folder_closes_when_it_was_told_to() {
        for (value, stay) in [
            (json!("lock"), Stay::Lock), (json!("close"), Stay::Close), (json!(15), Stay::Minutes(15)), (Value::Null, Stay::Lock),
            (json!(0), Stay::Minutes(1)), (json!("other"), Stay::Lock), (json!(-3), Stay::Minutes(15)),
        ] {
            assert_eq!(Stay::read(&value), stay);
        }
        assert_eq!(Stay::read(&Stay::Minutes(5).view()), Stay::Minutes(5));
    }

    #[test]
    fn wrong_passwords_get_slower() {
        let start = Instant::now();
        let waits: Vec<u64> = (0..8).map(|wrong| wait_for(&Guesses { wrong, last: Some(start), is_trying: false }, start)).collect();
        assert_eq!(waits, [0, 0, 0, 5, 15, 30, 60, 60]);

        let folder = Path::new("/a/folder/for/guesses");
        let guess = |right: bool| attempt(folder, false, || if right { Ok(()) } else { Err(Fail::Password) });
        for _ in 0..3 {
            assert_eq!(guess(false), Err(WRONG_PASSWORD.into()));
        }
        assert_eq!(guess(true), Err("Wait 5 seconds before you try again".into()), "not even the right one");
        // Another folder does not have to wait, and a full disk is no wrong password.
        assert_eq!(attempt(Path::new("/other"), false, || Ok(())), Ok(()));
        for _ in 0..5 {
            assert_eq!(attempt::<()>(Path::new("/other"), false, || Err(Fail::Other("x".into()))), Err("x".into()));
        }
        assert_eq!(attempt(Path::new("/other"), true, || Err::<(), _>(Fail::Password)), Err(WRONG_KEY.into()));
    }

    #[test]
    fn earlier_versions_have_a_time_as_their_name() {
        let base = std::env::temp_dir().join(format!("uos-earlier-{}", std::process::id()));
        assert!(!has_earlier(&base));
        std::fs::create_dir_all(base.join("new")).unwrap();
        std::fs::write(base.join("settings.json"), "{}").unwrap();
        assert!(!has_earlier(&base));
        std::fs::create_dir(base.join("1766628000")).unwrap();
        assert!(has_earlier(&base));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_new_password_is_checked() {
        for bad in ["", "short", "seven77", "a\nlonger one", &"x".repeat(200), "BCDEF-BCDEF-BCDEF-BCDEF-BCDEF-BCDEF-BCDEF-BCDEF"] {
            assert!(check_new(bad).is_err(), "{bad}");
        }
        for good in ["12345678", "كلمة سر طويلة", " spaces count "] {
            assert_eq!(check_new(good), Ok(good));
        }
        assert!(Secret::read(&json!({ "password": "" })).is_err() && Secret::read(&json!({ "password": "a\nb" })).is_err());
        assert!(Secret::read(&json!({ "key": "BCDEF" })).is_err());
    }
}
