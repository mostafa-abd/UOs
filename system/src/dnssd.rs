//! Asks the devices in the network what they offer: printers, scanners, computers that share
//! something. They answer all at once, by the rules of Bonjour, which every such device knows.
//! Nothing here runs or listens before somebody opens a list of them.

use crate::socket;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};
use std::os::fd::{AsRawFd, FromRawFd};
use std::path::Path;
use std::time::{Duration, Instant};

const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const PORT: u16 = 5353;
const DOORS: &str = "/run/universal-os-doors.sock";
const MOST: usize = 100;

const ADDRESS: u16 = 1;
const POINTER: u16 = 12;
const TEXT: u16 = 16;
const ADDRESS_6: u16 = 28;
const SERVICE: u16 = 33;

/// Something that a device offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// "_ipp._tcp"
    pub kind: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub address: IpAddr,
    pub about: HashMap<String, String>,
}

impl Offer {
    /// The address as a part of a link.
    pub fn place(&self) -> String {
        match self.address {
            IpAddr::V4(address) => format!("{address}:{}", self.port),
            IpAddr::V6(address) => format!("[{address}]:{}", self.port),
        }
    }

    pub fn say(&self, key: &str) -> &str {
        self.about.get(key).map(String::as_str).unwrap_or_default()
    }
}

/* ---------- The words on the wire ---------- */

/// A name is a list of parts, because a part can have a dot inside: "Room 2.1".
type Name = Vec<String>;

#[derive(Debug, Default, PartialEq)]
struct Known {
    pointers: HashSet<(Name, Name)>,
    services: HashMap<Name, (u16, Name)>,
    texts: HashMap<Name, HashMap<String, String>>,
    addresses: HashMap<Name, Vec<IpAddr>>,
}

fn read_name(bytes: &[u8], at: &mut usize) -> Option<Name> {
    let (mut name, mut place, mut jumps) = (Name::new(), *at, 0);
    loop {
        let size = usize::from(*bytes.get(place)?);
        match size {
            0 => {
                if jumps == 0 {
                    *at = place + 1;
                }
                return Some(name);
            }
            // The rest of the name was written before.
            0xc0..=0xff => {
                let to = (size & 0x3f) << 8 | usize::from(*bytes.get(place + 1)?);
                if jumps == 0 {
                    *at = place + 2;
                }
                jumps += 1;
                if jumps > 20 {
                    return None;
                }
                place = to;
            }
            1..=63 => {
                name.push(String::from_utf8_lossy(bytes.get(place + 1..place + 1 + size)?).into_owned());
                place += 1 + size;
            }
            _ => return None,
        }
        if name.len() > 20 {
            return None;
        }
    }
}

fn number(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]))
}

/// Names count the same in small and in capital letters.
fn plain(name: Name) -> Name {
    name.into_iter().map(|part| part.to_ascii_lowercase()).collect()
}

impl Known {
    fn read(&mut self, bytes: &[u8]) -> Option<()> {
        // Only answers. Questions of others mean nothing here.
        if number(bytes, 2)? & 0x8000 == 0 {
            return None;
        }
        let mut at = 12;
        for _ in 0..number(bytes, 4)? {
            read_name(bytes, &mut at)?;
            at += 4;
        }
        for _ in 0..number(bytes, 6)?.checked_add(number(bytes, 8)?)?.checked_add(number(bytes, 10)?)? {
            let name = read_name(bytes, &mut at)?;
            let (kind, size) = (number(bytes, at)?, usize::from(number(bytes, at + 8)?));
            at += 10;
            let data = bytes.get(at..at + size)?;
            let mut inside = at;
            match kind {
                POINTER => {
                    let to = read_name(bytes, &mut inside)?;
                    if self.pointers.len() < MOST {
                        self.pointers.insert((plain(name), to));
                    }
                }
                SERVICE if size > 6 => {
                    inside += 6;
                    let host = read_name(bytes, &mut inside)?;
                    self.services.insert(plain(name), (number(data, 4)?, plain(host)));
                }
                TEXT => {
                    self.texts.insert(plain(name), read_text(data));
                }
                ADDRESS if size == 4 => self.add(name, Ipv4Addr::new(data[0], data[1], data[2], data[3]).into()),
                ADDRESS_6 if size == 16 => self.add(name, Ipv6Addr::from(<[u8; 16]>::try_from(data).ok()?).into()),
                _ => {}
            }
            at += size;
        }
        Some(())
    }

    fn add(&mut self, name: Name, address: IpAddr) {
        let all = self.addresses.entry(plain(name)).or_default();
        if !all.contains(&address) && all.len() < 8 {
            all.push(address);
        }
    }

    /// The questions whose answers are still missing.
    fn missing(&self) -> Vec<(Name, u16)> {
        let mut all = Vec::new();
        for (_, name) in &self.pointers {
            match self.services.get(&plain(name.clone())) {
                None => all.extend([(name.clone(), SERVICE), (name.clone(), TEXT)]),
                Some((_, host)) if !self.addresses.contains_key(host) => all.push((host.clone(), ADDRESS)),
                Some(_) => {}
            }
        }
        all
    }

