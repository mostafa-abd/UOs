//! Finds out why there is no internet, one step after the other, and repairs what can be
//! repaired. Nothing of this runs by itself: whoever looks for problems asks for it.

use super::{all, get, proxy, vpn};
use crate::device::{fields, nmcli};
use crate::run::{run, Answer};
use crate::warden;
use serde_json::{json, Value};
use std::fs;
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::mpsc;
use std::time::Duration;

/// A page of Debian that always says the same. Another answer comes from the network itself.
const PAGE: &str = "http://network-test.debian.org/nm";
const PAGE_SAYS: &str = "NetworkManager is online";
/// Servers that everybody can reach by number.
const NUMBERS: [&str; 3] = ["1.1.1.1:443", "9.9.9.9:443", "8.8.8.8:443"];
const NAMES: [&str; 2] = ["www.debian.org", "www.wikipedia.org"];

fn curl(args: &[&str]) -> Answer<String> {
    run("curl", &[&["--silent", "--show-error", "--max-time", "8", "--connect-timeout", "5"], args].concat(), 12)
}

/// The address of the page where a hotel or a café wants its guests to sign in.
pub fn sign_in_page() -> Option<String> {
    let answer = curl(&["--write-out", "\n%{redirect_url}", PAGE]).ok()?;
    let (page, moved) = answer.rsplit_once('\n').unwrap_or((&answer, ""));
    if page.trim() == PAGE_SAYS {
        None
    } else if ["http://", "https://"].iter().any(|start| moved.starts_with(start)) {
        Some(moved.to_owned())
    } else {
        // It answers instead of the page of Debian, so any plain page leads to it.
        Some(PAGE.to_owned())
    }
}

fn step(id: &str, state: &str, text: &str, fix: Option<&str>) -> Value {
    json!({ "id": id, "state": state, "text": text, "fix": fix })
}

/// Whether the router is there. It answers this question also when it answers nothing else.
fn is_near(router: Ipv4Addr) -> bool {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else { return false };
    let _ = socket.send_to(&[0], (router, 9));
    let name = router.to_string();
    (0..15).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        let table = fs::read_to_string("/proc/net/arp").unwrap_or_default();
        table.lines().map(|line| line.split_whitespace().collect::<Vec<_>>()).any(|parts| parts.len() > 3 && parts[0] == name && parts[2] == "0x2")
    })
}

fn is_reached(place: &SocketAddr) -> bool {
    TcpStream::connect_timeout(place, Duration::from_secs(3)).is_ok()
}

/// Asks for the numbers of a name. The system waits very long before it gives up.
fn is_known(name: &'static str) -> bool {
    let (say, hear) = mpsc::channel();
    std::thread::spawn(move || say.send((name, 443).to_socket_addrs().is_ok_and(|mut list| list.next().is_some())));
    hear.recv_timeout(Duration::from_secs(6)).unwrap_or(false)
}

