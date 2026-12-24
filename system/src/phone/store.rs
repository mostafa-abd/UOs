//! What is remembered: the linked devices, what each of them may do, and the networks in which
//! others can find this computer. One file that only the user can read.

use super::keys::{from_hex, hex, write};
use super::packet::{good_id, good_name, number};
use crate::run::Answer;
use serde_json::{json, Value};
use std::net::IpAddr;
use std::path::{Path, PathBuf};

/// What a device can do together with this computer. Each can be turned off for each device.
pub const ABILITIES: [&str; 9] = ["files", "clipboard", "notifications", "messages", "calls", "contacts", "media", "browse", "find"];

#[derive(Clone, Debug, PartialEq)]
pub struct Linked {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// The version of its language. A lower one later means that somebody else pretends to be it.
    pub version: u64,
    pub certificate: Vec<u8>,
    pub off: Vec<String>,
    /// Where it was last.
    pub address: Option<IpAddr>,
    /// Its address for calls over Bluetooth, "AA:BB:CC:DD:EE:FF".
    pub bluetooth: Option<String>,
}

/// A network that the user called their own. The number is the one of NetworkManager.
#[derive(Clone, Debug, PartialEq)]
pub struct Trusted {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Store {
    /// How others see this computer. Empty means that the user chose none.
    pub name: String,
    pub devices: Vec<Linked>,
    pub networks: Vec<Trusted>,
    /// Whether anybody nearby can offer files. Each offer is still asked about.
    pub nearby: bool,
}

pub fn good_bluetooth(address: &str) -> bool {
    address.len() == 17 && address.split(':').count() == 6 && address.split(':').all(|part| part.len() == 2 && part.bytes().all(|letter| letter.is_ascii_hexdigit()))
}

fn texts(value: &Value) -> impl Iterator<Item = &str> {
    value.as_array().into_iter().flatten().filter_map(Value::as_str)
}

impl Linked {
    fn read(value: &Value) -> Option<Linked> {
        let text = |key: &str| value[key].as_str();
        let bluetooth = text("bluetooth").filter(|address| good_bluetooth(address)).map(str::to_owned);
        // A phone over Bluetooth has the key that BlueZ keeps, and none here.
        let is_blue = bluetooth.as_ref().is_some_and(|address| text("id") == Some(&super::bluetooth::id_of(address)));
        Some(Linked {
            id: text("id").filter(|id| is_blue || good_id(id))?.to_owned(),
            name: Some(good_name(text("name")?)).filter(|name| !name.is_empty())?,
            kind: text("kind")?.to_owned(),
            version: number(&value["version"])?,
            certificate: from_hex(text("certificate")?).filter(|certificate| is_blue != !certificate.is_empty())?,
            off: texts(&value["off"]).filter(|name| ABILITIES.contains(name)).map(str::to_owned).collect(),
            address: text("address").and_then(|address| address.parse().ok()),
            bluetooth,
        })
    }

    fn show(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "kind": self.kind, "version": self.version, "certificate": hex(&self.certificate),
            "off": self.off, "address": self.address.map(|address| address.to_string()), "bluetooth": self.bluetooth,
        })
    }

    pub fn may(&self, ability: &str) -> bool {
        !self.off.iter().any(|off| off == ability)
    }
}

impl Store {
    fn read(value: &Value) -> Store {
        let list = |key: &str| value[key].as_array().into_iter().flatten();
        Store {
            name: good_name(value["name"].as_str().unwrap_or_default()),
            devices: list("devices").filter_map(Linked::read).collect(),
            networks: list("networks").filter_map(|network| Some(Trusted { id: network["id"].as_str()?.to_owned(), name: network["name"].as_str()?.to_owned() })).collect(),
            nearby: value["nearby"].as_bool().unwrap_or(false),
        }
    }

    pub fn load(folder: &Path) -> Store {
        let text = std::fs::read(file(folder)).unwrap_or_default();
        Store::read(&serde_json::from_slice(&text).unwrap_or_default())
    }

    pub fn save(&self, folder: &Path) -> Answer<()> {
        let networks: Vec<Value> = self.networks.iter().map(|network| json!({ "id": network.id, "name": network.name })).collect();
        let value = json!({
            "name": self.name, "devices": self.devices.iter().map(Linked::show).collect::<Vec<_>>(), "networks": networks,
            "nearby": self.nearby,
        });
        write(&file(folder), value.to_string().as_bytes())
    }

    pub fn device(&self, id: &str) -> Option<&Linked> {
        self.devices.iter().find(|device| device.id == id)
    }

    pub fn device_mut(&mut self, id: &str) -> Option<&mut Linked> {
        self.devices.iter_mut().find(|device| device.id == id)
    }

    pub fn trusts(&self, network: &str) -> bool {
        self.networks.iter().any(|known| known.id == network)
    }

    /// Whether anything has to run while the app is closed.
    pub fn is_needed(&self) -> bool {
        !self.devices.is_empty() || self.nearby
    }
}

fn file(folder: &Path) -> PathBuf {
    folder.join("devices.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_comes_back() {
        let folder = std::env::temp_dir().join(format!("uos-phone-store-{}", std::process::id()));
        super::super::keys::prepare(&folder).unwrap();
        assert_eq!(Store::load(&folder), Store::default());
        let device = Linked {
            id: "a".repeat(32), name: "Phone".into(), kind: "phone".into(), version: 8, certificate: vec![1, 2], off: vec!["calls".into()],
            address: Some("192.168.1.7".parse().unwrap()), bluetooth: None,
        };
        let blue = Linked {
            id: "bt-aabbcc001122".into(), name: "Other phone".into(), version: 0, certificate: Vec::new(), off: Vec::new(), address: None,
            bluetooth: Some("AA:BB:CC:00:11:22".into()), ..device.clone()
        };
        assert!(device.may("files") && !device.may("calls"));
        let store = Store {
            name: "Desk".into(), devices: vec![device, blue], networks: vec![Trusted { id: "n".into(), name: "Home".into() }], nearby: true,
        };
        store.save(&folder).unwrap();
        assert_eq!(Store::load(&folder), store);
        assert!(store.trusts("n") && !store.trusts("m") && store.is_needed());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn broken_entries_are_left_out() {
        let phone = |id: &str, certificate: &str, bluetooth: &str| json!({ "id": id, "name": "Phone", "kind": "phone", "version": 8, "certificate": certificate, "bluetooth": bluetooth });
        let devices = json!([
            { "id": "x" }, 7, phone(&"a".repeat(32), "", ""), phone("bt-aabbcc001122", "", "--help"), phone("bt-aabbcc001133", "", "AA:BB:CC:00:11:22"),
            phone("bt-aabbcc001122", "00", "AA:BB:CC:00:11:22"),
        ]);
        let store = Store::read(&json!({ "devices": devices, "networks": [1] }));
        assert_eq!((store.devices.len(), store.networks.len()), (0, 0));
    }
}
