//! Phones over Bluetooth. This works without an app on the phone, also with an iPhone: files,
//! messages (texts.rs) and calls (calls.rs). BlueZ does the work, and here it is asked over D-Bus.

use super::bus::{Arg, Bus, Message};
use super::calls::Call;
use super::hub::{Hub, Notice};
use super::store::{good_bluetooth, Linked};
use crate::mail::letter::clean_name;
use crate::run::Answer;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const BLUEZ: &str = "org.bluez";
const DEVICE: &str = "org.bluez.Device1";
const ADAPTER: &str = "org.bluez.Adapter1";
const OBEX: &str = "org.bluez.obex";
const TRANSFER: &str = "org.bluez.obex.Transfer1";
/// Where BlueZ asks this process whether something may happen.
const AGENT: &str = "/org/universalos/phone/agent";
/// What stands in the middle of the number of every known service.
const BASE: &str = "-0000-1000-8000-00805f9b34fb";
const PUSH: &str = "00001105";
const HANDS_FREE: &str = "0000111f";
const CONTACTS: &str = "0000112f";
const MESSAGES: &str = "00001132";

/// A phone as it is now. What is remembered of it is in store.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blue {
    pub path: String,
    pub name: String,
    pub is_phone: bool,
    pub paired: bool,
    pub connected: bool,
    pub battery: Option<u64>,
    services: Vec<String>,
}

impl Blue {
    fn has(&self, service: &str) -> bool {
        self.services.iter().any(|other| other.starts_with(service) && other.ends_with(BASE))
    }

    pub fn can(&self) -> Vec<&'static str> {
        let can = [("files", PUSH), ("calls", HANDS_FREE), ("contacts", CONTACTS), ("messages", MESSAGES)];
        can.into_iter().filter(|(_, service)| self.has(service)).map(|(name, _)| name).collect()
    }
}

#[derive(Default)]
pub struct Radio {
    pub system: Mutex<Option<Arc<Bus>>>,
    pub session: Mutex<Option<Arc<Bus>>>,
    /// By address.
    pub phones: Mutex<HashMap<String, Blue>>,
    adapter: Mutex<Option<(String, bool)>>,
    /// Until when the page looks for new phones.
    looks: Mutex<Option<Instant>>,
    /// Phones that the user said yes to, and that are not linked yet.
    accepted: Mutex<HashSet<String>>,
    /// Phones whose messages and contacts are being fetched, and the connection for it.
    pub sessions: Mutex<HashMap<String, String>>,
    pub calls: Mutex<Vec<Call>>,
    /// How files are doing: their state, and how much is through.
    transfers: (Mutex<HashMap<String, (String, u64)>>, Condvar),
    news: Mutex<Option<Sender<()>>>,
}

/// The number by which the page and the store know a phone.
pub fn id_of(address: &str) -> String {
    format!("bt-{}", address.replace(':', "").to_lowercase())
}

/// All devices that BlueZ knows, and the first radio of this computer with whether it is on.
fn read(objects: &Value) -> (HashMap<String, Blue>, Option<(String, bool)>) {
    let mut found = HashMap::new();
    let mut adapter = None;
    for (path, about) in objects.as_object().into_iter().flatten() {
        if let Some(radio) = about.get(ADAPTER) {
            adapter = adapter.or(Some((path.clone(), radio["Powered"] == true)));
        }
        let Some(device) = about.get(DEVICE) else { continue };
        let Some(address) = device["Address"].as_str().filter(|address| good_bluetooth(address)) else { continue };
        let name = super::packet::good_name(device["Alias"].as_str().unwrap_or_default());
        // The second five bits of the class say what a device is, and 2 is a phone.
        let class = device["Class"].as_u64().unwrap_or(0) >> 8 & 0x1f;
        found.insert(address.to_owned(), Blue {
            path: path.clone(), is_phone: device["Icon"] == "phone" || class == 2, paired: device["Paired"] == true, connected: device["Connected"] == true,
            battery: about["org.bluez.Battery1"]["Percentage"].as_u64(), name: if name.is_empty() { address.to_owned() } else { name },
            services: device["UUIDs"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_lowercase).collect(),
        });
    }
    (found, adapter)
}

