//! This computer as a hotspot: other devices join its Wi-Fi, reach the internet through it, and
//! can send files also where there is no router. NetworkManager does the work.

use crate::device::nmcli;
use crate::run::Answer;
use serde_json::{json, Value};

const NAME: &str = "Universal OS Hotspot";

/// The antenna, whether it can be a hotspot, and whether it is one now.
fn antenna() -> Option<(String, bool, bool)> {
    let list = nmcli(&["--fields", "TYPE,DEVICE,CONNECTION", "device"], 5).ok()?;
    let line = list.lines().find_map(|line| line.strip_prefix("wifi:"))?;
    let (device, used) = line.split_once(':')?;
    let can = nmcli(&["--get-values", "WIFI-PROPERTIES.AP", "device", "show", device], 5).is_ok_and(|text| text.trim() == "yes");
    Some((device.to_owned(), can, used == NAME))
}

/// The name of the network and its password, as they were the last time.
fn known() -> Option<(String, String)> {
    let get = |field: &str| nmcli(&["--show-secrets", "--get-values", field, "connection", "show", "id", NAME], 5).ok().map(|text| text.trim().replace("\\:", ":"));
    Some((get("802-11-wireless.ssid")?, get("802-11-wireless-security.psk")?)).filter(|(name, password)| !name.is_empty() && password.len() >= 8)
}

pub fn state() -> Value {
    let Some((_, can, on)) = antenna() else { return json!({ "there": false, "can": false, "on": false }) };
    let mut state = json!({ "there": true, "can": can, "on": on });
    if on {
        if let Some((name, password)) = known() {
            (state["name"], state["password"]) = (name.into(), password.into());
        }
    }
    state
}

/// The name of the network has room for 32 bytes.
fn ssid(name: &str) -> String {
    let name: String = name.chars().filter(|letter| !letter.is_control()).collect();
    let end = name.char_indices().map(|(at, letter)| at + letter.len_utf8()).take_while(|end| *end <= 32).last().unwrap_or(0);
    if end == 0 { "Universal OS".to_owned() } else { name[..end].to_owned() }
}

pub fn start(name: &str) -> Answer<Value> {
    let (device, can, on) = antenna().ok_or("This computer has no Wi-Fi")?;
    if !can {
        return Err("The Wi-Fi of this computer cannot be a hotspot".into());
    }
    if !on {
        // Everybody on this computer can read the words that a program was started with, so the
        // password is never one of them. NetworkManager makes it the first time and keeps it, so that
        // devices find the hotspot again.
        if known().is_some() {
            nmcli(&["connection", "modify", "id", NAME, "connection.interface-name", &device], 10)?;
            nmcli(&["connection", "up", "id", NAME], 40)?;
        } else {
            nmcli(&["device", "wifi", "hotspot", "ifname", &device, "con-name", NAME, "ssid", &ssid(name)], 40)?;
        }
    }
    Ok(state())
}

pub fn stop() -> Answer<Value> {
    nmcli(&["connection", "down", "id", NAME], 20)?;
    Ok(state())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_fits_into_a_network() {
        assert_eq!(ssid("Mona's\nlaptop"), "Mona'slaptop");
        assert_eq!(ssid("\r"), "Universal OS");
        // Each letter has two bytes.
        assert_eq!(ssid(&"م".repeat(40)), "م".repeat(16));
        assert_eq!(ssid(&format!("a{}", "م".repeat(40))), format!("a{}", "م".repeat(15)));
    }
}
