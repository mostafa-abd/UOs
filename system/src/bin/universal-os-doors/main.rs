//! Opens single doors in the firewall for a short time, so that the user's phone and other devices
//! at home can reach this computer. Runs as root, and is started by systemd when the bridge asks
//! for something. See docs/phone.md.
//!
//! { "ask": "open", "device", "door" }    opens it for two minutes, or for two more
//! { "ask": "close", "device", "door" }
//!
//! The device is a plug or an antenna of this computer. The doors have names, and nothing else can
//! be opened.

#[allow(dead_code)]
#[path = "../../run.rs"]
mod run;
#[allow(dead_code)]
#[path = "../../socket.rs"]
mod socket;

use run::Answer;
use serde_json::Value;
use std::io::Write;
use std::path::Path;
use std::process::{exit, Command, Stdio};
use std::time::Duration;

/// What belongs to a door.
fn ports(door: &str) -> Option<Vec<(&'static str, u16)>> {
    Some(match door {
        // Linked devices, see phone/packet.rs, and the files that they fetch, see phone/transfer.rs.
        "link" => [("udp", 1716), ("tcp", 1716)].into_iter().chain((1739..=1746).map(|port| ("tcp", port))).collect(),
        // Phone/nearby.rs and phone/page.rs.
        "nearby" => vec![("udp", 53317), ("tcp", 53317)],
        "page" => vec![("tcp", 53318)],
        // Addresses and names for devices that use this computer as their hotspot.
        "hotspot" => vec![("udp", 53), ("tcp", 53), ("udp", 67)],
        // Answers of printers and scanners that are looked for, see dnssd.rs.
        "look" => vec![("udp", 5353)],
        _ => return None,
    })
}

/// A real plug or antenna, and none of the bridges that programs make.
fn is_device(name: &str, folder: &Path) -> bool {
    let good = (1..=15).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte)) && !name.starts_with('.');
    good && folder.join(name).join("device").exists()
}

/// The words for nft. All of it happens at once, or nothing.
fn script(device: &str, door: &str, open: bool) -> Option<String> {
    let mut sets = vec![("doors", ports(door)?.iter().map(|(kind, port)| format!("\"{device}\" . {kind} . {port}")).collect::<Vec<_>>())];
    if door == "hotspot" {
        sets.push(("hotspots", vec![format!("\"{device}\"")]));
    }
    let mut text = String::new();
    for (set, elements) in sets {
        // Adding what is there already would not make its time longer, and deleting what is not
        // there would be an error.
        text += &format!("add element inet filter {set} {{ {} }}\n", elements.join(", "));
        text += &format!("delete element inet filter {set} {{ {} }}\n", elements.join(", "));
        if open {
            let elements: Vec<String> = elements.iter().map(|element| format!("{element} timeout 2m")).collect();
            text += &format!("add element inet filter {set} {{ {} }}\n", elements.join(", "));
        }
    }
    Some(text)
}

fn nft(script: &str) -> Answer<()> {
    let mut child = Command::new("/usr/sbin/nft")
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|error| format!("The firewall cannot be changed: {error}"))?;
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(script.as_bytes());
    }
    let is_done = child.wait().is_ok_and(|status| status.success());
    if is_done { Ok(()) } else { Err("The firewall was not opened for your devices".into()) }
}

fn answer(request: &Value) -> Answer<Value> {
    let text = |key: &str| request[key].as_str().unwrap_or_default();
    let open = match text("ask") {
        "open" => true,
        "close" => false,
        _ => return Err("Unknown request".into()),
    };
    // A stick that was pulled out is not there any more, and its doors close by themselves.
    if !is_device(text("device"), Path::new("/sys/class/net")) {
        return Err("This is not a network of this computer".into());
    }
    nft(&script(text("device"), text("door"), open).ok_or("Unknown door")?).map(|()| Value::Null)
}

fn main() {
    // To look at the words, or to try them: universal-os-doors --show wlan0 link
    if let [_, show, device, door] = std::env::args().collect::<Vec<_>>().as_slice() {
        if show == "--show" {
            return print!("{}", script(device, door, true).unwrap_or_default());
        }
    }
    if let Err(error) = socket::serve(Duration::from_secs(10), || true, |request, _| answer(request)) {
        eprintln!("{error}");
        exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_doors_of_real_devices() {
        let folder = std::env::temp_dir().join(format!("uos-doors-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("wlan0/device")).unwrap();
        std::fs::create_dir_all(folder.join("waydroid0")).unwrap();
        assert!(is_device("wlan0", &folder));
        for name in ["", ".", "..", "waydroid0", "wlan1", "wlan0/device", "wlan0 ", "../wlan0", "wlan0\" . tcp . 22 }", "averyveryverylongname"] {
            assert!(!is_device(name, &folder), "{name}");
        }
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(script("wlan0", "ssh", true), None);
    }

    #[test]
    fn a_door_is_opened_again_and_closed() {
        let open = script("wlan0", "page", true).unwrap();
        assert_eq!(
            open,
            "add element inet filter doors { \"wlan0\" . tcp . 53318 }\ndelete element inet filter doors { \"wlan0\" . tcp . 53318 }\n\
             add element inet filter doors { \"wlan0\" . tcp . 53318 timeout 2m }\n"
        );
        assert_eq!(script("wlan0", "page", false).unwrap().lines().count(), 2);
        assert!(script("wlan0", "link", true).unwrap().contains("\"wlan0\" . tcp . 1746 timeout 2m"));
        assert!(script("wlan0", "hotspot", true).unwrap().contains("hotspots { \"wlan0\" timeout 2m }"));
    }
}