/// BlueZ says why in its own words.
pub fn reason(error: &str) -> String {
    let known = [
        ("NotReady", "Bluetooth is off"),
        ("AuthenticationCanceled", "The phone ended the connection"),
        ("AuthenticationRejected", "The phone declined"),
        ("AuthenticationFailed", "The codes were not confirmed on both sides"),
        ("AuthenticationTimeout", "No one confirmed the code on the phone in time"),
        ("ConnectionAttemptFailed", "The phone cannot be reached. Is its Bluetooth on, and is it near?"),
        ("ServiceUnknown", "This part of the system is missing"),
        ("not answer in time", "The phone did not respond in time"),
    ];
    known.iter().find(|(part, _)| error.contains(part)).map_or_else(|| error.split_once(": ").map_or(error, |(_, words)| words).to_owned(), |(_, words)| (*words).to_owned())
}

impl Hub {
    pub fn system_bus(&self) -> Answer<Arc<Bus>> {
        self.radio.system.lock().unwrap().clone().ok_or_else(|| "Bluetooth does not respond".into())
    }

    pub fn session_bus(&self) -> Answer<Arc<Bus>> {
        self.radio.session.lock().unwrap().clone().ok_or_else(|| "Bluetooth does not respond".into())
    }

    /// Follows the phones for as long as this process runs.
    pub fn start_bluetooth(self: &Arc<Self>, system: Arc<Bus>, session: Option<Arc<Bus>>) {
        let (sender, news) = channel();
        *self.radio.news.lock().unwrap() = Some(sender.clone());
        let hub = Arc::clone(self);
        system.serve(AGENT, move |message| hub.asked_by_bluez(message));
        let rules = [
            "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'",
            "type='signal',sender='org.bluez',interface='org.freedesktop.DBus.ObjectManager'",
            "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.bluez'",
        ];
        let heard = system.listen(&rules, move |message| {
            // Not the strength of every radio around.
            let is_noise = message.member == "PropertiesChanged" && message.body.get(1).and_then(Value::as_object).is_some_and(|changed| changed.keys().all(|key| key == "RSSI" || key == "TxPower"));
            if (message.path == "/" || message.path.starts_with("/org/bluez") || message.member == "NameOwnerChanged") && !is_noise {
                let _ = sender.send(());
            }
        });
        if let Err(reason) = heard {
            return eprintln!("Bluetooth is not followed: {reason}");
        }
        *self.radio.system.lock().unwrap() = Some(system);
        if let Some(session) = session {
            self.follow_transfers(&session);
            *self.radio.session.lock().unwrap() = Some(session);
        }
        self.start_calls();
        let hub = Arc::clone(self);
        std::thread::spawn(move || loop {
            hub.refresh_bluetooth();
            match news.recv_timeout(Duration::from_secs(10)) {
                // Many small changes belong together.
                Ok(()) => while !matches!(news.recv_timeout(Duration::from_millis(300)), Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected)) {},
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        });
    }

