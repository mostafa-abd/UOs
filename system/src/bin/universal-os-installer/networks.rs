//! The networks that were joined in the live system. The new one knows them from its first start.

use std::fs;
use std::path::Path;

/// Where NetworkManager keeps them, one file for each. They hold passwords, so only root reads them.
pub const FOLDER: &str = "etc/NetworkManager/system-connections";
const KINDS: [&str; 6] = ["wifi", "802-11-wireless", "ethernet", "802-3-ethernet", "pppoe", "gsm"];

/// The connection as the new system gets it, or nothing when it does not belong there: a hotspot of
/// this computer, or the network of a program.
fn for_everybody(text: &str) -> Option<String> {
    let has = |key: &str, good: &dyn Fn(&str) -> bool| text.lines().filter_map(|line| line.split_once('=')).any(|(name, value)| name.trim() == key && good(value.trim()));
    if !has("type", &|kind| KINDS.contains(&kind)) || has("mode", &|mode| mode == "ap") {
        return None;
    }
    // The user of the live system does not exist there.
    let lines = text.lines().filter(|line| line.split('=').next().is_some_and(|key| key.trim() != "permissions"));
    Some(lines.map(|line| format!("{line}\n")).collect())
}

/// Name of the file and what is in it.
pub fn known(folder: &Path) -> Vec<(String, String)> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    files
        .filter_map(|file| {
            let name = file.file_name().into_string().ok()?;
            let is_one = name.ends_with(".nmconnection") && file.file_type().is_ok_and(|kind| kind.is_file());
            let text = if is_one { fs::read_to_string(file.path()).ok()? } else { return None };
            Some((name, for_everybody(&text)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "[connection]\nid=Home\nuuid=1\ntype=wifi\npermissions=user:live:;\n\n[wifi]\nmode=infrastructure\nssid=Home\n\n[wifi-security]\nkey-mgmt=wpa-psk\npsk=a=b permissions=x\n";

    #[test]
    fn a_network_is_known_with_its_password_and_for_everybody() {
        let home = for_everybody(HOME).unwrap();
        assert_eq!(home, HOME.replace("permissions=user:live:;\n", ""));
        assert!(for_everybody("[connection]\nid=Office\ntype=ethernet\n").is_some());
    }

    #[test]
    fn a_hotspot_and_networks_of_programs_stay_behind() {
        assert!(for_everybody(&HOME.replace("infrastructure", "ap")).is_none());
        for other in ["[connection]\nid=waydroid0\ntype=bridge\n", "[connection]\ntype=vpn\n", ""] {
            assert!(for_everybody(other).is_none(), "{other}");
        }
    }

    #[test]
    fn only_files_of_networks_are_read() {
        let folder = std::env::temp_dir().join(format!("uos-networks-{}", std::process::id()));
        fs::create_dir_all(folder.join("a.nmconnection")).unwrap();
        fs::write(folder.join("Home.nmconnection"), HOME).unwrap();
        fs::write(folder.join("Home.nmconnection~"), HOME).unwrap();
        let known = known(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(known.len(), 1);
        assert_eq!(known[0].0, "Home.nmconnection");
        assert!(super::known(&folder).is_empty());
    }
}
