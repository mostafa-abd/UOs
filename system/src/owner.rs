//! What needs more rights than the user has: installing on a disk, the password, the lock of the
//! screen and updates. The bridge only passes the question on to a helper that runs as root, and
//! that one decides. See socket.rs.

use crate::run::{run, Answer};
use crate::socket::ask;
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

const INSTALLER: &str = "/run/universal-os-installer.sock";
const KEEPER: &str = "/run/universal-os-keeper.sock";
const LOCKED_FILE: &str = "/run/universal-os/locked";

pub fn is_installed() -> bool {
    fs::exists("/etc/universal-os/installed.json").unwrap_or(false)
}

/* ---------- Installing ---------- */

pub fn disks() -> Answer<Value> {
    ask(INSTALLER, &json!({ "ask": "disks" }), |_| ())
}

/// A recovery key for the page to show before anything is installed. It goes back with the answers.
pub fn install_key() -> Answer<Value> {
    ask(INSTALLER, &json!({ "ask": "key" }), |_| ())
}

/// The answers of the user, with the password, go on as they are. The installer checks them.
pub fn install(answers: &Value, on_step: impl FnMut(Value)) -> Answer<Value> {
    let mut request = answers.clone();
    if !request.is_object() {
        return Err("Unknown request".into());
    }
    request["ask"] = "start".into();
    ask(INSTALLER, &request, on_step)
}

pub fn watch_install(on_step: impl FnMut(Value)) -> Answer<Value> {
    ask(INSTALLER, &json!({ "ask": "watch" }), on_step)
}

/* ---------- Lock ---------- */

static LOCKED: Mutex<bool> = Mutex::new(false);
static UNLOCKED: Condvar = Condvar::new();

fn hide_messages(hide: bool) {
    let _ = run("makoctl", &["mode", if hide { "-a" } else { "-r" }, "locked"], 5);
}

/// The desktop can start with a locked screen.
pub fn prepare() {
    let locked = fs::exists(LOCKED_FILE).unwrap_or(false);
    *LOCKED.lock().unwrap() = locked;
    if locked {
        hide_messages(true);
    }
}

pub fn is_locked() -> bool {
    *LOCKED.lock().unwrap()
}

pub fn lock() -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "lock" }), |_| ())?;
    *LOCKED.lock().unwrap() = true;
    hide_messages(true);
    Ok(Value::Null)
}

pub fn unlock(password: &str) -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "unlock", "password": password }), |_| ())?;
    opened();
    Ok(Value::Null)
}

fn opened() {
    *LOCKED.lock().unwrap() = false;
    UNLOCKED.notify_all();
    hide_messages(false);
}

/// What the page may still ask while the screen is locked.
#[derive(Debug, PartialEq)]
pub enum Gate {
    Open,
    /// Is done after unlocking. The page asks for files and apps by itself when it starts.
    Later,
    /// Would show or change windows behind the locked screen.
    Never,
}

pub fn gate(name: &str) -> Gate {
    match name {
        "about" | "status" | "account.state" | "account.unlock" | "account.recover" | "windows.list" | "windows.front" | "screen.picture"
        | "display.brightness" | "sound.volume" => Gate::Open,
        _ if name.starts_with("power.") => Gate::Open,
        "session.lock" | "session.margins" | "session.dark" | "session.layouts" => Gate::Open,
        "sharing.stop" | "pointer.set" | "idle.set" | "buttons.set" | "display.warm" => Gate::Open,
        "paste" | "screen.save" => Gate::Never,
        _ if name.starts_with("windows.") => Gate::Never,
        _ => Gate::Later,
    }
}

/// Lets a request through, now or after unlocking.
pub fn pass(name: &str) -> Answer<()> {
    let locked = LOCKED.lock().unwrap();
    if !*locked {
        return Ok(());
    }
    match gate(name) {
        Gate::Open => Ok(()),
        Gate::Never => Err("The screen is locked".into()),
        Gate::Later => {
            drop(UNLOCKED.wait_while(locked, |locked| *locked).unwrap());
            Ok(())
        }
    }
}

/// Waits for the unlocking when the screen is locked.
pub fn wait_until_open() {
    drop(UNLOCKED.wait_while(LOCKED.lock().unwrap(), |locked| *locked).unwrap());
}

#[cfg(test)]
pub fn set_locked(locked: bool) {
    *LOCKED.lock().unwrap() = locked;
    UNLOCKED.notify_all();
}

/// Keys that work in every app, and also on a locked screen.
pub fn key_works(name: &str) -> bool {
    !is_locked() || ["louder", "quieter", "mute", "brighter", "darker"].contains(&name)
}

/// Locks the screen before the computer sleeps, also when only its lid was closed. The computer
/// waits for this as long as "systemd-inhibit" holds it.
pub fn lock_before_sleep(on_lock: impl Fn()) {
    let command = [
        "--what=sleep", "--mode=delay", "--who=Universal OS", "--why=The screen is being locked", "gdbus", "monitor",
        "--system", "--dest", "org.freedesktop.login1", "--object-path", "/org/freedesktop/login1",
    ];
    loop {
        let child = Command::new("systemd-inhibit")
            .args(command)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        if let Ok(mut child) = child {
            if let Some(output) = child.stdout.take() {
                let mut lines = BufReader::new(output).lines().map_while(Result::ok);
                if lines.any(|line| is_going_to_sleep(&line)) {
                    if let Err(reason) = lock() {
                        eprintln!("The screen was not locked before sleeping: {reason}");
                    }
                    on_lock();
                    // The page needs a moment to draw it.
                    std::thread::sleep(Duration::from_millis(400));
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

fn is_going_to_sleep(line: &str) -> bool {
    line.contains("Manager.PrepareForSleep (true")
}

/* ---------- Password and updates ---------- */

pub fn account() -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "state" }), |_| ())
}

pub fn change_password(old: &str, new: &str) -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "password", "old": old, "new": new }), |_| ())
}

/// A new password with the recovery key. It works on a locked screen too, and unlocks it.
pub fn recover(key: &str, new: &str) -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "recover", "key": key, "new": new }), |_| ())?;
    opened();
    Ok(Value::Null)
}

/// A new recovery key for the page to show. It opens nothing until `use_key`.
pub fn new_key() -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "key" }), |_| ())
}

pub fn use_key(key: &str, password: &str) -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "use-key", "key": key, "password": password }), |_| ())
}

pub fn updates() -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "updates" }), |_| ())
}

pub fn update() -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "update" }), |_| ())
}

pub fn go_back(version: &str, password: &str) -> Answer<Value> {
    ask(KEEPER, &json!({ "ask": "back", "version": version, "password": password }), |_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locked_screen_lets_only_harmless_requests_through() {
        for name in ["status", "account.unlock", "power.sleep", "windows.front", "session.lock", "idle.set"] {
            assert_eq!(gate(name), Gate::Open, "{name}");
        }
        for name in ["windows.act", "windows.back", "windows.press", "paste", "screen.save"] {
            assert_eq!(gate(name), Gate::Never, "{name}");
        }
        for name in ["files.list", "files.text", "apps.launch", "account.password", "updates.back", "session.tell", "new"] {
            assert_eq!(gate(name), Gate::Later, "{name}");
        }
    }

    #[test]
    fn sleep_is_heard_before_it_begins() {
        let start = "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep";
        assert!(is_going_to_sleep(&format!("{start} (true,)")));
        assert!(!is_going_to_sleep(&format!("{start} (false,)")));
        assert!(!is_going_to_sleep("The name org.freedesktop.login1 is owned by :1.2"));
    }
}