    fn refresh_bluetooth(self: &Arc<Self>) {
        let Ok(system) = self.system_bus() else { return };
        let is_open = self.radio.looks.lock().unwrap().is_some_and(|until| until > Instant::now());
        if !is_open && self.radio.looks.lock().unwrap().take().is_some() {
            self.stop_looking(&system);
        }
        // Asking would start it, also where there is no radio at all.
        let objects = if system.has(BLUEZ) { system.objects(BLUEZ, "/").unwrap_or_default() } else { Value::Null };
        let (found, adapter) = read(&objects);
        let before = std::mem::replace(&mut *self.radio.phones.lock().unwrap(), found.clone());
        let accepted: Vec<String> = self.radio.accepted.lock().unwrap().iter().filter(|address| found.get(*address).is_some_and(|phone| phone.paired)).cloned().collect();
        for address in accepted {
            self.radio.accepted.lock().unwrap().remove(&address);
            if let Err(reason) = self.keep_phone(&address, &found[&address]) {
                eprintln!("A phone was not linked: {reason}");
            }
        }
        let list: Vec<Value> = if is_open {
            let shown = found.iter().filter(|(address, phone)| phone.is_phone && self.linked(&id_of(address)).is_none());
            shown.map(|(address, phone)| json!({ "address": address, "name": phone.name, "paired": phone.paired })).collect()
        } else {
            Vec::new()
        };
        *self.radio.adapter.lock().unwrap() = adapter.clone();
        self.show("radio", json!({ "there": adapter.is_some(), "on": adapter.is_some_and(|(_, on)| on), "looks": is_open, "found": list }));
        for device in self.store().devices {
            let Some(address) = &device.bluetooth else { continue };
            let is_here = |phones: &HashMap<String, Blue>| phones.get(address).is_some_and(|phone| phone.connected && phone.paired);
            match (is_here(&before), is_here(&found)) {
                (_, true) => self.begin_texts(&device, address),
                (true, false) => {
                    self.radio.sessions.lock().unwrap().remove(address);
                    self.end_talk(&device.id);
                }
                (false, false) => {}
            }
        }
        if before != found {
            self.changed();
        }
    }

    /// The device with its state over Bluetooth.
    pub fn blue(&self, device: &Linked) -> Option<Blue> {
        self.radio.phones.lock().unwrap().get(device.bluetooth.as_ref()?).filter(|phone| phone.paired).cloned()
    }

    /// A linked phone that is connected over Bluetooth and may do this.
    pub fn blue_partner(&self, id: &str, ability: &str) -> Answer<(Linked, String)> {
        let device = self.linked(id).ok_or("This device is not linked")?;
        let address = device.bluetooth.clone().ok_or("This device is not linked over Bluetooth")?;
        if !device.may(ability) {
            return Err("This is turned off for this device".into());
        }
        Ok((device, address))
    }

    /* ---------- Finding and linking ---------- */

    /// The page shows how a phone is added. It says so again every now and then.
    pub fn look_for_phones(&self) -> Answer<Value> {
        let system = self.system_bus()?;
        let (path, is_on) = self.radio.adapter.lock().unwrap().clone().ok_or("This computer has no Bluetooth")?;
        if !is_on {
            return Err("Bluetooth is off".into());
        }
        let is_new = self.radio.looks.lock().unwrap().replace(Instant::now() + Duration::from_secs(40)).is_none();
        if is_new {
            let _ = system.call(BLUEZ, "/org/bluez", "org.bluez.AgentManager1", "RegisterAgent", &[Arg::path(AGENT), "DisplayYesNo".into()], 10);
            let _ = system.call(BLUEZ, "/org/bluez", "org.bluez.AgentManager1", "RequestDefaultAgent", &[Arg::path(AGENT)], 10);
            // Phones show this computer in their own list, so it also works from there.
            let _ = system.set(BLUEZ, &path, ADAPTER, "DiscoverableTimeout", Arg::U32(180));
            let _ = system.set(BLUEZ, &path, ADAPTER, "Discoverable", Arg::Bool(true));
            system.call(BLUEZ, &path, ADAPTER, "StartDiscovery", &[], 10).map_err(|error| reason(&error))?;
            self.look_again();
        }
        Ok(Value::Null)
    }

    pub fn end_look_for_phones(&self) {
        let mut looks = self.radio.looks.lock().unwrap();
        if looks.is_some() {
            *looks = Some(Instant::now());
        }
        drop(looks);
        self.look_again();
    }

    fn look_again(&self) {
        if let Some(news) = self.radio.news.lock().unwrap().as_ref() {
            let _ = news.send(());
        }
    }

