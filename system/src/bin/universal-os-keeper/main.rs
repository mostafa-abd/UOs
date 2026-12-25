//! Looks after an installed system: the password, the lock of the screen and the updates. Runs as
//! root, and is started by systemd when the shell asks for something. See docs/architecture.md.
//!
//! { "ask": "state" }                        who the user is, and whether the screen is locked
//! { "ask": "lock" }
//! { "ask": "unlock", "password" }
//! { "ask": "password", "old", "new" }       for the desktop and for the disk together
//! { "ask": "pin", "password", "pin" }       a number that opens the locked screen too, see pin.rs
//! { "ask": "no-pin" }
//! { "ask": "recover", "key", "new" }        the same with the recovery key, and unlocks
//! { "ask": "key" }                          a new recovery key, which opens nothing yet
//! { "ask": "use-key", "key", "password" }   makes it the one of the disk
//! { "ask": "wake", "seconds" }              wakes the computer from sleep in so many seconds
//! { "ask": "updates" }                      what is known about updates and older versions
//! { "ask": "update" }                       starts one now
//! { "ask": "back", "version", "password" }  makes an older version the normal one
//! { "ask": "updates-wait", "for" }          "night", "later", days, or "" to end the waiting
//! { "ask": "updates-set", "automatic", "metered" }  whether they come by themselves
//! { "ask": "files" }                        what is known about earlier versions of files
//! { "ask": "files-set", "on" }              whether they are kept
//! { "ask": "files-keep" }                   keeps one of now
//! { "ask": "files-forget", "password" }     deletes them all
//! { "ask": "start-over-state" }             whether a reset can be taken back
//! { "ask": "start-over", "what", "password" }  "settings", "everything" or "undo" at the next start, see reset.rs
//! { "ask": "drivers" }                      what is known about drivers that were installed
//! { "ask": "fix-drivers", "fix": [words] }  installs what helps this computer, see repair.rs
//! { "ask": "drivers-automatic", "on" }      whether free drivers come by themselves
//! { "ask": "driver-code" }                  a new code for the key that Secure Boot asks for
//! { "ask": "firmware", "device" }           looks for new firmware of the computer, or installs it
//!
//! universal-os-keeper --update: the work of the update service
//! universal-os-keeper --drivers: the work of the driver service
//! universal-os-keeper --trial: watches the first start after a change
//! universal-os-keeper --carry: takes the last settings along after going back
//! universal-os-keeper --files: keeps a version of everybody's files, once an hour
//! universal-os-keeper --reset: does the reset that was asked for, before the desktop starts
//! universal-os-keeper --hardware: writes down what the kernel said about drivers

mod account;
mod carry;
#[path = "../../driver_tables.rs"]
mod driver_tables;
#[allow(dead_code)]
#[path = "../../drivers.rs"]
mod drivers;
#[allow(dead_code)]
#[path = "../../hardware.rs"]
mod hardware;
#[path = "../../luks.rs"]
mod luks;
mod pin;
#[path = "../../recovery_key.rs"]
mod recovery_key;
mod past;
mod repair;
mod reset;
#[allow(dead_code)]
#[path = "../../run.rs"]
mod run;
#[path = "../../safe.rs"]
mod safe;
#[allow(dead_code)]
#[path = "../../socket.rs"]
mod socket;
mod trial;
mod update;
mod when;
mod wake;

use run::Answer;
use serde_json::{json, Value};
use std::process::exit;
use std::sync::Mutex;
use std::time::Duration;

const INSTALLED: &str = "/etc/universal-os/installed.json";

/// What the installer wrote down.
#[derive(Debug, PartialEq)]
pub struct Facts {
    pub user: String,
    pub name: String,
    /// The number of the encrypted disk, if it is encrypted.
    pub luks: Option<String>,
    pub efi: Value,
}

fn parse_facts(text: &str) -> Option<Facts> {
    let facts: Value = serde_json::from_str(text).ok()?;
    let part = |key: &str| facts[key].as_str().filter(|part| !part.is_empty()).map(str::to_owned);
    let luks = if facts["encrypted"] == true { Some(part("luks")?) } else { None };
    Some(Facts { user: part("user")?, name: part("name")?, luks, efi: facts["efi"].clone() })
}

