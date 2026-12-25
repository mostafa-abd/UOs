//! Looks for computers and network disks that share folders. It only asks while somebody has the
//! place "Network" open. Apple computers, Linux and most network disks answer by the rules of
//! Bonjour, see dnssd.rs, and Windows computers by those of WS-Discovery.

use crate::dnssd;
use crate::socket;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::os::fd::FromRawFd;
use std::time::{Duration, Instant};

const GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
const PORT: u16 = 3702;
/// The answers come to the port that the firewall opens for a moment, the same as for dnssd.rs.
const DOOR: u16 = 5353;
const DOORS: &str = "/run/universal-os-doors.sock";
const TIME: Duration = Duration::from_millis(2500);

const KINDS: [(&str, &str); 4] = [("_smb._tcp", "smb"), ("_sftp-ssh._tcp", "sftp"), ("_webdavs._tcp", "https"), ("_webdav._tcp", "http")];

/// A number that no other question has.
fn number() -> String {
    let bytes = std::fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap_or_default();
    format!("urn:uuid:{}", bytes.trim())
}

fn letter(action: &str, to: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><soap:Envelope xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\" \
         xmlns:wsa=\"http://schemas.xmlsoap.org/ws/2004/08/addressing\" xmlns:wsd=\"http://schemas.xmlsoap.org/ws/2005/04/discovery\" \
         xmlns:wsdp=\"http://schemas.xmlsoap.org/ws/2006/02/devprof\"><soap:Header><wsa:To>{to}</wsa:To><wsa:Action>{action}</wsa:Action>\
         <wsa:MessageID>{}</wsa:MessageID><wsa:ReplyTo><wsa:Address>http://schemas.xmlsoap.org/ws/2004/08/addressing/role/anonymous</wsa:Address>\
         </wsa:ReplyTo></soap:Header><soap:Body>{body}</soap:Body></soap:Envelope>",
        number()
    )
}

/// What stands in the first element with this name, whatever stands before the colon.
fn inside<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let end = rest.find('>')?;
        let tag = rest[..end].split_whitespace().next()?.trim_end_matches('/');
        if tag.rsplit(':').next() == Some(name) && !tag.starts_with('/') {
            let body = &rest[end + 1..];
            return Some(body[..body.find('<')?].trim());
        }
    }
    None
}