    fn stop_looking(&self, system: &Bus) {
        let Some((path, _)) = self.radio.adapter.lock().unwrap().clone() else { return };
        let _ = system.call(BLUEZ, &path, ADAPTER, "StopDiscovery", &[], 10);
        let _ = system.set(BLUEZ, &path, ADAPTER, "Discoverable", Arg::Bool(false));
        let _ = system.call(BLUEZ, "/org/bluez", "org.bluez.AgentManager1", "UnregisterAgent", &[Arg::path(AGENT)], 10);
    }

    /// Links a phone that was found. The code has to be the same on both.
    pub fn link_phone(self: &Arc<Self>, address: &str) -> Answer<Value> {
        let phone = self.radio.phones.lock().unwrap().get(address).cloned().ok_or("This phone is no longer available")?;
        let system = self.system_bus()?;
        if !phone.paired {
            system.call(BLUEZ, &phone.path, DEVICE, "Pair", &[], 70).map_err(|error| reason(&error))?;
        }
        self.keep_phone(address, &phone)?;
        // The phone may take a moment until it lets this computer in.
        let connected = system.call(BLUEZ, &phone.path, DEVICE, "Connect", &[], 40);
        self.look_again();
        connected.map(|_| Value::Null).map_err(|error| format!("{} is linked, but did not connect: {}", phone.name, reason(&error)))
    }

    fn keep_phone(self: &Arc<Self>, address: &str, phone: &Blue) -> Answer<()> {
        let id = id_of(address);
        if self.linked(&id).is_some() {
            return Ok(());
        }
        let device = Linked {
            id: id.clone(), name: phone.name.clone(), kind: "phone".into(), version: 0, certificate: Vec::new(), off: Vec::new(), address: None,
            bluetooth: Some(address.to_owned()),
        };
        self.with_store(|store| {
            store.devices.push(device);
            ((), true)
        })?;
        // From now on it may connect by itself when it is near.
        let _ = self.system_bus()?.set(BLUEZ, &phone.path, DEVICE, "Trusted", Arg::Bool(true));
        self.desk.event(json!({ "linked": { "device": id, "name": phone.name } }));
        self.changed();
        Ok(())
    }

    /// Connects a phone that was linked before.
    pub fn connect_phone(&self, id: &str) -> Answer<Value> {
        let (_, address) = self.blue_partner(id, "")?;
        let phone = self.radio.phones.lock().unwrap().get(&address).cloned().ok_or("Bluetooth is off")?;
        self.system_bus()?.call(BLUEZ, &phone.path, DEVICE, "Connect", &[], 40).map(|_| Value::Null).map_err(|error| reason(&error))
    }

    /// The phone is forgotten here and has to be linked again.
    pub fn remove_phone(&self, address: &str) {
        let phone = self.radio.phones.lock().unwrap().get(address).cloned();
        let adapter = self.radio.adapter.lock().unwrap().clone();
        if let (Some(phone), Some((adapter, _)), Ok(system)) = (phone, adapter, self.system_bus()) {
            let _ = system.call(BLUEZ, &adapter, ADAPTER, "RemoveDevice", &[Arg::Path(phone.path)], 15);
        }
        self.radio.sessions.lock().unwrap().remove(address);
    }

