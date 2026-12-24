//! The networks this computer is in, from NetworkManager, which tells when they change.

use super::bus::Bus;
use super::hub::Network;
use serde_json::Value;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;

const MANAGER: &str = "org.freedesktop.NetworkManager";
const TOP: &str = "/org/freedesktop/NetworkManager";
/// The name of the connection when this computer is the hotspot. See hotspot.rs.
pub const HOTSPOT: &str = "Universal OS Hotspot";

fn read(bus: &Bus, path: &str) -> Option<Network> {
    let about = bus.all(MANAGER, path, "org.freedesktop.NetworkManager.Connection.Active").ok()?;
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let kind = match (about["Type"].as_str()?, about["Id"].as_str()?) {
        ("802-11-wireless", HOTSPOT) => "hotspot",
        ("802-11-wireless", _) => "wifi",
        ("802-3-ethernet", _) => "wired",
        ("bluetooth", _) => "other",
        // The ways of Android, of tunnels and of virtual computers lead to nobody's phone.
        _ => return None,
    };
    if about["State"] != 2 {
        return None;
    }
    let device = bus.get(MANAGER, about["Devices"][0].as_str()?, "org.freedesktop.NetworkManager.Device", "Interface").ok()?;
    let addresses = bus.get(MANAGER, about["Ip4Config"].as_str()?, "org.freedesktop.NetworkManager.IP4Config", "AddressData").ok()?;
    let first = addresses.as_array()?.first()?;
    Some(Network {
        id: text(&about["Uuid"]), name: text(&about["Id"]), device: text(&device), kind: kind.to_owned(), address: first["address"].as_str()?.parse().ok()?,
        prefix: first["prefix"].as_u64().and_then(|prefix| u8::try_from(prefix).ok())?,
    })
}

pub fn list(bus: &Bus) -> Vec<Network> {
    let active = bus.get(MANAGER, TOP, MANAGER, "ActiveConnections").unwrap_or_default();
    active.as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(|path| read(bus, path)).collect()
}

/// Tells about the networks now and after every change, as long as this process runs.
pub fn follow(bus: &Arc<Bus>, mut tell: impl FnMut(Vec<Network>)) {
    let (sender, changes) = channel();
    let rule = |of: &str| format!("type='signal',sender='{MANAGER}',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='{of}'");
    let rules = [rule(MANAGER), rule("org.freedesktop.NetworkManager.Connection.Active"), rule("org.freedesktop.NetworkManager.IP4Config")];
    let result = bus.listen(&rules.each_ref().map(String::as_str), move |message| {
        if message.path.starts_with(TOP) {
            let _ = sender.send(());
        }
    });
    if let Err(reason) = result {
        eprintln!("Changes of the network are not noticed: {reason}");
    }
    tell(list(bus));
    while changes.recv().is_ok() {
        // One network makes many small changes until it is there.
        while !matches!(changes.recv_timeout(Duration::from_millis(400)), Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected)) {}
        tell(list(bus));
    }
}
