//! The language of KDE Connect, which apps for Android, iPhone, Windows, macOS and Linux speak:
//! lines of JSON such as {"id":1,"type":"kdeconnect.ping","body":{}}.

use crate::mail::letter::clean;
use serde_json::{json, Value};
use std::net::IpAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Since 8, devices tell who they are only after the connection is encrypted.
pub const VERSION: u64 = 8;
pub const PORT: u16 = 1716;
pub const LAST_PORT: u16 = 1764;
pub const LONGEST_IDENTITY: usize = 8192;

/// What this computer understands, and what it sends.
const TAKES: [&str; 17] = [
    "battery", "clipboard", "clipboard.connect", "contacts.response_uids_timestamps", "contacts.response_vcards",
    "findmyphone.request", "mpris", "notification", "ping", "sftp", "share.request", "share.request.update", "sms.attachment_file",
    "sms.messages", "telephony", "notification.reply", "notification.action",
];
const SENDS: [&str; 18] = [
    "clipboard", "clipboard.connect", "contacts.request_all_uids_timestamps", "contacts.request_vcards_by_uid",
    "findmyphone.request", "mpris.request", "notification.action", "notification.reply", "notification.request", "ping",
    "sftp.request", "share.request", "share.request.update", "sms.request", "sms.request_attachment", "sms.request_conversation",
    "sms.request_conversations", "telephony.request_mute",
];

pub fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// `kind` is without the "kdeconnect." in front.
pub fn packet(kind: &str, body: Value) -> Value {
    json!({ "id": now().as_millis() as u64, "type": format!("kdeconnect.{kind}"), "body": body })
}

pub fn line_of(value: &Value) -> Vec<u8> {
    let mut line = value.to_string().into_bytes();
    line.push(b'\n');
    line
}

pub fn read(line: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Value>(line).ok().filter(|value| value["type"].is_string() && value["body"].is_object())
}

/// The type of a packet without the "kdeconnect." in front.
pub fn kind(packet: &Value) -> &str {
    let kind = packet["type"].as_str().unwrap_or_default();
    kind.strip_prefix("kdeconnect.").unwrap_or_default()
}

/// Numbers that some versions of the apps send as text.
pub fn number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_f64().filter(|number| *number >= 0.0).map(|number| number as u64)).or_else(|| value.as_str()?.parse().ok())
}

/// Text for one line, without letters that could trick the eye.
pub fn text(value: &Value, longest: usize) -> String {
    clean(value.as_str().unwrap_or_default(), longest)
}

/* ---------- Who is there ---------- */

#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    pub id: String,
    pub name: String,
    /// phone, tablet, laptop, desktop or tv
    pub kind: String,
    pub version: u64,
    /// What it understands, without the "kdeconnect." in front.
    pub takes: Vec<String>,
    pub sends: Vec<String>,
}

pub fn good_id(id: &str) -> bool {
    (32..=38).contains(&id.len()) && id.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"_-".contains(&letter))
}

/// The names that the other apps accept have at most 32 letters and none of these.
pub fn good_name(name: &str) -> String {
    let name: String = clean(name, 200).chars().filter(|letter| !"\"',;:.!?()[]<>".contains(*letter)).take(32).collect();
    name.trim().to_owned()
}

impl Identity {
    pub fn read(packet: &Value) -> Option<Identity> {
        let body = &packet["body"];
        let list = |key: &str| {
            let all = body[key].as_array().into_iter().flatten().filter_map(Value::as_str);
            all.filter_map(|name| name.strip_prefix("kdeconnect.")).take(100).map(|name| name.chars().take(60).collect()).collect()
        };
        let id = body["deviceId"].as_str().filter(|id| good_id(id) && kind(packet) == "identity")?;
        let name = Some(good_name(body["deviceName"].as_str()?)).filter(|name| !name.is_empty())?;
        let kinds = ["phone", "tablet", "laptop", "tv"];
        let kind = kinds.into_iter().find(|kind| body["deviceType"] == *kind).unwrap_or("desktop");
        Some(Identity {
            id: id.to_owned(), name, kind: kind.to_owned(), version: number(&body["protocolVersion"])?,
            takes: list("incomingCapabilities"), sends: list("outgoingCapabilities"),
        })
    }
}

/// How this computer introduces itself. `laptop` only decides about the picture on the other side.
pub fn introduce(id: &str, name: &str, laptop: bool) -> Value {
    let full = |list: &[&str]| list.iter().map(|kind| format!("kdeconnect.{kind}")).collect::<Vec<_>>();
    packet("identity", json!({
        "deviceId": id, "deviceName": name, "deviceType": if laptop { "laptop" } else { "desktop" }, "protocolVersion": VERSION,
        "incomingCapabilities": full(&TAKES), "outgoingCapabilities": full(&SENDS),
    }))
}

/// Addresses that exist only inside a home, a company or a hotspot. Others are not talked to.
pub fn is_near(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => address.is_private() || address.is_link_local(),
        IpAddr::V6(address) => match address.to_ipv4_mapped() {
            Some(address) => is_near(address.into()),
            None => matches!(address.segments()[0], 0xfe80..=0xfebf | 0xfc00..=0xfdff),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_introduce_themselves() {
        let id = "0123456789abcdef0123456789abcdef";
        let packet = introduce(id, "My Computer", true);
        let back = Identity::read(&read(&line_of(&packet)).unwrap()).unwrap();
        assert_eq!((back.id.as_str(), back.name.as_str(), back.kind.as_str(), back.version), (id, "My Computer", "laptop", 8));
        assert!(back.takes.iter().any(|kind| kind == "sms.messages") && back.sends.iter().any(|kind| kind == "sms.request"));
        // It has to fit into one packet of a network.
        assert!(line_of(&packet).len() < 1450, "{}", line_of(&packet).len());
    }

    #[test]
    fn bad_introductions_are_refused() {
        let good = introduce("0123456789abcdef0123456789abcdef", "A", false);
        for (key, value) in [("deviceId", json!("short")), ("deviceId", json!("../../../../../../../../../../etc")), ("deviceName", json!("...")), ("protocolVersion", json!(null))] {
            let mut bad = good.clone();
            bad["body"][key] = value;
            assert_eq!(Identity::read(&bad), None, "{key}");
        }
        assert_eq!(Identity::read(&packet("ping", good["body"].clone())), None);
        assert!(read(b"[1]").is_none() && read(b"{\"type\":1,\"body\":{}}").is_none());
    }

    #[test]
    fn names_are_made_harmless() {
        assert_eq!(good_name("  Mona's \u{202e}Phone (2)\n"), "Monas Phone 2");
        assert_eq!(number(&json!("12")), Some(12));
        assert_eq!(number(&json!(12.0)), Some(12));
        assert_eq!(number(&json!(-1)), None);
    }

    #[test]
    fn only_near_addresses_are_talked_to() {
        for (address, near) in [("192.168.1.7", true), ("10.42.0.1", true), ("8.8.8.8", false), ("127.0.0.1", false), ("fe80::1", true), ("2001:db8::1", false), ("::ffff:192.168.1.7", true)] {
            assert_eq!(is_near(address.parse().unwrap()), near, "{address}");
        }
    }
}