    /// BlueZ asks whether a phone may be linked.
    fn asked_by_bluez(self: &Arc<Self>, message: &Message) -> Answer<Vec<Arg>> {
        let rejected = || Err("org.bluez.Error.Rejected".to_owned());
        let path = message.text(0);
        let found = self.radio.phones.lock().unwrap().iter().find(|(_, phone)| phone.path == path).map(|(address, phone)| (address.clone(), phone.clone()));
        match message.member.as_str() {
            "Release" => Ok(Vec::new()),
            "Cancel" => {
                self.forget_question("blue");
                Ok(Vec::new())
            }
            "RequestConfirmation" | "RequestAuthorization" => {
                let (address, name) = found.map_or_else(|| {
                    // It is so new that it was not read yet.
                    let address = path.rsplit("dev_").next().unwrap_or_default().replace('_', ":");
                    (address.clone(), address)
                }, |(address, phone)| (address, phone.name));
                if !good_bluetooth(&address) {
                    return rejected();
                }
                let code = message.body.get(1).and_then(Value::as_u64).map(|code| format!("{code:06}"));
                let text = code.as_ref().map_or_else(|| "Only allow this if it is your phone.".to_owned(), |code| format!("Only allow this if {name} also shows the code {code}."));
                let notice = Notice::new("blue", format!("Link with {name}?"), text).with("yes", "Link").with("no", "Decline");
                let yes = self.ask("blue", json!({ "kind": "blue", "name": name, "code": code }), notice, Duration::from_secs(55));
                if yes != Some(true) {
                    return rejected();
                }
                self.radio.accepted.lock().unwrap().insert(address);
                Ok(Vec::new())
            }
            // Music, calls and files of a phone that the user linked, and of nobody else.
            "AuthorizeService" => {
                let is_known = found.is_some_and(|(address, _)| self.linked(&id_of(&address)).is_some() || self.radio.accepted.lock().unwrap().contains(&address));
                if is_known { Ok(Vec::new()) } else { rejected() }
            }
            _ => rejected(),
        }
    }

    /* ---------- Files ---------- */

    fn follow_transfers(self: &Arc<Self>, session: &Arc<Bus>) {
        let hub = Arc::clone(self);
        let rules = [
            "type='signal',sender='org.bluez.obex',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',arg0='org.bluez.obex.Transfer1'",
            "type='signal',sender='org.bluez.obex',interface='org.freedesktop.DBus.ObjectManager',member='InterfacesAdded'",
            "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.bluez.obex'",
        ];
        let heard = session.listen(&rules, move |message| {
            if message.member == "NameOwnerChanged" && message.text(0) == OBEX {
                // Without it no file comes in, so it learns again who is asked.
                if message.text(2).is_empty() {
                    hub.radio.sessions.lock().unwrap().clear();
                }
                return;
            }
            if message.member == "InterfacesAdded" && message.body.get(1).is_some_and(|added| added.get("org.bluez.obex.Message1").is_some()) {
                return hub.hear_text(message.text(0));
            }
            if message.member != "PropertiesChanged" || message.text(0) != TRANSFER {
                return;
            }
            let changed = message.body.get(1).cloned().unwrap_or_default();
            let mut transfers = hub.radio.transfers.0.lock().unwrap();
            if transfers.len() > 200 {
                transfers.clear();
            }
            let entry = transfers.entry(message.path.clone()).or_default();
            if let Some(state) = changed["Status"].as_str() {
                entry.0 = state.to_owned();
            }
            entry.1 = changed["Transferred"].as_u64().unwrap_or(entry.1);
            drop(transfers);
            hub.radio.transfers.1.notify_all();
        });
        if let Err(reason) = heard {
            eprintln!("Files over Bluetooth are not followed: {reason}");
        }
    }

    /// Waits until a file is through. `on_step` hears how much is, and can stop it.
    pub fn wait_transfer(&self, path: &str, seconds: u64, mut on_step: impl FnMut(u64) -> bool) -> Answer<()> {
        let mut quiet = Instant::now();
        let mut last = 0;
        let mut transfers = self.radio.transfers.0.lock().unwrap();
        loop {
            let (state, done) = transfers.get(path).cloned().unwrap_or_default();
            match state.as_str() {
                "complete" => {
                    transfers.remove(path);
                    return Ok(());
                }
                "error" => {
                    transfers.remove(path);
                    return Err("The phone ended the connection".into());
                }
                _ => {}
            }
            if done != last {
                (last, quiet) = (done, Instant::now());
            }
            if !on_step(done) {
                drop(transfers);
                let _ = self.session_bus()?.call(OBEX, path, TRANSFER, "Cancel", &[], 10);
                return Err("Stopped".into());
            }
            if quiet.elapsed() > Duration::from_secs(seconds) {
                return Err("The phone did not respond in time".into());
            }
            transfers = self.radio.transfers.1.wait_timeout(transfers, Duration::from_millis(500)).unwrap().0;
        }
    }