fn answer(facts: &Facts, request: &Value) -> Answer<Value> {
    // Changes of the system wait for each other. The screen can be locked at any time.
    static CHANGES: Mutex<()> = Mutex::new(());
    let text = |key: &str| request[key].as_str().unwrap_or_default();
    let done = |()| Value::Null;
    match request["ask"].as_str().unwrap_or_default() {
        "state" => {
            trial::desktop_is_there();
            Ok(json!({
                "user": facts.user, "name": facts.name, "encrypted": facts.luks.is_some(),
                "locked": account::is_locked(), "wait": account::wait(), "key": account::recovery(facts),
                "pin": pin::Pins::here().is_set(&facts.user),
            }))
        }
        "lock" => account::lock().map(done),
        "unlock" => account::unlock(facts, text("password")).map(done),
        "recover" => {
            let _one = CHANGES.lock().unwrap();
            account::recover(facts, text("key"), text("new")).map(done)
        }
        // It is asked when the screen is locked already. All it does is end the sleep.
        "wake" => wake::set(request["seconds"].as_u64().ok_or("Unknown request")?).map(done),
        "updates" => Ok(update::state()),
        "drivers" => Ok(repair::state()),
        "files" => Ok(past::state()),
        // Nothing else works while the screen is locked.
        _ if account::is_locked() => Err("The screen is locked".into()),
        "password" => {
            let _one = CHANGES.lock().unwrap();
            account::change(facts, text("old"), text("new")).map(done)
        }
        "pin" => {
            account::verify(&facts.user, text("password"))?;
            pin::Pins::here().set(&facts.user, text("pin")).map(done)
        }
        "no-pin" => pin::Pins::here().remove(&facts.user).map(done),
        "key" => recovery_key::Key::new().map(|key| key.shown().into()),
        "use-key" => {
            let _one = CHANGES.lock().unwrap();
            account::use_key(facts, text("key"), text("password")).map(done)
        }
        "update" => update::start().map(done),
        "updates-wait" => when::wait_until(text("for")),
        "updates-set" => {
            for key in ["automatic", "metered"].into_iter().filter(|key| request[key].is_boolean()) {
                update::note(json!({ key: request[key] }));
            }
            Ok(Value::Null)
        }
        "files-set" => past::set(request["on"] == true).map(done),
        "files-keep" => {
            let _one = CHANGES.lock().unwrap();
            past::keep().map(done)
        }
        "files-forget" => {
            let _one = CHANGES.lock().unwrap();
            past::forget_all(facts, text("password")).map(done)
        }
        "start-over-state" => Ok(reset::state(facts)),
        "start-over" => {
            let _one = CHANGES.lock().unwrap();
            reset::ask(facts, text("password"), text("what")).map(done)
        }
        "fix-drivers" => repair::fix(&request["fix"]).map(done),
        "drivers-automatic" => {
            repair::set_automatic(request["on"] == true);
            Ok(Value::Null)
        }
        "driver-code" => repair::new_code().map(done),
        "firmware" => repair::computer_firmware(text("device")).map(done),
        "back" => {
            account::verify(&facts.user, text("password"))?;
            let _one = CHANGES.lock().unwrap();
            update::back(text("version")).map(done)
        }
        _ => Err("Unknown request".into()),
    }
}

fn main() {
    let task = std::env::args().nth(1);
    // Also in the live system, where there is nothing else to look after.
    if task.as_deref() == Some("--hardware") {
        exit(if repair::write_notes().is_ok() { 0 } else { 1 });
    }
    let facts = std::fs::read_to_string(INSTALLED).ok().and_then(|text| parse_facts(&text));
    let (Some(facts), 0) = (facts, unsafe { libc::geteuid() }) else {
        eprintln!("The keeper runs only in an installed system, started by systemd.");
        exit(1);
    };
    match task.as_deref() {
        Some("--update") => {
            let is_good = update::run_update(&facts);
            repair::run_automatic();
            exit(if is_good { 0 } else { 1 });
        }
        Some("--drivers") => exit(if repair::run_repair() { 0 } else { 1 }),
        Some("--files") => {
            reset::clean();
            exit(if past::run_keep() { 0 } else { 1 });
        }
        Some("--reset") => exit(if reset::run_reset(&facts) { 0 } else { 1 }),
        Some("--trial") => return trial::watch(),
        Some("--carry") => exit(if carry::last() { 0 } else { 1 }),
        _ => {}
    }
    let served = socket::serve(
        Duration::from_secs(60),
        || !account::is_guessing(),
        move |request, _| answer(&facts, request),
    );
    if let Err(error) = served {
        eprintln!("{error}");
        exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notes_of_the_installer_are_read() {
        let text = r#"{"user":"mona","name":"Mona Adel","encrypted":true,"luks":"L-1","efi":{"folder":"debian"}}"#;
        let facts = parse_facts(text).unwrap();
        assert_eq!((facts.user.as_str(), facts.luks.as_deref()), ("mona", Some("L-1")));
        assert_eq!(parse_facts(r#"{"user":"mona","name":"M","encrypted":false,"luks":""}"#).unwrap().luks, None);
        assert_eq!(parse_facts(r#"{"user":"mona","name":"M","encrypted":true,"luks":""}"#), None);
        assert_eq!(parse_facts("{}"), None);
        assert_eq!(parse_facts(""), None);
    }
}