    fn offers(&self) -> Vec<Offer> {
        let mut offers: Vec<Offer> = self.pointers.iter().filter_map(|(kind, name)| {
            let key = plain(name.clone());
            let (port, host) = self.services.get(&key)?;
            // An address of IPv4 is preferred: the others often count only on one plug.
            let addresses = self.addresses.get(host)?;
            let is_good = |address: &&IpAddr| matches!(address, IpAddr::V4(four) if !four.is_loopback()) || matches!(address, IpAddr::V6(six) if (six.segments()[0] & 0xffc0) != 0xfe80);
            let address = addresses.iter().find(|address| address.is_ipv4()).or(addresses.iter().find(is_good))?;
            Some(Offer {
                kind: kind.get(..2)?.join("."), name: clean(name.first()?), host: host.join("."), port: *port, address: *address,
                about: self.texts.get(&key).cloned().unwrap_or_default(),
            })
        }).collect();
        offers.sort_by(|one, other| (&one.name, &one.kind).cmp(&(&other.name, &other.kind)));
        offers
    }
}

fn clean(name: &str) -> String {
    name.chars().filter(|letter| !letter.is_control()).take(80).collect()
}

/// "ty=Canon MG3600", each with its length before it.
fn read_text(mut data: &[u8]) -> HashMap<String, String> {
    let mut all = HashMap::new();
    while let Some((size, rest)) = data.split_first() {
        let Some(part) = rest.get(..usize::from(*size)) else { break };
        let part = String::from_utf8_lossy(part);
        if let Some((key, value)) = part.split_once('=') {
            all.entry(key.to_ascii_lowercase()).or_insert_with(|| clean(value));
        }
        data = &rest[usize::from(*size)..];
    }
    all
}

fn question(about: &[(Name, u16)]) -> Vec<u8> {
    let mut bytes = vec![0; 12];
    bytes[5] = about.len() as u8;
    for (name, kind) in about {
        for part in name {
            bytes.push(part.len().min(63) as u8);
            bytes.extend(part.bytes().take(63));
        }
        bytes.push(0);
        bytes.extend(kind.to_be_bytes());
        bytes.extend(1u16.to_be_bytes());
    }
    bytes
}

/* ---------- The network ---------- */

/// The plugs and antennas of this computer that are in a network, with their addresses.
pub fn plugs() -> Vec<(String, Ipv4Addr)> {
    let mut all = Vec::new();
    let mut first = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut first) } != 0 {
        return all;
    }
    let mut now = first;
    while let Some(one) = unsafe { now.as_ref() } {
        now = one.ifa_next;
        if one.ifa_addr.is_null() || i32::from(unsafe { (*one.ifa_addr).sa_family }) != libc::AF_INET {
            continue;
        }
        let name = unsafe { CStr::from_ptr(one.ifa_name) }.to_string_lossy().into_owned();
        let address = unsafe { (*one.ifa_addr.cast::<libc::sockaddr_in>()).sin_addr.s_addr };
        // Bridges and tunnels, which programs make, have no device behind them.
        if one.ifa_flags & libc::IFF_UP as u32 != 0 && Path::new("/sys/class/net").join(&name).join("device").exists() {
            all.push((name, Ipv4Addr::from(u32::from_be(address))));
        }
    }
    unsafe { libc::freeifaddrs(first) };
    all
}