    /// A connection for one kind of thing: "opp" for files, "pbap" for contacts, "map" for messages.
    pub fn obex(&self, address: &str, kind: &str) -> Answer<String> {
        let args = [address.into(), Arg::Map(vec![("Target", kind.into())])];
        let answer = self.session_bus()?.call(OBEX, "/org/bluez/obex", "org.bluez.obex.Client1", "CreateSession", &args, 45).map_err(|error| reason(&error))?;
        answer.first().and_then(Value::as_str).map(str::to_owned).ok_or_else(|| "The phone did not respond".into())
    }

    pub fn end_obex(&self, session: &str) {
        if let Ok(bus) = self.session_bus() {
            let _ = bus.call(OBEX, "/org/bluez/obex", "org.bluez.obex.Client1", "RemoveSession", &[Arg::path(session)], 10);
        }
    }

    /// Sends files over Bluetooth, one after the other.
    pub fn send_over_bluetooth(self: &Arc<Self>, id: &str, files: Vec<super::transfer::Outgoing>) -> Answer<Value> {
        let (device, address) = self.blue_partner(id, "files").inspect_err(|_| self.drop_files(&files))?;
        let moves: Vec<_> = files.iter().map(|file| self.begin_move(&device.name, &file.name, true, Some(file.size))).collect();
        let hub = Arc::clone(self);
        std::thread::spawn(move || {
            let mut session = Err("Nothing was sent".to_owned());
            for (at, (file, moved)) in files.iter().zip(&moves).enumerate() {
                if at == 0 {
                    session = hub.obex(&address, "opp");
                }
                let result = session.clone().and_then(|session| {
                    let path = file.path(&hub.folder);
                    let answer = hub.session_bus()?.call(OBEX, &session, "org.bluez.obex.ObjectPush1", "SendFile", &[Arg::Text(path.to_string_lossy().into_owned())], 60);
                    let answer = answer.map_err(|error| reason(&error))?;
                    let transfer = answer.first().and_then(Value::as_str).ok_or("The phone did not respond")?.to_owned();
                    // The user of the phone has to say yes first.
                    hub.wait_transfer(&transfer, 90, |done| {
                        moved.set_done(done);
                        hub.changed();
                        !moved.is_stopped()
                    })
                });
                moved.end(&result);
                hub.changed();
            }
            if let Ok(session) = session {
                hub.end_obex(&session);
            }
            hub.drop_files(&files);
            if let Some(reason) = moves.iter().find_map(|moved| moved.problem()) {
                hub.desk.tell(Notice::new(format!("sent:{}", device.id), format!("Not all files were sent to {}", device.name), reason));
            }
        });
        Ok(Value::Null)
    }

    /// Says that files that phones send come here.
    pub fn take_files_over_bluetooth(self: &Arc<Self>) -> Answer<()> {
        let session = self.session_bus()?;
        let hub = Arc::clone(self);
        session.serve(AGENT, move |message| match message.member.as_str() {
            "AuthorizePush" => hub.asked_by_obex(message.text(0)),
            "Cancel" => {
                hub.forget_question("push");
                Ok(Vec::new())
            }
            _ => Ok(Vec::new()),
        });
        match session.call(OBEX, "/org/bluez/obex", "org.bluez.obex.AgentManager1", "RegisterAgent", &[Arg::path(AGENT)], 20) {
            Err(error) if !error.contains("AlreadyExists") => Err(reason(&error)),
            _ => Ok(()),
        }
    }

