//! "Drivers" in System Settings: the parts of the computer, what helps them, and the way to the
//! keeper, which installs it. Here nothing is changed that needs more rights than the user has.

use crate::drivers::{parts, view, Remedy};
use crate::hardware::{has_secure_boot, Computer};
use crate::owner::{is_installed, KEEPER};
use crate::run::{run, Answer};
use crate::socket::ask;
use crate::{device, sound};
use serde_json::{json, Value};
use std::path::Path;

/// All parts, and what the keeper is doing.
pub fn list() -> Answer<Value> {
    let computer = Computer::look(Path::new("/"));
    let mut list = view(&parts(&computer));
    let state = sound::state();
    for part in list.as_array_mut().into_iter().flatten() {
        // The driver works, and still nothing is heard.
        if part["kind"] == "sound" && part["state"] == "works" {
            if state.is_null() {
                (part["state"], part["why"], part["remedy"]) = ("needs".into(), "no-output".into(), "sound-again".into());
            } else if state["muted"] == true || state["volume"] == 0 {
                (part["state"], part["why"], part["remedy"]) = ("needs".into(), "muted".into(), "sound-on".into());
            }
        }
    }
    Ok(json!({
        "parts": list, "kernel": computer.kernel, "secureBoot": has_secure_boot(), "work": work()?,
        "drawnBySoftware": std::env::var("UNIVERSAL_OS_GRAPHICS").is_ok_and(|graphics| graphics == "software"),
    }))
}

/// Null in the live system, which cannot install anything.
pub fn work() -> Answer<Value> {
    if !is_installed() {
        return Ok(Value::Null);
    }
    ask(KEEPER, &json!({ "ask": "drivers" }), |_| ())
}

/// Reads what the kernel said once more, and looks at everything again.
pub fn find() -> Answer<Value> {
    if let Err(reason) = run("systemctl", &["--no-ask-password", "start", "universal-os-hardware.service"], 30) {
        eprintln!("The messages of the kernel were not read again: {reason}");
    }
    list()
}

/// Switches are for the user, and everything else goes to the keeper, which checks it again.
pub fn fix(asked: &Value) -> Answer<Value> {
    let words: Vec<&str> = asked.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut left = Vec::new();
    for word in words {
        match word {
            "sound-on" => drop(sound::set_volume(50)?),
            "sound-again" => drop(run("systemctl", &["--user", "restart", "wireplumber.service", "pipewire.service", "pipewire-pulse.service"], 20)?),
            _ => match Remedy::read(word).ok_or("Unknown request")? {
                Remedy::WifiOn => drop(device::set_wifi(true)?),
                Remedy::BluetoothOn => drop(device::set_bluetooth(true)?),
                remedy => left.push(remedy.word()),
            },
        }
    }
    if left.is_empty() { Ok(Value::Null) } else { to_keeper(json!({ "ask": "fix-drivers", "fix": left })) }
}

pub fn set_automatic(on: bool) -> Answer<Value> {
    to_keeper(json!({ "ask": "drivers-automatic", "on": on }))
}

/// A new code for the key that Secure Boot asks for at the next start.
pub fn new_code() -> Answer<Value> {
    to_keeper(json!({ "ask": "driver-code" }))
}

/// Looks for new firmware of the computer itself, or installs it on one device.
pub fn firmware(device: &str) -> Answer<Value> {
    to_keeper(json!({ "ask": "firmware", "device": device }))
}

fn to_keeper(request: Value) -> Answer<Value> {
    if !is_installed() {
        return Err("Install Universal OS first. Started from a stick, it forgets everything it installs".into());
    }
    ask(KEEPER, &request, |_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_unknown_is_passed_on() {
        assert_eq!(fix(&json!(["reboot"])), Err("Unknown request".into()));
        assert_eq!(fix(&json!(["firmware:chromium"])), Err("Unknown request".into()));
        assert_eq!(fix(&Value::Null), Ok(Value::Null));
    }
}
