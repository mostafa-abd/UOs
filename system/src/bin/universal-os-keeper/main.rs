//! Looks after an installed system: the password, the lock of the screen and the updates. Runs as
//! root, and is started by systemd when the shell asks for something. See docs/architecture.md.
//!
//! { "ask": "state" }                        who the user is, and whether the screen is locked
//! { "ask": "lock" }
//! { "ask": "unlock", "password" }
//! { "ask": "password", "old", "new" }       for the desktop and for the disk together
//! { "ask": "recover", "key", "new" }        the same with the recovery key, and unlocks
//! { "ask": "key" }                          a new recovery key, which opens nothing yet
//! { "ask": "use-key", "key", "password" }   makes it the one of the disk
//! { "ask": "updates" }                      what is known about updates and older versions
//! { "ask": "update" }                       starts one now
//! { "ask": "back", "version", "password" }  makes an older version the normal one
//!
//! universal-os-keeper --update: the work of the update service

mod account;
#[path = "../../luks.rs"]
mod luks;
#[path = "../../recovery_key.rs"]
mod recovery_key;
#[allow(dead_code)]
#[path = "../../run.rs"]
mod run;
#[allow(dead_code)]
#[path = "../../socket.rs"]
mod socket;
mod update;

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
        "state" => Ok(json!({
            "user": facts.user, "name": facts.name, "encrypted": facts.luks.is_some(),
            "locked": account::is_locked(), "wait": account::wait(), "key": account::recovery(facts),
        })),
        "lock" => account::lock().map(done),
        "unlock" => account::unlock(facts, text("password")).map(done),
        "recover" => {
            let _one = CHANGES.lock().unwrap();
            account::recover(facts, text("key"), text("new")).map(done)
        }
        "updates" => Ok(update::state()),
        // Nothing else works while the screen is locked.
        _ if account::is_locked() => Err("The screen is locked".into()),
        "password" => {
            let _one = CHANGES.lock().unwrap();
            account::change(facts, text("old"), text("new")).map(done)
        }
        "key" => recovery_key::Key::new().map(|key| key.shown().into()),
        "use-key" => {
            let _one = CHANGES.lock().unwrap();
            account::use_key(facts, text("key"), text("password")).map(done)
        }
        "update" => update::start().map(done),
        "back" => {
            account::verify(&facts.user, text("password"))?;
            let _one = CHANGES.lock().unwrap();
            update::back(text("version")).map(done)
        }
        _ => Err("Unknown request".into()),
    }
}

fn main() {
    let facts = std::fs::read_to_string(INSTALLED).ok().and_then(|text| parse_facts(&text));
    let (Some(facts), 0) = (facts, unsafe { libc::geteuid() }) else {
        eprintln!("The keeper runs only in an installed system, started by systemd.");
        exit(1);
    };
    if std::env::args().nth(1).as_deref() == Some("--update") {
        exit(if update::run_update(&facts) { 0 } else { 1 });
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