    fn asked_by_obex(self: &Arc<Self>, transfer: &str) -> Answer<Vec<Arg>> {
        const REJECTED: &str = "org.bluez.obex.Error.Rejected";
        let session = self.session_bus()?;
        let about = session.all(OBEX, transfer, TRANSFER)?;
        let sender = about["Session"].as_str().and_then(|path| session.get(OBEX, path, "org.bluez.obex.Session1", "Destination").ok());
        let device = sender.as_ref().and_then(Value::as_str).and_then(|address| self.linked(&id_of(address)));
        // Only from a phone that is linked, and even then only with a yes.
        let device = device.filter(|device| device.may("files")).ok_or(REJECTED)?;
        let name = clean_name(about["Name"].as_str().unwrap_or("File"));
        let size = about["Size"].as_u64().filter(|size| *size > 0);
        let notice = Notice::new("push", format!("{} wants to send you something", device.name), &name).with("yes", "Accept").with("no", "Decline");
        let question = json!({ "kind": "files", "name": device.name, "files": [name], "count": 1, "size": size });
        if self.ask("push", question, notice, Duration::from_secs(50)) != Some(true) {
            return Err(REJECTED.into());
        }
        let (file, path, _) = self.new_file()?;
        let moved = self.begin_move(&device.name, &name, false, size);
        let (hub, transfer) = (Arc::clone(self), transfer.to_owned());
        std::thread::spawn(move || {
            let result = hub.wait_transfer(&transfer, 60, |done| {
                moved.set_done(done);
                hub.changed();
                !moved.is_stopped()
            });
            if let Err(reason) = result {
                let _ = std::fs::remove_file(hub.folder.join(&file));
                moved.end(&Err(reason));
                hub.changed();
                hub.tell_arrived(&moved);
            } else {
                hub.hand_over(&moved, &file, &device.name);
            }
        });
        Ok(vec![Arg::Text(path.to_string_lossy().into_owned())])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_are_told_from_other_devices() {
        let objects = json!({
            "/org/bluez/hci0": { "org.bluez.Adapter1": { "Powered": true } },
            "/org/bluez/hci0/dev_AA_BB_CC_00_11_22": {
                "org.bluez.Device1": {
                    "Address": "AA:BB:CC:00:11:22", "Alias": "Mona's iPhone", "Class": 0x7a020c, "Paired": true, "Connected": true,
                    "UUIDs": ["0000111F-0000-1000-8000-00805F9B34FB", "00001132-0000-1000-8000-00805f9b34fb", "00001105-0000-0000-0000-000000000000"],
                },
                "org.bluez.Battery1": { "Percentage": 80 },
            },
            "/org/bluez/hci0/dev_AA_BB_CC_00_11_33": { "org.bluez.Device1": { "Address": "AA:BB:CC:00:11:33", "Alias": "Mouse", "Icon": "input-mouse", "Paired": true } },
            "/x": { "org.bluez.Device1": { "Address": "--help" } },
        });
        let (found, adapter) = read(&objects);
        assert_eq!(adapter, Some(("/org/bluez/hci0".into(), true)));
        assert_eq!(found.len(), 2);
        let phone = &found["AA:BB:CC:00:11:22"];
        assert!(phone.is_phone && phone.connected && !found["AA:BB:CC:00:11:33"].is_phone);
        assert_eq!((phone.battery, phone.can()), (Some(80), vec!["calls", "messages"]));
        assert_eq!(id_of("AA:BB:CC:00:11:22"), "bt-aabbcc001122");
        assert_eq!(read(&Value::Null).1, None);
    }

    #[test]
    fn reasons_are_plain() {
        assert_eq!(reason("org.bluez.Error.AuthenticationFailed: Authentication Failed"), "The codes were not confirmed on both sides");
        assert_eq!(reason("org.bluez.Error.Failed: br-connection-busy"), "br-connection-busy");
    }
}
