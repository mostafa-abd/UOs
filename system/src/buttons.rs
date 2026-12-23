//! The power button and the lid. systemd turns the computer off or lets it sleep, unless
//! somebody holds a button back. So the bridge only holds back what was chosen differently.

use crate::device;
use crate::run::Answer;
use serde_json::{json, Value};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PowerButton {
    /// systemd does it, also when the desktop hangs.
    Off,
    Sleep,
    Ask,
}

struct Chosen {
    power: PowerButton,
    stay_open: bool,
    holder: Option<Child>,
}

static CHOSEN: Mutex<Chosen> = Mutex::new(Chosen { power: PowerButton::Off, stay_open: false, holder: None });

fn held(power: PowerButton, stay_open: bool) -> Vec<&'static str> {
    let power = (power != PowerButton::Off).then_some("handle-power-key");
    power.into_iter().chain(stay_open.then_some("handle-lid-switch")).collect()
}

pub fn set(power: &str, lid: &str) -> Answer<Value> {
    let power = match power {
        "off" => PowerButton::Off,
        "sleep" => PowerButton::Sleep,
        "ask" => PowerButton::Ask,
        _ => return Err("Unknown request".into()),
    };
    let stay_open = match lid {
        "sleep" => false,
        "stay" => true,
        _ => return Err("Unknown request".into()),
    };
    let mut chosen = CHOSEN.lock().unwrap();
    if (chosen.power, chosen.stay_open) == (power, stay_open) {
        return Ok(Value::Null);
    }
    let what = held(power, stay_open);
    let holder = if what.is_empty() { None } else { Some(hold(&what.join(":"))?) };
    let old = std::mem::replace(&mut *chosen, Chosen { power, stay_open, holder }).holder;
    if let Some(mut old) = old {
        // Its input closes, so it ends and lets go.
        drop(old.stdin.take());
        let _ = old.wait();
    }
    Ok(Value::Null)
}

/// "cat" waits for the end of its input, which also comes when the bridge itself ends.
fn hold(what: &str) -> Answer<Child> {
    let mut holder = Command::new("systemd-inhibit")
        .args([&format!("--what={what}"), "--mode=block", "--who=Universal OS", "--why=Chosen in Settings", "cat"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("The buttons were not changed: {error}"))?;
    // systemd refuses at once or not at all.
    std::thread::sleep(Duration::from_millis(400));
    match holder.try_wait() {
        Ok(None) => Ok(holder),
        _ => Err("The system does not allow this change".into()),
    }
}

pub fn power_button() -> PowerButton {
    CHOSEN.lock().unwrap().power
}

/// Which of them this computer has.
pub fn connected() -> Value {
    let devices = std::fs::read_to_string("/proc/bus/input/devices").unwrap_or_default();
    json!({ "lid": devices.contains("Name=\"Lid Switch\""), "battery": !device::battery().is_null() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_different_choice_holds_a_button_back() {
        assert!(held(PowerButton::Off, false).is_empty());
        assert_eq!(held(PowerButton::Ask, false), ["handle-power-key"]);
        assert_eq!(held(PowerButton::Sleep, true), ["handle-power-key", "handle-lid-switch"]);
    }

    #[test]
    fn unknown_words_are_refused() {
        assert!(set("explode", "sleep").is_err());
        assert!(set("off", "handle-power-key").is_err());
        assert!(set("off", "sleep").is_ok());
    }
}
