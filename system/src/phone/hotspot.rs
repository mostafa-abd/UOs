//! This computer as a hotspot: other devices join its Wi-Fi, reach the internet through it, and
//! can send files also where there is no router. NetworkManager does the work.

use super::keys::secret;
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

pub fn start(name: &str) -> Answer<Value> {
    let (device, can, on) = antenna().ok_or("This computer has no Wi-Fi")?;
    if !can {
        return Err("The Wi-Fi of this computer cannot be a hotspot".into());
    }
    if !on {
        // It keeps its password, so that devices find it again.
        let (name, password) = known().unwrap_or_else(|| {
            let name: String = name.chars().filter(|letter| !letter.is_control()).collect();
            let end = name.char_indices().map(|(at, letter)| at + letter.len_utf8()).take_while(|end| *end <= 32).last().unwrap_or(0);
            (if end == 0 { "Universal OS".to_owned() } else { name[..end].to_owned() }, secret(8))
        });
        nmcli(&["device", "wifi", "hotspot", "ifname", &device, "con-name", NAME, "ssid", &name, "password", &password], 40)?;
    }
    Ok(state())
}

pub fn stop() -> Answer<Value> {
    nmcli(&["connection", "down", "id", NAME], 20)?;
    Ok(state())
}
