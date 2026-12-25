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
//! { "ask": "drivers" }                      what is known about drivers that were installed
//! { "ask": "fix-drivers", "fix": [words] }  installs what helps this computer, see repair.rs
//! { "ask": "drivers-automatic", "on" }      whether free drivers come by themselves
//! { "ask": "driver-code" }                  a new code for the key that Secure Boot asks for
//! { "ask": "firmware", "device" }           looks for new firmware of the computer, or installs it
//!
//! Accounts, see household.rs. "password" is the one of the person who asks.
//! { "ask": "people" }                       who has an account, and what it may do
//! { "ask": "add", "user", "name", "new", "admin", "disk", "password" }
//! { "ask": "remove", "user", "keep", "password" }
//! { "ask": "change", "user", "name", "admin", "password" }   what is left out stays as it is
//! { "ask": "reset", "user", "new", "password" }   a new password for somebody else
//! { "ask": "guest", "on", "password" }
//! { "ask": "automatic", "on", "password" }  whether the first desktop opens without a question
//! { "ask": "face", "picture" }              the picture of the person who asks
//! { "ask": "leave" }                        ends the own desktop, and asks who is next
//! { "ask": "keys", "slow", "bounce" }       milliseconds, see slow_keys.rs
//!
//! Limits for accounts that do not manage the computer, see family.rs. Only for who does.
//! { "ask": "family" }                       everybody with their limits, and how the time was used
//! { "ask": "family-set", "user", "rules" }
//! { "ask": "family-more", "user", "minutes" }   some more time today
//!
//! On the locked screen "unlock" can name another "user", whose desktop is then shown. The guest
//! needs no password.
//!
//! universal-os-keeper --update: the work of the update service
//! universal-os-keeper --drivers: the work of the driver service
//! universal-os-keeper --family: counts a minute for everybody with limits whose desktop is open
//! universal-os-keeper --back <user>: shows the first desktop, because the one of this user does not start
//! universal-os-keeper --keys: leaves out keys that were hit by mistake
//! universal-os-keeper --trial: watches the first start with new drivers
//! universal-os-keeper --hardware: writes down what the kernel said about drivers

mod account;
#[path = "../../base64.rs"]
mod base64;
#[path = "../../driver_tables.rs"]
mod driver_tables;
#[allow(dead_code)]
#[path = "../../drivers.rs"]
mod drivers;
#[allow(dead_code)]
#[path = "../../hardware.rs"]
mod hardware;
mod family;
mod household;
#[path = "../../luks.rs"]
mod luks;
#[allow(dead_code)]
#[path = "../../people.rs"]
mod people;
#[path = "../../recovery_key.rs"]
mod recovery_key;
mod repair;
#[allow(dead_code)]
#[path = "../../run.rs"]
mod run;
mod sessions;
mod slow_keys;
#[allow(dead_code)]
#[path = "../../socket.rs"]
mod socket;
mod update;

use people::{Person, FIRST, GUEST};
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

/// Changes the computer for everybody.
const FOR_ADMINS: [&str; 10] =
    ["key", "use-key", "back", "fix-drivers", "drivers-automatic", "driver-code", "firmware", "family", "family-set", "family-more"];

/// Opens the desktop of the person that was chosen on the locked screen of `asker`.
fn unlock(asker: &Person, request: &Value) -> Answer<Value> {
    let user = request["user"].as_str().unwrap_or(&asker.user);
    let person = people::all().into_iter().find(|person| person.user == user).ok_or("This account is not there any more")?;
    family::enter(&person, request["password"].as_str().unwrap_or_default())?;
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();
    let is_other = sessions::enter(&person, asker.uid)?;
    Ok(if is_other { json!({ "switched": true }) } else { Value::Null })
}

