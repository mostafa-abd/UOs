//! VPN by the files that a provider or a company gives: WireGuard (.conf) and OpenVPN (.ovpn).

use super::{get, id, keep_secrets, made, show};
use crate::device::{fields, nmcli};
use crate::files;
use crate::run::Answer;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// The names of those that are on.
pub fn names() -> Vec<String> {
    let text = nmcli(&["--fields", "TYPE,STATE,NAME", "connection", "show", "--active"], 5).unwrap_or_default();
    text.lines().map(fields).filter(|line| ["vpn", "wireguard"].contains(&line[0].as_str()) && line[1] == "activated").map(|line| line[2..].concat()).collect()
}

/// Which of both a file is. Other files are not given to NetworkManager.
fn kind(text: &str) -> Option<&'static str> {
    let has = |wanted: &str| text.lines().any(|line| line.trim().to_lowercase().starts_with(wanted));
    if has("[interface]") && has("[peer]") {
        Some("wireguard")
    } else if has("remote ") && (has("client") || has("tls-client") || has("<ca>") || has("ca ") || has("secret")) {
        Some("openvpn")
    } else {
        None
    }
}

/// A WireGuard connection is named after its device, and that has at most 15 plain letters.
fn device_name(name: &str) -> String {
    let words: String = name.chars().map(|letter| if letter.is_ascii_alphanumeric() { letter } else { '-' }).collect();
    let mut name = words.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-");
    name.truncate(15);
    let name = name.trim_matches('-');
    if name.is_empty() { "vpn".into() } else { name.into() }
}

fn scratch() -> Answer<PathBuf> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or("There is no place for the file")?.join("universal-os-vpn");
    fs::create_dir_all(&folder).map_err(files::why)?;
    Ok(folder)
}

/// Gives a copy with the right name to NetworkManager, which only looks at the ending. `near` is
/// the folder of an OpenVPN file, since such a file can name others next to it.
fn give(name: &str, text: &str, near: Option<&Path>) -> Answer<Value> {
    let sort = kind(text).ok_or("This is not a file for a VPN. It ends with .conf or .ovpn, and the provider or company supplies it")?;
    let shown: String = name.chars().filter(|letter| !letter.is_control()).take(60).collect();
    let shown = shown.trim().trim_start_matches('-');
    let shown = if shown.is_empty() { "VPN" } else { shown };
    let folder = scratch()?;
    let (copy, original) = if sort == "wireguard" { (folder.join(format!("{}.conf", device_name(shown))), None) } else { (folder.join("import.ovpn"), near) };
    let file = match original {
        // Read where it is, or its neighbours would be missing.
        Some(near) => near.to_owned(),
        None => {
            let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&copy).map_err(files::why)?;
            std::io::Write::write_all(&mut file, text.as_bytes()).map_err(files::why)?;
            copy.clone()
        }
    };
    let result = nmcli(&["connection", "import", "type", sort, "file", &file.to_string_lossy()], 30);
    let _ = fs::remove_file(&copy);
    let link = made(&result.map_err(|reason| format!("The file was not accepted ({reason})"))?)?;
    // It is only used when the user turns it on. WireGuard would start at once.
    nmcli(&["connection", "modify", "uuid", &link, "connection.id", shown, "connection.autoconnect", "no"], 15)?;
    if sort == "wireguard" {
        let _ = nmcli(&["connection", "down", "uuid", &link], 15);
    }
    let about = show(&link).unwrap_or_default();
    Ok(json!({ "id": link, "name": shown, "asks": asks(&about) }))
}

/// Whether an OpenVPN server wants a user name and a password.
fn asks(about: &str) -> bool {
    let data = get(about, "vpn.data");
    data.contains("connection-type = password") && !get(about, "vpn.secrets").contains("password")
}

pub fn import(path: &str) -> Answer<Value> {
    let file = files::existing(path)?;
    if fs::metadata(&file).map_err(files::why)?.len() > 1 << 20 {
        return Err("This is not a file for a VPN".into());
    }
    let text = fs::read_to_string(&file).map_err(|_| "This is not a file for a VPN")?;
    let name = file.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    give(&name, &text, Some(&file))
}

/// The same words, copied from a page.
pub fn import_text(name: &str, text: &str) -> Answer<Value> {
    give(name, text, None)
}

pub fn turn_on(link: &str, who: &Value) -> Answer<()> {
    let link = id(link)?;
    let (user, password) = (who["user"].as_str().unwrap_or_default(), who["password"].as_str().unwrap_or_default());
    if !user.is_empty() {
        if user.starts_with('-') || user.contains(',') || user.chars().any(char::is_control) {
            return Err("This user name cannot be used".into());
        }
        // Kept by NetworkManager like the passwords of networks: only root can read the file.
        nmcli(&["connection", "modify", "uuid", link, "+vpn.data", &format!("username={user}"), "+vpn.data", "password-flags=0"], 15)?;
        keep_secrets(link, &[("vpn.secrets", &format!("password={password}"))])?;
    }
    // One at a time: two of them would fight for the same traffic.
    for other in active()? {
        if other != link {
            let _ = nmcli(&["connection", "down", "uuid", &other], 20);
        }
    }
    let result = nmcli(&["--wait", "45", "connection", "up", "uuid", link], 60);
    match result {
        Ok(_) => Ok(()),
        Err(reason) if reason.contains("secrets") || reason.contains("Login failed") || reason == "The password is not correct" => Err("The user name or the password is not correct".into()),
        Err(reason) => Err(reason.split(" Hint").next().unwrap_or_default().to_owned()),
    }
}

fn active() -> Answer<Vec<String>> {
    let text = nmcli(&["--fields", "TYPE,UUID", "connection", "show", "--active"], 5)?;
    Ok(text.lines().filter_map(|line| line.strip_prefix("vpn:").or_else(|| line.strip_prefix("wireguard:"))).map(str::to_owned).collect())
}

pub fn stop_all() -> Answer<()> {
    for link in active()? {
        nmcli(&["connection", "down", "uuid", &link], 20)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_told_apart() {
        assert_eq!(kind("[Interface]\nPrivateKey = x\n\n[Peer]\nPublicKey = y\n"), Some("wireguard"));
        assert_eq!(kind("client\ndev tun\nremote vpn.example.com 1194\n"), Some("openvpn"));
        assert_eq!(kind("[Desktop Entry]\nName=x\n"), None);
        assert_eq!(kind("a remote place\n"), None);
    }

    #[test]
    fn a_device_has_a_short_plain_name() {
        assert_eq!(device_name("My Provider (Frankfurt 12)"), "My-Provider-Fra");
        assert_eq!(device_name("القاهرة"), "vpn");
    }
}