/// Tells each step as it is done, and answers with the last one that matters: null when all is well.
pub fn check(tell: impl Fn(Value)) -> Answer<Value> {
    let say = |found: Value| {
        tell(found.clone());
        found
    };
    let devices = nmcli(&["--fields", "TYPE,STATE,DEVICE", "device"], 10)?;
    let devices: Vec<Vec<String>> = devices.lines().map(fields).filter(|line| ["ethernet", "wifi", "gsm"].contains(&line[0].as_str())).collect();
    if nmcli(&["networking"], 5).is_ok_and(|text| text.trim() == "disabled") {
        return Ok(say(step("adapter", "bad", "All networks are turned off", Some("networking"))));
    }
    if devices.is_empty() {
        return Ok(say(step("adapter", "bad", "This computer has no Wi-Fi and no network socket, or the system has no driver for them", Some("drivers"))));
    }
    let used = devices.iter().find(|line| line[1].starts_with("connected") && !line[1].contains("externally"));
    let Some(used) = used else {
        let has_wifi = devices.iter().any(|line| line[0] == "wifi");
        if has_wifi && nmcli(&["radio", "wifi"], 5).is_ok_and(|text| text.trim() != "enabled") {
            return Ok(say(step("adapter", "bad", "Wi-Fi is turned off", Some("wifi"))));
        }
        let text = if has_wifi { "This computer is not connected to any network" } else { "There is no cable in the network socket, or nothing responds at its other end" };
        return Ok(say(step("adapter", "bad", text, has_wifi.then_some("join"))));
    };
    say(step("adapter", "good", if used[0] == "wifi" { "Connected to Wi-Fi" } else { "Connected" }, None));

    let now = nmcli(&["--fields", "all", "device", "show", &used[2]], 10)?;
    let has_address = all(&now, "IP4.ADDRESS").iter().any(|address| !address.starts_with("169.254.")) || all(&now, "IP6.ADDRESS").iter().any(|address| !address.starts_with("fe80"));
    if !has_address {
        return Ok(say(step("router", "bad", "The router did not assign an address to this computer", Some("again"))));
    }
    match get(&now, "IP4.GATEWAY").parse::<Ipv4Addr>() {
        Ok(router) if !is_near(router) => return Ok(say(step("router", "bad", "The router does not respond. Turn it off, wait ten seconds and turn it on again", Some("again")))),
        Ok(_) => drop(say(step("router", "good", "The router responds", None))),
        // Mobile internet, and networks with only the new kind of address.
        Err(_) => drop(say(step("router", "good", "This computer has an address", None))),
    }

    let vpns = vpn::names();
    let proxy = proxy::state();
    let by_number = std::thread::scope(|scope| {
        let tries: Vec<_> = NUMBERS.iter().filter_map(|place| place.parse().ok()).map(|place: SocketAddr| scope.spawn(move || is_reached(&place))).collect();
        tries.into_iter().any(|one| one.join().unwrap_or(false))
    });
    let by_name = std::thread::scope(|scope| {
        let tries: Vec<_> = NAMES.map(|name| scope.spawn(move || is_known(name))).into();
        tries.into_iter().any(|one| one.join().unwrap_or(false))
    });
    let page = curl(&["--write-out", "\n%{redirect_url}", PAGE]);
    if page.as_ref().is_ok_and(|page| !page.starts_with(PAGE_SAYS)) {
        return Ok(say(step("internet", "bad", "This network first requires you to sign in on its page", Some("sign-in"))));
    }
    if !by_number && page.is_err() {
        if !vpns.is_empty() {
            return Ok(say(step("internet", "bad", "No data arrives through the VPN", Some("vpn"))));
        }
        if proxy["mode"] != "off" {
            return Ok(say(step("internet", "bad", "There is no response. The chosen proxy may no longer exist", Some("proxy"))));
        }
        return Ok(say(step("internet", "bad", "The router responds, but no data arrives from the internet. The internet provider may have a problem", Some("again"))));
    }
    say(step("internet", "good", "The internet responds", None));

    if !by_name {
        let is_private = warden::state().is_ok_and(|state| state["dns"].is_object());
        let is_own = nmcli(&["--get-values", "ipv4.dns", "connection", "show", "id", get(&now, "GENERAL.CONNECTION")], 5).is_ok_and(|text| !text.trim().is_empty());
        let (text, fix) = if is_private {
            ("The private DNS server you chose does not respond here", "dns")
        } else if is_own {
            ("The DNS server that was set for this network does not respond", "own-dns")
        } else {
            ("The DNS server of this network does not respond, so no name of a page is found", "public-dns")
        };
        return Ok(say(step("names", "bad", text, Some(fix))));
    }
    say(step("names", "good", "The names of pages are found", None));

    match curl(&["--output", "/dev/null", "https://www.debian.org/"]) {
        Err(reason) if reason.contains("certificate") || reason.contains("SSL") => {
            let is_right = run("timedatectl", &["show", "--property=NTPSynchronized", "--value"], 10).is_ok_and(|text| text.trim() == "yes");
            let text = if is_right { "Secure pages do not open. Something in this network inspects or intercepts them" } else { "Secure pages do not open, because the clock of this computer is not correct" };
            Ok(say(step("secure", "bad", text, (!is_right).then_some("clock"))))
        }
        Err(_) if proxy["mode"] != "off" => Ok(say(step("secure", "bad", "Pages do not open through the chosen proxy", Some("proxy")))),
        Err(_) => Ok(say(step("secure", "bad", "Secure pages are very slow or do not open", Some("again")))),
        Ok(_) => {
            say(step("secure", "good", "Secure pages open", None));
            Ok(Value::Null)
        }
    }
}

/// The connection of the user that is in use now, without VPNs.
fn used() -> Answer<String> {
    let text = nmcli(&["--fields", "TYPE,UUID", "connection", "show", "--active"], 5)?;
    let own = text.lines().map(fields).find(|line| ["802-11-wireless", "802-3-ethernet", "gsm"].contains(&line[0].as_str()));
    own.map(|line| line[1].clone()).ok_or_else(|| "This computer is not connected to any network".into())
}

pub fn fix(what: &str) -> Answer<()> {
    match what {
        "networking" => nmcli(&["networking", "on"], 20).map(drop),
        "wifi" => nmcli(&["radio", "wifi", "on"], 20).map(drop),
        "again" => nmcli(&["connection", "up", "uuid", &used()?], 60).map(drop),
        "vpn" => vpn::stop_all(),
        "proxy" => proxy::set(&json!({ "mode": "off" })),
        "dns" => warden::ask(&json!({ "ask": "dns", "server": "" }), |_| ()).map(drop),
        "own-dns" => super::links::change(&used()?, &json!({ "dns": [] })),
        "public-dns" => super::links::change(&used()?, &json!({ "dns": ["1.1.1.1", "9.9.9.9"] })),
        _ => Err("Unknown request".into()),
    }
}