fn listen() -> std::io::Result<UdpSocket> {
    let raw = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if raw < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let socket = unsafe { UdpSocket::from_raw_fd(raw) };
    let on: libc::c_int = 1;
    for option in [libc::SO_REUSEADDR, libc::SO_REUSEPORT] {
        unsafe { libc::setsockopt(raw, libc::SOL_SOCKET, option, (&raw const on).cast(), size_of::<libc::c_int>() as u32) };
    }
    let mut address = unsafe { std::mem::zeroed::<libc::sockaddr_in>() };
    (address.sin_family, address.sin_port) = (libc::AF_INET as u16, PORT.to_be());
    if unsafe { libc::bind(raw, (&raw const address).cast(), size_of::<libc::sockaddr_in>() as u32) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    socket.set_multicast_loop_v4(false)?;
    socket.set_multicast_ttl_v4(255)?;
    Ok(socket)
}

fn ask(socket: &UdpSocket, plugs: &[(String, Ipv4Addr)], about: &[(Name, u16)]) {
    for part in about.chunks(20) {
        let bytes = question(part);
        for (_, address) in plugs {
            let from = libc::in_addr { s_addr: u32::from(*address).to_be() };
            unsafe { libc::setsockopt(socket.as_raw_fd(), libc::IPPROTO_IP, libc::IP_MULTICAST_IF, (&raw const from).cast(), size_of::<libc::in_addr>() as u32) };
            let _ = socket.send_to(&bytes, (GROUP, PORT));
        }
    }
}

/// Asks for these kinds, such as "_ipp._tcp", and collects answers for a moment.
pub fn look(kinds: &[&str], time: Duration) -> Vec<Offer> {
    let plugs = plugs();
    if plugs.is_empty() {
        return Vec::new();
    }
    let door = |what: &str| {
        for (device, _) in &plugs {
            // Without the firewall of the image there is nothing to open.
            let _ = socket::ask(DOORS, &json!({ "ask": what, "device": device, "door": "look" }), |_| ());
        }
    };
    let Ok(socket) = listen() else { return Vec::new() };
    door("open");
    for (_, address) in &plugs {
        let _ = socket.join_multicast_v4(&GROUP, address);
    }
    let first: Vec<(Name, u16)> = kinds.iter().map(|kind| (kind.split('.').chain(["local"]).map(str::to_owned).collect(), POINTER)).collect();
    let (mut known, start, mut asked) = (Known::default(), Instant::now(), 0);
    let mut bytes = [0; 9000];
    while start.elapsed() < time {
        // At once, and two times more, because the first message often wakes a printer.
        if asked < 3 && start.elapsed() >= time * asked / 4 {
            ask(&socket, &plugs, &first);
            let missing = known.missing();
            if !missing.is_empty() {
                ask(&socket, &plugs, &missing);
            }
            asked += 1;
        }
        let _ = socket.set_read_timeout(Some(Duration::from_millis(100)));
        if let Ok((size, _)) = socket.recv_from(&mut bytes) {
            let _ = known.read(&bytes[..size]);
        }
    }
    door("close");
    let wanted: Vec<String> = kinds.iter().map(|kind| kind.to_ascii_lowercase()).collect();
    known.offers().into_iter().filter(|offer| wanted.contains(&offer.kind)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> Name {
        text.split('.').map(str::to_owned).collect()
    }

    /// An answer as a printer sends it, where names point back to those before.
    fn answer() -> Vec<u8> {
        let mut bytes = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 3];
        let head = |kind: u16, data: &[u8]| [&kind.to_be_bytes()[..], &[0, 1, 0, 0, 0, 120], &(data.len() as u16).to_be_bytes(), data].concat();
        bytes.extend(b"\x04_ipp\x04_tcp\x05local\0"); // at 12
        bytes.extend(head(POINTER, b"\x08Room 2.1\xc0\x0c"));
        let instance = [0xc0, (bytes.len() - 11) as u8];
        bytes.extend(instance);
        bytes.extend(head(SERVICE, b"\0\0\0\0\x02\x77\x03jet\xc0\x16"));
        let host = [0xc0, (bytes.len() - 6) as u8];
        bytes.extend(instance);
        bytes.extend(head(TEXT, b"\x09ty=Jet 30\x0crp=ipp/print\x04note"));
        bytes.extend(host);
        bytes.extend(head(ADDRESS, &[192, 168, 1, 9]));
        bytes
    }

    #[test]
    fn a_printer_introduces_itself() {
        let mut known = Known::default();
        known.read(&answer()).unwrap();
        let offers = known.offers();
        assert_eq!(offers.len(), 1);
        let offer = &offers[0];
        assert_eq!((offer.kind.as_str(), offer.name.as_str(), offer.host.as_str()), ("_ipp._tcp", "Room 2.1", "jet.local"));
        assert_eq!((offer.place(), offer.say("ty"), offer.say("rp")), ("192.168.1.9:631".into(), "Jet 30", "ipp/print"));
        assert!(known.missing().is_empty());
    }

    #[test]
    fn what_is_missing_is_asked_for() {
        let mut known = Known::default();
        known.pointers.insert((name("_ipp._tcp.local"), name("Jet._ipp._tcp.local")));
        assert_eq!(known.missing(), [(name("Jet._ipp._tcp.local"), SERVICE), (name("Jet._ipp._tcp.local"), TEXT)]);
        known.services.insert(name("jet._ipp._tcp.local"), (631, name("jet.local")));
        assert_eq!(known.missing(), [(name("jet.local"), ADDRESS)]);
        assert!(known.offers().is_empty());
    }

    #[test]
    fn broken_words_do_no_harm() {
        let good = answer();
        for end in 0..good.len() {
            let _ = Known::default().read(&good[..end]);
        }
        // A name that points to itself.
        assert_eq!(read_name(&[0xc0, 0], &mut 0), None);
        assert_eq!(Known::default().read(&question(&[(name("_ipp._tcp.local"), POINTER)])), None);
        assert!(read_text(&[200, 1]).is_empty());
    }

    #[test]
    fn a_question_is_written_as_the_rules_say() {
        let bytes = question(&[(name("_ipp._tcp.local"), POINTER)]);
        assert_eq!(&bytes[..12], [0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&bytes[12..], b"\x04_ipp\x04_tcp\x05local\0\0\x0c\0\x01");
    }
}