fn answer(facts: &Facts, uid: u32, request: &Value) -> Answer<Value> {
    // Changes of the system wait for each other. The screen can be locked at any time.
    static CHANGES: Mutex<()> = Mutex::new(());
    let text = |key: &str| request[key].as_str().unwrap_or_default();
    let done = |()| Value::Null;
    let asker = people::by_number(uid).ok_or("This account is not known")?;
    let ask = request["ask"].as_str().unwrap_or_default();
    if FOR_ADMINS.contains(&ask) && !household::is_admin(&asker) {
        return Err("Only somebody who manages this computer can do that".into());
    }
    match ask {
        "state" => {
            repair::desktop_is_there();
            Ok(json!({
                "user": asker.user, "name": asker.name, "encrypted": facts.luks.is_some(),
                "locked": sessions::is_locked(uid), "wait": account::wait(), "key": account::recovery(facts),
                "uid": uid, "first": uid == FIRST, "guest": uid == GUEST, "admin": household::is_admin(&asker),
                "people": household::choices(), "start": first_choices(),
            }))
        }
        "lock" => sessions::lock(uid).map(done),
        // Also before the password: it is typed with the same hands.
        "keys" => slow_keys::set(uid, request["slow"].as_u64(), request["bounce"].as_u64()).map(done),
        "unlock" => unlock(&asker, request),
        // The key belongs to the first account, and opens its desktop.
        "recover" if uid != FIRST => Err(format!("This works on the screen of {}", facts.name)),
        "recover" => {
            let _one = CHANGES.lock().unwrap();
            account::recover(facts, text("key"), text("new")).map(done)
        }
        "updates" => Ok(update::state()),
        "drivers" => Ok(repair::state()),
        // Nothing else works while the screen is locked.
        _ if sessions::is_locked(uid) => Err("The screen is locked".into()),
        "people" => Ok(household::list(facts)),
        "family" => Ok(family::list()),
        "family-set" | "family-more" => {
            let _one = CHANGES.lock().unwrap();
            let done_so = if ask == "family-set" {
                family::set(text("user"), &request["rules"])
            } else {
                family::give(text("user"), request["minutes"].as_u64().unwrap_or(0))
            };
            done_so.map(done)
        }
        "face" => household::set_face(&asker, text("picture")).map(done),
        "leave" => sessions::leave(&asker).map(done),
        "add" | "remove" | "change" | "reset" | "guest" | "automatic" => {
            let _one = CHANGES.lock().unwrap();
            let on = request["on"] == true;
            match ask {
                "add" => household::add(facts, &asker, request),
                "remove" => household::remove(facts, &asker, request),
                "change" => household::change(&asker, request).map(done),
                "reset" => household::reset(facts, &asker, request).map(done),
                "guest" => household::set_guest(&asker, on, text("password")).map(done),
                _ => household::set_automatic(facts, &asker, on, text("password")).map(done),
            }
        }
        "password" => {
            let _one = CHANGES.lock().unwrap();
            let (old, new) = (text("old"), text("new"));
            let changed = if uid == FIRST { account::change(facts, old, new) } else { household::change_password(facts, &asker, old, new) };
            changed.map(done)
        }
        "key" => recovery_key::Key::new().map(|key| key.shown().into()),
        // The password has to open the disk, and only that of the first account always does.
        "use-key" if uid != FIRST => Err(format!("{} can make a new recovery key", facts.name)),
        "use-key" => {
            let _one = CHANGES.lock().unwrap();
            account::use_key(facts, text("key"), text("password")).map(done)
        }
        "update" => update::start().map(done),
        "fix-drivers" => repair::fix(&request["fix"]).map(done),
        "drivers-automatic" => {
            repair::set_automatic(request["on"] == true);
            Ok(Value::Null)
        }
        "driver-code" => repair::new_code().map(done),
        "firmware" => repair::computer_firmware(text("device")).map(done),
        "back" => {
            account::verify(&asker.user, text("password"))?;
            let _one = CHANGES.lock().unwrap();
            update::back(text("version")).map(done)
        }
        _ => Err("Unknown request".into()),
    }
}

/// The language, the region and the help that were chosen while installing. New accounts begin with them.
fn first_choices() -> Value {
    let text = std::fs::read_to_string(INSTALLED).unwrap_or_default();
    serde_json::from_str::<Value>(&text).map_or(Value::Null, |mut facts| facts["start"].take())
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
        Some("--trial") => return repair::watch_trial(),
        Some("--family") => return family::tick(),
        Some("--back") => return sessions::come_back(&std::env::args().nth(2).unwrap_or_default()),
        Some("--keys") => exit(slow_keys::main()),
        _ => {}
    }
    let served = socket::serve(
        Duration::from_secs(60),
        || !account::is_guessing(),
        move |request, caller| answer(&facts, caller.uid, request),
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
