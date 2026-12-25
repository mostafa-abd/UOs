//! Which programs of this computer wait for others in the network. Only root sees to whom a door
//! belongs. Whether the firewall lets anybody reach it is another question, see firewall.rs.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// "0100007F:0277" is 127.0.0.1 and port 631, written backwards.
fn read_line(line: &str, is_tcp: bool) -> Option<(u16, u64)> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let (address, port) = parts.get(1)?.split_once(':')?;
    // A door that waits, and not a connection that is in use.
    if *parts.get(3)? != if is_tcp { "0A" } else { "07" } {
        return None;
    }
    // What only this computer itself can reach does not matter.
    let is_local = match address.len() {
        8 => address.ends_with("7F"),
        _ => address == "00000000000000000000000001000000" || address.starts_with("0000000000000000FFFF0000") && address.ends_with("7F"),
    };
    if is_local {
        return None;
    }
    Some((u16::from_str_radix(port, 16).ok()?, parts.get(9)?.parse().ok()?))
}

/// The process that holds each of these sockets.
fn owners() -> HashMap<u64, u32> {
    let mut owners = HashMap::new();
    let numbers = fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok());
    for number in numbers {
        for file in fs::read_dir(format!("/proc/{number}/fd")).into_iter().flatten().flatten() {
            let to = fs::read_link(file.path()).unwrap_or_default();
            let socket = to.to_str().and_then(|to| to.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok());
            socket.map(|socket| owners.entry(socket).or_insert(number));
        }
    }
    owners
}

/// The app from Flathub that a process belongs to.
fn app_of(process: u32) -> Option<String> {
    let about = fs::read_to_string(format!("/proc/{process}/root/.flatpak-info")).ok()?;
    about.lines().find_map(|line| line.strip_prefix("name=")).map(str::to_owned)
}

pub fn list() -> Value {
    let owners = owners();
    let mut found: Vec<Value> = Vec::new();
    for (file, kind) in [("tcp", "tcp"), ("tcp6", "tcp"), ("udp", "udp"), ("udp6", "udp")] {
        let text = fs::read_to_string(Path::new("/proc/net").join(file)).unwrap_or_default();
        for (port, socket) in text.lines().skip(1).filter_map(|line| read_line(line, kind == "tcp")) {
            let process = owners.get(&socket).copied();
            let program = process.and_then(|process| fs::read_to_string(format!("/proc/{process}/comm")).ok()).map(|name| name.trim().to_owned());
            // Ports of a moment, by which a program asks and waits for the answer.
            if kind == "udp" && port >= 32768 {
                continue;
            }
            let one = json!({ "kind": kind, "port": port, "program": program, "app": process.and_then(app_of) });
            if !found.contains(&one) {
                found.push(one);
            }
        }
    }
    found.sort_by_key(|one| (one["port"].as_u64(), one["kind"].as_str().map(str::to_owned)));
    found.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_open_doors_count() {
        let line = |address: &str, state: &str| format!("   0: {address} 00000000:0000 {state} 00000000:00000000 00:00000000 00000000  0 0 4711 1 0 100 0 0 10 0");
        assert_eq!(read_line(&line("00000000:0016", "0A"), true), Some((22, 4711)));
        assert_eq!(read_line(&line("0100007F:0277", "0A"), true), None);
        assert_eq!(read_line(&line("3500007F:0035", "07"), false), None);
        assert_eq!(read_line(&line("0901A8C0:0016", "01"), true), None);
        assert_eq!(read_line(&line("00000000000000000000000000000000:01BD", "0A"), true), Some((445, 4711)));
        assert_eq!(read_line(&line("00000000000000000000000001000000:01BD", "0A"), true), None);
        assert_eq!(read_line("", true), None);
    }
}
