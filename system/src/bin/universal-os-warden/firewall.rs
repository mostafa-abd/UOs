//! The firewall lets nobody in, whatever is chosen here, except where the user says so. The rules
//! are in /etc/universal-os/firewall.nft, and this adds a few words to them.
//!
//! on      devices at home reach what the user turned on: linked phones, shared folders, open ports
//! strict  nobody reaches anything
//! off     everybody reaches every program that waits for others

use crate::choices::{self, drop_file, write_whole};
use crate::printers;
use crate::run::{run_with, words_of, Answer};
use serde_json::{json, Value};

const FILE: &str = "/etc/universal-os/firewall.d/choices.nft";
const MOST: usize = 50;

/// Ports that belong to parts of this system, open while those are on.
fn ports_of(what: &str) -> &'static [(&'static str, u16)] {
    match what {
        "ssh" => &[("tcp", 22)],
        "screen" => &[("tcp", 5900)],
        // Files, and the two ways by which Windows and Mac find this computer.
        "folders" => &[("tcp", 445), ("udp", 3702), ("tcp", 3702), ("udp", 5355), ("tcp", 5355), ("udp", 5353)],
        // Printers answer here when they are looked for.
        "printing" => &[("udp", 5353)],
        _ => &[],
    }
}

fn mode(choices: &Value) -> &str {
    choices["firewall"].as_str().filter(|mode| ["strict", "off"].contains(mode)).unwrap_or("on")
}

fn own_ports(choices: &Value) -> Vec<(String, u16, String)> {
    let list = choices["ports"].as_array().into_iter().flatten();
    list.filter_map(|port| Some((port["kind"].as_str()?.to_owned(), u16::try_from(port["port"].as_u64()?).ok()?, port["name"].as_str()?.to_owned()))).collect()
}

fn parts_that_are_on(choices: &Value) -> Vec<&str> {
    choices["on"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

pub fn state(choices: &Value) -> Value {
    let own: Vec<Value> = own_ports(choices).into_iter().map(|(kind, port, name)| json!({ "kind": kind, "port": port, "name": name })).collect();
    json!({ "mode": mode(choices), "ports": own, "works": works(&words_of("/usr/sbin/nft", &["list", "chain", "inet", "filter", "input"], 20)) })
}

/// Whether the kernel has the rules, whatever was chosen.
fn works(chain: &str) -> bool {
    chain.contains("policy drop") && chain.contains("jump shared")
}

/// The words for nft. They count from the first line on, whatever was there before.
fn words(choices: &Value) -> String {
    let mut open: Vec<String> = own_ports(choices).into_iter().map(|(kind, port, _)| format!("{kind} . {port}")).collect();
    for part in parts_that_are_on(choices) {
        open.extend(ports_of(part).iter().map(|(kind, port)| format!("{kind} . {port}")));
        if part == "printing" && printers::are_shared(choices) {
            open.push("tcp . 631".into());
        }
    }
    open.sort();
    open.dedup();
    let mut text = String::from("# Written by System Settings > Network > Firewall.\nflush set inet filter open\n");
    if !open.is_empty() {
        text += &format!("add element inet filter open {{ {} }}\n", open.join(", "));
    }
    // Which chain leads to the open doors.
    text += "flush chain inet filter shared\n";
    text += match mode(choices) {
        "strict" => "",
        "off" => "add rule inet filter shared accept\n",
        _ => "add rule inet filter shared jump near\n",
    };
    text
}

/// Makes the choices count, now and after the next start.
pub fn settle() -> Answer<()> {
    let choices = choices::read();
    let words = words(&choices);
    run_with("/usr/sbin/nft", &["-f", "-"], Some(&words), 20).map_err(|reason| format!("The firewall was not changed ({reason})"))?;
    if mode(&choices) == "on" && !words.contains("add element") { drop_file(FILE) } else { write_whole(FILE, &words) }
}

pub fn set_mode(mode: &str) -> Answer<()> {
    if !["on", "strict", "off"].contains(&mode) {
        return Err("Unknown request".into());
    }
    choices::keep("firewall", if mode == "on" { Value::Null } else { mode.into() })?;
    settle()
}

fn good_port(port: u64, kind: &str) -> Answer<u16> {
    let port = u16::try_from(port).ok().filter(|port| *port > 0).ok_or("A port is a number from 1 to 65535")?;
    if ["tcp", "udp"].contains(&kind) { Ok(port) } else { Err("Unknown request".into()) }
}

fn write_ports(ports: &[(String, u16, String)]) -> Answer<()> {
    let list: Vec<Value> = ports.iter().map(|(kind, port, name)| json!({ "kind": kind, "port": port, "name": name })).collect();
    choices::keep("ports", if list.is_empty() { Value::Null } else { list.into() })?;
    settle()
}

pub fn open(port: u64, kind: &str, name: &str) -> Answer<()> {
    let port = good_port(port, kind)?;
    let mut ports = own_ports(&choices::read());
    ports.retain(|(other, number, _)| (other.as_str(), *number) != (kind, port));
    if ports.len() >= MOST {
        return Err("There are too many open ports. First close one".into());
    }
    let name: String = name.chars().filter(|letter| !letter.is_control()).take(60).collect();
    ports.push((kind.into(), port, name.trim().into()));
    write_ports(&ports)
}

pub fn close(port: u64, kind: &str) -> Answer<()> {
    let port = good_port(port, kind)?;
    let mut ports = own_ports(&choices::read());
    ports.retain(|(other, number, _)| (other.as_str(), *number) != (kind, port));
    write_ports(&ports)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_follow_the_choices() {
        let usual = words(&json!({}));
        assert!(usual.ends_with("flush chain inet filter shared\nadd rule inet filter shared jump near\n") && !usual.contains("add element"));
        let open = words(&json!({ "on": ["ssh", "folders"], "ports": [{ "kind": "tcp", "port": 8080, "name": "A page" }, { "kind": "tcp", "port": 22, "name": "x" }] }));
        assert!(open.contains("tcp . 22, tcp . 3702") && open.contains("tcp . 8080") && !open.contains("A page"));
        assert_eq!(open.matches("tcp . 22,").count(), 1);
        assert!(words(&json!({ "on": ["printing"], "printers": true })).contains("{ tcp . 631, udp . 5353 }"));
        assert!(!words(&json!({ "on": ["printing"] })).contains("631") && !words(&json!({ "on": ["ssh"], "printers": true })).contains("631"));
        assert!(words(&json!({ "firewall": "strict" })).ends_with("shared\n"));
        assert!(words(&json!({ "firewall": "off" })).ends_with("shared accept\n"));
        assert_eq!(mode(&json!({ "firewall": "open; reboot" })), "on");
    }

    #[test]
    fn rules_that_are_not_there_do_not_work() {
        assert!(works("chain input {\n type filter hook input priority filter; policy drop;\n iif \"lo\" accept\n jump shared\n }"));
        assert!(!works("") && !works("chain input { policy accept; jump shared }"));
    }

    #[test]
    fn ports_are_numbers() {
        assert_eq!(good_port(8080, "tcp"), Ok(8080));
        assert!(good_port(0, "tcp").is_err() && good_port(70000, "udp").is_err() && good_port(1, "tcp . 1 }").is_err());
    }
}