/// Listens only at the address of one plug. So the answers come here, also when another program
/// uses the same port for Bonjour.
fn listen(plug: Ipv4Addr) -> std::io::Result<UdpSocket> {
    let raw = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if raw < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let socket = unsafe { UdpSocket::from_raw_fd(raw) };
    let on: libc::c_int = 1;
    unsafe { libc::setsockopt(raw, libc::SOL_SOCKET, libc::SO_REUSEADDR, (&raw const on).cast(), size_of::<libc::c_int>() as u32) };
    let mut address = unsafe { std::mem::zeroed::<libc::sockaddr_in>() };
    (address.sin_family, address.sin_port) = (libc::AF_INET as u16, DOOR.to_be());
    address.sin_addr.s_addr = u32::from(plug).to_be();
    if unsafe { libc::bind(raw, (&raw const address).cast(), size_of::<libc::sockaddr_in>() as u32) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let from = libc::in_addr { s_addr: u32::from(plug).to_be() };
    unsafe { libc::setsockopt(raw, libc::IPPROTO_IP, libc::IP_MULTICAST_IF, (&raw const from).cast(), size_of::<libc::in_addr>() as u32) };
    socket.set_nonblocking(true)?;
    Ok(socket)
}

/// The devices that answered: their number and where they tell more about themselves.
fn ask(plugs: &[(String, Ipv4Addr)]) -> Vec<(IpAddr, String, String)> {
    let sockets: Vec<UdpSocket> = plugs.iter().filter_map(|(_, address)| listen(*address).ok()).collect();
    if sockets.is_empty() {
        return Vec::new();
    }
    let probe = letter(
        "http://schemas.xmlsoap.org/ws/2005/04/discovery/Probe", "urn:schemas-xmlsoap-org:ws:2005:04:discovery",
        "<wsd:Probe><wsd:Types>wsdp:Device</wsd:Types></wsd:Probe>",
    );
    let send = || {
        for socket in &sockets {
            let _ = socket.send_to(probe.as_bytes(), (GROUP, PORT));
        }
    };
    let (start, mut seen, mut found, mut bytes) = (Instant::now(), HashSet::new(), Vec::new(), [0; 16_384]);
    send();
    let mut again = true;
    while start.elapsed() < TIME && found.len() < 60 {
        if again && start.elapsed() > TIME / 3 {
            again = false;
            send();
        }
        let Some((size, from)) = sockets.iter().find_map(|socket| socket.recv_from(&mut bytes).ok()) else {
            std::thread::sleep(Duration::from_millis(30));
            continue;
        };
        let text = String::from_utf8_lossy(&bytes[..size]);
        let is_computer = inside(&text, "Types").is_some_and(|types| types.contains("Computer"));
        if let (true, Some(id), Some(place)) = (is_computer, inside(&text, "Address"), inside(&text, "XAddrs")) {
            if seen.insert(id.to_owned()) {
                found.push((from.ip(), id.to_owned(), place.to_owned()));
            }
        }
    }
    found
}

/// Asks a Windows computer for its name. Only the one that answered is asked, wherever it points to.
fn name_of(address: IpAddr, id: &str, places: &str) -> Option<String> {
    let place = places.split_whitespace().find(|place| place.starts_with(&format!("http://{address}:")))?;
    let (host, path) = place.strip_prefix("http://")?.split_once('/')?;
    let port = host.rsplit(':').next()?.parse().ok()?;
    if !path.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_./".contains(&byte)) || id.contains(['<', '&']) {
        return None;
    }
    let mut stream = TcpStream::connect_timeout(&SocketAddr::new(address, port), Duration::from_secs(2)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let body = letter("http://schemas.xmlsoap.org/ws/2004/09/transfer/Get", id, "");
    let head = format!("POST /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/soap+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    stream.write_all(&[head.as_bytes(), body.as_bytes()].concat()).ok()?;
    let mut answer = Vec::new();
    let _ = stream.take(100_000).read_to_end(&mut answer);
    // "DESKTOP-7/Workgroup:HOME"
    let name = inside(&String::from_utf8_lossy(&answer), "Computer")?.split('/').next()?.to_owned();
    let is_name = (1..=63).contains(&name.len()) && !name.chars().any(|letter| letter.is_control() || "<>&\"/\\@:".contains(letter));
    is_name.then_some(name)
}

/// Everything that shares folders, each with its name and address.
pub fn all() -> Value {
    let mut found: BTreeMap<String, Value> = BTreeMap::new();
    let kinds: Vec<&str> = KINDS.iter().map(|(kind, _)| *kind).collect();
    for offer in dnssd::look(&kinds, TIME) {
        let Some((_, scheme)) = KINDS.iter().find(|(kind, _)| *kind == offer.kind) else { continue };
        let usual = match *scheme { "smb" => ":445", "sftp" => ":22", "https" => ":443", _ => ":80" };
        let place = offer.place();
        let place = place.strip_suffix(usual).unwrap_or(&place);
        let path = offer.say("path").trim_matches('/');
        let address = format!("{scheme}://{place}/{path}");
        found.insert(address.clone(), json!({ "name": offer.name, "address": address.trim_end_matches('/'), "kind": scheme }));
    }
    let plugs = dnssd::plugs();
    let door = |what: &str| {
        for (device, _) in &plugs {
            let _ = socket::ask(DOORS, &json!({ "ask": what, "device": device, "door": "look" }), |_| ());
        }
    };
    door("open");
    let computers = ask(&plugs);
    door("close");
    let names: Vec<_> = std::thread::scope(|scope| {
        let asked: Vec<_> = computers.iter().map(|(address, id, places)| (address, scope.spawn(move || name_of(*address, id, places)))).collect();
        asked.into_iter().map(|(address, name)| (*address, name.join().ok().flatten())).collect()
    });
    for (address, name) in names {
        let link = format!("smb://{address}/");
        let title = name.unwrap_or_else(|| address.to_string());
        found.entry(link).or_insert_with(|| json!({ "name": title, "address": format!("smb://{address}"), "kind": "smb" }));
    }
    let mut all: Vec<Value> = found.into_values().collect();
    all.sort_by_key(|one| one["name"].as_str().unwrap_or_default().to_lowercase());
    all.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_read() {
        let text = r#"<s:Envelope><s:Body><d:ProbeMatches><d:ProbeMatch><a:EndpointReference><a:Address>urn:uuid:1-2</a:Address></a:EndpointReference>
            <d:Types>wsdp:Device pub:Computer</d:Types><d:XAddrs>http://192.168.1.5:5357/1-2/</d:XAddrs></d:ProbeMatch></d:ProbeMatches></s:Body></s:Envelope>"#;
        assert_eq!(inside(text, "Address"), Some("urn:uuid:1-2"));
        assert_eq!(inside(text, "XAddrs"), Some("http://192.168.1.5:5357/1-2/"));
        assert_eq!(inside(text, "Computer"), None);
        assert_eq!(inside("<a:b", "b"), None);
    }

    #[test]
    fn a_letter_is_one_question() {
        let one = letter("Probe", "urn:x", "<a/>");
        assert_eq!((inside(&one, "Action"), inside(&one, "To")), (Some("Probe"), Some("urn:x")));
        assert_ne!(one, letter("Probe", "urn:x", "<a/>"));
    }

    #[test]
    fn a_computer_cannot_send_us_somewhere_else() {
        let address: IpAddr = "192.0.2.1".parse().unwrap();
        assert_eq!(name_of(address, "urn:x", "http://192.0.2.2:5357/x/"), None);
        assert_eq!(name_of(address, "urn:x", "http://192.0.2.1:5357/x\r\nEvil"), None);
    }
}
