//! The name of this computer, and who answers when it asks for the address of a page.

use crate::choices::{self, drop_file, write_whole};
use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::fs;
use std::net::IpAddr;

const HOSTS: &str = "/etc/hosts";
const RESOLVE: &str = "/etc/systemd/resolved.conf.d/universal-os-private.conf";

/* ---------- The name ---------- */

/// "Mona's Laptop" as devices in the network can say it: "monas-laptop".
fn plain(name: &str) -> String {
    let words: String = name.chars().filter(|letter| !"'’".contains(*letter)).map(|letter| if letter.is_ascii_alphanumeric() { letter.to_ascii_lowercase() } else { '-' }).collect();
    let mut plain = words.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-");
    plain.truncate(40);
    let plain = plain.trim_matches('-');
    if plain.is_empty() || plain.bytes().all(|byte| byte.is_ascii_digit()) { "universal-os".into() } else { plain.into() }
}

/// The line that belongs to the name. Everything else in the file stays.
fn hosts_with(hosts: &str, name: &str) -> String {
    let mut lines: Vec<String> = hosts.lines().filter(|line| line.split_whitespace().next() != Some("127.0.1.1")).map(str::to_owned).collect();
    let at = lines.iter().position(|line| line.starts_with("127.0.0.1")).map_or(0, |at| at + 1);
    lines.insert(at, format!("127.0.1.1 {name}"));
    lines.join("\n") + "\n"
}

pub fn name() -> Value {
    let pretty = run("hostnamectl", &["--pretty"], 10).unwrap_or_default();
    let name = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().to_owned();
    json!({ "shown": if pretty.trim().is_empty() { &name } else { pretty.trim() }, "plain": name })
}

pub fn set_name(name: &str) -> Answer<()> {
    let name: String = name.chars().filter(|letter| !letter.is_control()).take(60).collect();
    let name = name.trim();
    if name.is_empty() || name.starts_with('-') {
        return Err("The computer needs a name".into());
    }
    let plain = plain(name);
    write_whole(HOSTS, &hosts_with(&fs::read_to_string(HOSTS).unwrap_or_default(), &plain))?;
    run("hostnamectl", &["--static", "set-hostname", &plain], 20)?;
    run("hostnamectl", &["--transient", "set-hostname", &plain], 20)?;
    run("hostnamectl", &["--pretty", "set-hostname", name], 20).map(drop)
}

/* ---------- Private DNS ---------- */

fn servers(name: &str) -> Option<&'static str> {
    Some(match name {
        "cloudflare" => "1.1.1.1#cloudflare-dns.com 1.0.0.1#cloudflare-dns.com 2606:4700:4700::1111#cloudflare-dns.com",
        "cloudflare-family" => "1.1.1.3#family.cloudflare-dns.com 1.0.0.3#family.cloudflare-dns.com 2606:4700:4700::1113#family.cloudflare-dns.com",
        "quad9" => "9.9.9.9#dns.quad9.net 149.112.112.112#dns.quad9.net 2620:fe::fe#dns.quad9.net",
        "adguard" => "94.140.14.14#dns.adguard-dns.com 94.140.15.15#dns.adguard-dns.com 2a10:50c0::ad1:ff#dns.adguard-dns.com",
        "mullvad" => "194.242.2.2#dns.mullvad.net 2a07:e340::2#dns.mullvad.net",
        "google" => "8.8.8.8#dns.google 8.8.4.4#dns.google 2001:4860:4860::8888#dns.google",
        _ => return None,
    })
}

/// "9.9.9.9 dns.quad9.net": an address, and the name that its certificate has.
fn own_server(text: &str) -> Answer<String> {
    let mut parts = text.split_whitespace();
    let address: IpAddr = parts.next().and_then(|part| part.parse().ok()).ok_or("Write the address of the server first, such as 9.9.9.9")?;
    let name = parts.next().ok_or("Write the name of the server after its address, such as dns.quad9.net")?;
    let good = name.contains('.') && name.len() < 200 && name.split('.').all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'));
    if !good || parts.next().is_some() { Err("This is not the name of a server".into()) } else { Ok(format!("{address}#{name}")) }
}

/// All questions go to this server, encrypted, or not at all.
fn words(servers: &str) -> String {
    format!("# Written by System Settings > Network > DNS.\n[Resolve]\nDNS=\nDNS={servers}\nDomains=~.\nDNSOverTLS=yes\n")
}

pub fn set_dns(server: &str, own: &str) -> Answer<()> {
    let choice = match server {
        "" => {
            drop_file(RESOLVE)?;
            Value::Null
        }
        "own" => {
            write_whole(RESOLVE, &words(&own_server(own)?))?;
            json!({ "server": "own", "own": own.split_whitespace().collect::<Vec<_>>().join(" ") })
        }
        _ => {
            write_whole(RESOLVE, &words(servers(server).ok_or("Unknown server")?))?;
            json!({ "server": server })
        }
    };
    choices::keep("dns", choice)?;
    run("systemctl", &["reload-or-restart", "systemd-resolved.service"], 30).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_plain() {
        assert_eq!(plain("Mona's Laptop"), "monas-laptop");
        assert_eq!(plain("كمبيوتر"), "universal-os");
        assert_eq!(plain("--PC 1--"), "pc-1");
        assert_eq!(plain("12"), "universal-os");
    }

    #[test]
    fn other_lines_of_the_hosts_stay() {
        let hosts = "127.0.0.1 localhost\n127.0.1.1 old\n192.168.1.4 printer\n::1 localhost\n";
        assert_eq!(hosts_with(hosts, "new"), "127.0.0.1 localhost\n127.0.1.1 new\n192.168.1.4 printer\n::1 localhost\n");
        assert_eq!(hosts_with("", "new"), "127.0.1.1 new\n");
    }

    #[test]
    fn a_server_of_the_user_is_checked() {
        assert_eq!(own_server("9.9.9.9  dns.quad9.net").unwrap(), "9.9.9.9#dns.quad9.net");
        for text in ["", "dns.quad9.net", "9.9.9.9", "9.9.9.9 a", "9.9.9.9 a.b c", "9.9.9.9 a.b\nDNSOverTLS=no", "9.9.9.9 a..b"] {
            assert!(own_server(text).is_err(), "{text}");
        }
    }
}
