//! The devices around this computer: who is near, who is linked, and who asks for something.
//! Nothing here leaves the networks that the user called their own.

use super::bluetooth::Radio;
use super::keys::Keys;
use super::link::{Introduction, Link, Met};
use super::nearby::{has_room, Around};
use super::packet::{self, introduce, is_near, line_of, number, packet, Identity, LAST_PORT, PORT};
use super::page::Page;
use super::secure::{code, Trust};
use super::store::{Linked, Store, Trusted, ABILITIES};
use super::talk::Talk;
use super::transfer::Move;
use crate::run::Answer;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// A question about linking is open for this long, on both devices.
const PATIENCE: Duration = Duration::from_secs(30);
/// How much the clocks of two devices may differ.
const CLOCKS: u64 = 1800;
const MOST_STRANGERS: usize = 20;
const MOST_GREETINGS: usize = 12;

/// A network that this computer is in now.
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub id: String,
    pub name: String,
    /// The name of the plug or the antenna, such as "wlan0".
    pub device: String,
    /// wifi, wired, hotspot or other
    pub kind: String,
    pub address: Ipv4Addr,
    pub prefix: u8,
}

impl Network {
    fn mask(&self) -> u32 {
        u32::MAX.checked_shl(32 - u32::from(self.prefix.clamp(1, 32))).unwrap_or(0)
    }

    fn holds(&self, address: IpAddr) -> bool {
        let IpAddr::V4(address) = address else { return false };
        u32::from(address) & self.mask() == u32::from(self.address) & self.mask()
    }

    fn everybody(&self) -> Ipv4Addr {
        (u32::from(self.address) | !self.mask()).into()
    }
}

/// A message of the system, with buttons.
#[derive(Clone, Debug, Default)]
pub struct Notice {
    /// A new one with the same key takes the place of the old one.
    pub key: String,
    pub title: String,
    pub text: String,
    /// What a button does, and what stands on it. "open" is also a click on the message.
    pub actions: Vec<(String, String)>,
    /// Stays until somebody answers.
    pub urgent: bool,
    /// It belongs to the app Messages, and not to Phone.
    pub is_text: bool,
}

impl Notice {
    pub fn new(key: impl Into<String>, title: impl Into<String>, text: impl Into<String>) -> Notice {
        Notice { key: key.into(), title: title.into(), text: text.into(), ..Notice::default() }
    }

    pub fn with(mut self, action: &str, label: &str) -> Notice {
        self.actions.push((action.to_owned(), label.to_owned()));
        self
    }

    pub fn urgent(mut self) -> Notice {
        self.urgent = true;
        self
    }
}

/// The way to the user.
pub trait Desk: Send + Sync {
    /// News for the page.
    fn event(&self, value: Value);
    fn tell(&self, notice: Notice);
    fn untell(&self, key: &str);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Us,
    Them,
}

struct Pairing {
    side: Side,
    code: String,
    number: u64,
}

struct Near {
    identity: Identity,
    certificate: Vec<u8>,
    link: Arc<Link>,
    /// Tells connections of the same device apart.
    visit: u64,
    pairing: Option<Pairing>,
}

struct Question {
    key: String,
    about: Value,
    answer: Sender<bool>,
}

pub struct Hub {
    pub keys: Keys,
    pub folder: PathBuf,
    /// The name when the user chose none.
    fallback: String,
    laptop: bool,
    store: Mutex<Store>,
    near: Mutex<HashMap<String, Near>>,
    networks: Mutex<Vec<Network>>,
    questions: Mutex<Vec<Question>>,
    pub talks: Mutex<HashMap<String, Talk>>,
    pub moves: Mutex<Vec<Arc<Move>>>,
    pub around: Around,
    pub page: Mutex<Option<Page>>,
    pub radio: Radio,
    /// The user ended a call that nobody had answered, so it was not missed.
    pub declined: Mutex<bool>,
    /// What other parts, such as Bluetooth, have to show.
    parts: Mutex<serde_json::Map<String, Value>>,
    pub desk: Arc<dyn Desk>,
    socket: Mutex<Option<UdpSocket>>,
    /// Until when the page looks for new devices.
    looks: Mutex<Option<Instant>>,
    last: Mutex<HashMap<String, Instant>>,
    news: (Mutex<bool>, Condvar),
    count: AtomicU64,
    greetings: AtomicUsize,
}

impl Hub {
    pub fn new(folder: PathBuf, fallback: String, laptop: bool, desk: Arc<dyn Desk>) -> Answer<Arc<Hub>> {
        super::keys::prepare(&folder)?;
        let hub = Arc::new(Hub {
            keys: Keys::load(&folder)?, store: Mutex::new(Store::load(&folder)), folder, fallback, laptop, desk, near: Mutex::default(),
            networks: Mutex::default(), questions: Mutex::default(), talks: Mutex::default(), moves: Mutex::default(), parts: Mutex::default(),
            socket: Mutex::default(), looks: Mutex::default(), last: Mutex::default(), news: Default::default(), count: AtomicU64::new(1),
            greetings: AtomicUsize::new(0), around: Around::default(), page: Mutex::default(), radio: Radio::default(), declined: Mutex::default(),
        });
        let teller = Arc::clone(&hub);
        std::thread::spawn(move || teller.tell_news());
        Ok(hub)
    }

    pub fn number(&self) -> u64 {
        self.count.fetch_add(1, Ordering::Relaxed)
    }

    pub fn name(&self) -> String {
        Some(self.store.lock().unwrap().name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| self.fallback.clone())
    }

    /// Reads or changes what is remembered. It is saved when `work` says so.
    pub fn with_store<T>(&self, work: impl FnOnce(&mut Store) -> (T, bool)) -> Answer<T> {
        let mut store = self.store.lock().unwrap();
        let (result, save) = work(&mut store);
        if save {
            store.save(&self.folder)?;
        }
        Ok(result)
    }

    pub fn linked(&self, id: &str) -> Option<Linked> {
        self.store.lock().unwrap().device(id).cloned()
    }

    pub fn store(&self) -> Store {
        self.store.lock().unwrap().clone()
    }

    /// A device that is linked, near, and may do this.
    pub fn partner(&self, id: &str, ability: &str) -> Answer<(Linked, Arc<Link>)> {
        let device = self.linked(id).ok_or("This device is not linked")?;
        if !device.may(ability) {
            return Err("This is turned off for this device".into());
        }
        let near = self.near.lock().unwrap();
        let near = near.get(id).ok_or_else(|| format!("{} is not connected. Is it on, and in the same network?", device.name))?;
        Ok((device, Arc::clone(&near.link)))
    }

    pub fn send(&self, id: &str, ability: &str, kind: &str, body: Value) -> Answer<Value> {
        let (device, link) = self.partner(id, ability)?;
        if link.send(&packet(kind, body)) { Ok(Value::Null) } else { Err(format!("{} is no longer connected", device.name)) }
    }

    /* ---------- What the page sees ---------- */

    /// The page gets the whole picture again, a moment later, however many things changed.
    pub fn changed(&self) {
        *self.news.0.lock().unwrap() = true;
        self.news.1.notify_all();
    }

    fn tell_news(&self) {
        loop {
            let mut news = self.news.0.lock().unwrap();
            while !*news {
                news = self.news.1.wait(news).unwrap();
            }
            *news = false;
            drop(news);
            self.desk.event(json!({ "state": self.view() }));
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    /// Something that belongs to the state of the whole, such as { "bluetooth": … }.
    pub fn show(&self, part: &str, value: Value) {
        let old = self.parts.lock().unwrap().insert(part.to_owned(), value.clone());
        if old != Some(value) {
            self.changed();
        }
    }

    pub fn view(&self) -> Value {
        let store = self.store();
        let near = self.near.lock().unwrap();
        let talks = self.talks.lock().unwrap();
        let mut devices = Vec::new();
        for device in &store.devices {
            let here = near.get(&device.id);
            let blue = self.blue(device);
            let talk = talks.get(&device.id).map(Talk::view).unwrap_or_default();
            devices.push(json!({
                "id": device.id, "name": device.name, "kind": device.kind, "linked": true, "off": device.off, "bluetooth": device.bluetooth.is_some(),
                "near": here.is_some() || blue.as_ref().is_some_and(|blue| blue.connected), "talk": talk, "battery": blue.as_ref().and_then(|blue| blue.battery),
                "can": here.map(|here| abilities(&here.identity)).or_else(|| blue.map(|blue| blue.can())),
            }));
        }
        for here in near.values().filter(|here| store.device(&here.identity.id).is_none()) {
            let link = here.pairing.as_ref().map(|pairing| json!({ "code": pairing.code, "ours": pairing.side == Side::Us }));
            devices.push(json!({
                "id": here.identity.id, "name": here.identity.name, "kind": here.identity.kind, "linked": false, "near": true, "link": link,
            }));
        }
        let networks: Vec<Value> = self.networks.lock().unwrap().iter().map(|network| {
            json!({ "id": network.id, "name": network.name, "kind": network.kind, "address": network.address.to_string(), "trusted": store.trusts(&network.id) })
        }).collect();
        let known: Vec<Value> = store.networks.iter().map(|network| json!({ "id": network.id, "name": network.name })).collect();
        let mut state = json!({
            "name": Some(&store.name).filter(|name| !name.is_empty()).unwrap_or(&self.fallback), "devices": devices, "networks": networks,
            "known": known, "nearby": store.nearby, "around": self.view_nearby(), "asks": self.questions.lock().unwrap().iter().map(|question| question.about.clone()).collect::<Vec<_>>(),
            "moves": self.moves.lock().unwrap().iter().map(|moved| moved.view()).collect::<Vec<_>>(),
        });
        for (part, value) in self.parts.lock().unwrap().iter() {
            state[part] = value.clone();
        }
        state
    }

    /* ---------- Questions ---------- */

    /// Asks the user, in the app and with a message. Nothing when nobody answered, or when the
    /// question was taken back.
    pub fn ask(&self, key: &str, mut about: Value, notice: Notice, wait: Duration) -> Option<bool> {
        let (answer, answers) = channel();
        about["key"] = key.into();
        {
            let mut questions = self.questions.lock().unwrap();
            // Somebody who asks again and again gets no more than one question.
            if questions.iter().any(|question| question.key == key) || questions.len() >= 5 {
                return Some(false);
            }
            questions.push(Question { key: key.to_owned(), about, answer });
        }
        self.changed();
        self.desk.tell(notice.urgent());
        let result = match answers.recv_timeout(wait) {
            Ok(yes) => Some(yes),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => None,
        };
        self.forget_question(key);
        result
    }

    pub fn forget_question(&self, key: &str) {
        self.questions.lock().unwrap().retain(|question| question.key != key);
        self.desk.untell(key);
        self.changed();
    }

    pub fn answer(&self, key: &str, yes: bool) -> Answer<Value> {
        let questions = self.questions.lock().unwrap();
        let question = questions.iter().find(|question| question.key == key).ok_or("This request is no longer active")?;
        question.answer.send(yes).map(|()| Value::Null).map_err(|_| "This request is no longer active".into())
    }

    /* ---------- Networks ---------- */

    /// The networks that this computer is in now.
    pub fn set_networks(&self, networks: Vec<Network>) {
        let is_new = {
            let mut old = self.networks.lock().unwrap();
            let is_new = *old != networks;
            *old = networks;
            is_new
        };
        if is_new {
            self.leave_others();
            self.changed();
            self.call_out();
        }
    }

    /// Ends connections that lead through a network that is not there any more, or not the user's.
    fn leave_others(&self) {
        let own = self.own_networks();
        let near = self.near.lock().unwrap();
        near.values().filter(|here| !own.iter().any(|network| network.holds(here.link.address))).for_each(|here| here.link.close());
    }

    /// Those that belong to the user.
    pub fn own_networks(&self) -> Vec<Network> {
        let store = self.store.lock().unwrap();
        // A hotspot of this computer is always the user's own.
        self.networks.lock().unwrap().iter().filter(|network| network.kind == "hotspot" || store.trusts(&network.id)).cloned().collect()
    }

    pub fn networks_now(&self) -> Vec<Network> {
        self.networks.lock().unwrap().clone()
    }

    pub fn is_in_own_network(&self, address: IpAddr) -> bool {
        self.own_networks().iter().any(|network| network.holds(address))
    }

    /// Whether a connection came in through a network of the user.
    pub fn may_come(&self, stream: &TcpStream) -> bool {
        let (Ok(from), Ok(to)) = (stream.peer_addr(), stream.local_addr()) else { return false };
        self.own_networks().iter().any(|network| network.holds(from.ip()) && IpAddr::V4(network.address) == to.ip())
    }

    pub fn trust_network(&self, id: &str, trust: bool) -> Answer<Value> {
        let name = self.networks.lock().unwrap().iter().find(|network| network.id == id).map(|network| network.name.clone());
        self.with_store(|store| {
            store.networks.retain(|network| network.id != id);
            if let Some(name) = name.filter(|_| trust) {
                store.networks.push(Trusted { id: id.to_owned(), name });
            }
            ((), true)
        })?;
        if trust {
            self.call_out();
        } else {
            self.leave_others();
        }
        self.changed();
        Ok(Value::Null)
    }

    /* ---------- Finding each other ---------- */

    pub fn start(self: &Arc<Self>) -> Answer<()> {
        let taken = |error: std::io::Error| match error.kind() {
            std::io::ErrorKind::AddrInUse => "Another program on this computer is already connected to phones".to_owned(),
            _ => error.to_string(),
        };
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT)).map_err(taken)?;
        let door = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).map_err(taken)?;
        socket.set_broadcast(true).map_err(|error| error.to_string())?;
        *self.socket.lock().unwrap() = Some(socket.try_clone().map_err(|error| error.to_string())?);
        let hub = Arc::clone(self);
        std::thread::spawn(move || hub.hear_everybody(&socket));
        let hub = Arc::clone(self);
        std::thread::spawn(move || {
            for stream in door.incoming() {
                let Ok(stream) = stream else {
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                };
                if hub.may_come(&stream) && hub.is_time(&stream.peer_addr().map(|from| from.ip().to_string()).unwrap_or_default()) {
                    hub.greet(move |introduction| introduction.welcome(stream));
                }
            }
        });
        let hub = Arc::clone(self);
        std::thread::spawn(move || hub.call_again());
        self.call_out();
        Ok(())
    }

    fn me(&self) -> Value {
        introduce(&self.keys.id, &self.name(), self.laptop)
    }

    /// Half a second between two visits of the same device.
    pub fn is_time(&self, who: &str) -> bool {
        let mut last = self.last.lock().unwrap();
        last.retain(|_, time| time.elapsed() < Duration::from_millis(500));
        last.insert(who.to_owned(), Instant::now()).is_none()
    }

    fn hear_everybody(self: &Arc<Self>, socket: &UdpSocket) {
        let mut bytes = [0; 8192];
        loop {
            let Ok((size, from)) = socket.recv_from(&mut bytes) else {
                std::thread::sleep(Duration::from_secs(1));
                continue;
            };
            if !self.is_in_own_network(from.ip()) {
                continue;
            }
            let Some(hello) = packet::read(&bytes[..size]) else { continue };
            let Some(theirs) = Identity::read(&hello) else { continue };
            let port = number(&hello["body"]["tcpPort"]).and_then(|port| u16::try_from(port).ok()).filter(|port| (PORT..=LAST_PORT).contains(port));
            if let Some(port) = port.filter(|_| theirs.id != self.keys.id && self.is_time(&theirs.id)) {
                self.greet(move |introduction| introduction.visit(SocketAddr::new(from.ip(), port), theirs));
            }
        }
    }

    /// Meets a device in a thread of its own and then listens to it.
    fn greet(self: &Arc<Self>, meet: impl FnOnce(Introduction) -> Answer<Met> + Send + 'static) {
        if !has_room(&self.greetings, MOST_GREETINGS) {
            return;
        }
        let hub = Arc::clone(self);
        std::thread::spawn(move || {
            let trust = |theirs: &Identity| hub.trust(theirs);
            let met = meet(Introduction { keys: &hub.keys, me: hub.me(), trust: &trust });
            hub.greetings.fetch_sub(1, Ordering::SeqCst);
            match met {
                Ok(met) => hub.stay_with(met),
                Err(reason) => eprintln!("A device did not connect: {reason}"),
            }
        });
    }

    fn trust(&self, theirs: &Identity) -> Option<Trust> {
        let known = self.linked(&theirs.id);
        if let Some(known) = known {
            // An older language than before would be a way around the encryption.
            return (theirs.version >= known.version).then_some(Trust::Certificate(known.certificate));
        }
        let strangers = self.near.lock().unwrap().keys().filter(|id| self.linked(id).is_none()).count();
        (theirs.version >= 7 && theirs.id != self.keys.id && strangers < MOST_STRANGERS).then_some(Trust::Anybody)
    }

    /// Tells everybody in the networks of the user that this computer is here. Linked devices also
    /// get it alone, because some routers keep messages to everybody back.
    pub fn call_out(&self) {
        let Some(socket) = self.socket.lock().unwrap().as_ref().and_then(|socket| socket.try_clone().ok()) else { return };
        let mut me = self.me();
        me["body"]["tcpPort"] = PORT.into();
        let line = line_of(&me);
        let networks = self.own_networks();
        for network in &networks {
            let _ = socket.send_to(&line, (network.everybody(), PORT));
        }
        let away: Vec<IpAddr> = {
            let near = self.near.lock().unwrap();
            self.store.lock().unwrap().devices.iter().filter(|device| !near.contains_key(&device.id)).filter_map(|device| device.address).collect()
        };
        for address in away.into_iter().filter(|address| is_near(*address) && networks.iter().any(|network| network.holds(*address))) {
            let _ = socket.send_to(&line, (address, PORT));
        }
    }

    fn call_again(&self) {
        let mut quiet = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(4));
            let looks = self.looks.lock().unwrap().is_some_and(|until| until > Instant::now());
            let all_here = {
                let near = self.near.lock().unwrap();
                self.store.lock().unwrap().devices.iter().all(|device| device.bluetooth.is_some() || near.contains_key(&device.id))
            };
            if looks || (!all_here && quiet.elapsed() > Duration::from_secs(60)) {
                quiet = Instant::now();
                self.call_out();
            }
        }
    }

    /// The page is open and wants to see new devices. It says so again every now and then.
    pub fn look(&self) {
        let is_new = self.looks.lock().unwrap().replace(Instant::now() + Duration::from_secs(40)).is_none_or(|until| until < Instant::now());
        if is_new {
            self.call_out();
        }
    }

    pub fn is_watched(&self) -> bool {
        self.looks.lock().unwrap().is_some_and(|until| until > Instant::now())
    }

    /* ---------- Being connected ---------- */

    fn stay_with(self: &Arc<Self>, met: Met) {
        let Met { identity, certificate, link, line } = met;
        let id = identity.id.clone();
        let visit = self.number();
        let link = Arc::new(link);
        let known = self.with_store(|store| {
            let Some(known) = store.device_mut(&id) else { return (false, false) };
            let before = known.clone();
            (known.name, known.kind) = (identity.name.clone(), identity.kind.clone());
            (known.version, known.address) = (identity.version, Some(link.address));
            let is_new = *known != before;
            (true, is_new)
        });
        let known = known.unwrap_or(true);
        {
            let mut near = self.near.lock().unwrap();
            match near.get_mut(&id) {
                // Somebody else with the same number. The first one stays.
                Some(old) if old.certificate != certificate => return,
                Some(old) => {
                    std::mem::replace(&mut old.link, Arc::clone(&link)).close();
                    (old.identity, old.visit) = (identity, visit);
                }
                None => drop(near.insert(id.clone(), Near { identity, certificate, link: Arc::clone(&link), visit, pairing: None })),
            }
        }
        drop(link);
        self.changed();
        if known {
            self.begin_talk(&id);
        }
        line.listen(|| self.linked(&id).is_some(), |packet| self.hear(&id, &packet));
        // A device that changes its network comes back at once.
        std::thread::sleep(Duration::from_millis(400));
        let gone = {
            let mut near = self.near.lock().unwrap();
            let gone = near.get(&id).is_some_and(|here| here.visit == visit);
            if gone {
                near.remove(&id);
            }
            gone
        };
        if gone {
            self.forget_question(&question(&id));
            self.end_talk(&id);
            // Often only the network broke for a moment.
            self.call_out();
        }
    }

    fn hear(self: &Arc<Self>, id: &str, packet: &Value) {
        if packet::kind(packet) == "pair" {
            return self.hear_pair(id, &packet["body"]);
        }
        match self.partner(id, "") {
            Ok((device, link)) => self.hear_talk(&device, &link, packet),
            // It thinks that both are linked, so it hears that they are not.
            Err(_) => drop(self.send_pair(id, json!({ "pair": false }))),
        }
    }

    /* ---------- Linking ---------- */

    fn send_pair(&self, id: &str, body: Value) -> bool {
        self.near.lock().unwrap().get(id).is_some_and(|here| here.link.send(&packet("pair", body)))
    }

    /// Ends the linking of a device and returns whose wish it was.
    fn end_pairing(&self, id: &str, number: Option<u64>) -> Option<Side> {
        let mut near = self.near.lock().unwrap();
        let here = near.get_mut(id)?;
        let pairing = here.pairing.take_if(|pairing| number.is_none_or(|number| number == pairing.number))?;
        Some(pairing.side)
    }

    fn begin_pairing(&self, id: &str, side: Side, time: Option<u64>) -> Answer<(String, String, u64)> {
        let mut near = self.near.lock().unwrap();
        let here = near.get_mut(id).ok_or("This device is no longer available")?;
        let time = time.filter(|_| here.identity.version >= 8);
        let code = code(&self.keys.certificate, &here.certificate, time)?;
        let number = self.number();
        here.pairing = Some(Pairing { side, code: code.clone(), number });
        Ok((here.identity.name.clone(), code, number))
    }

    fn hear_pair(self: &Arc<Self>, id: &str, body: &Value) {
        let wants = body["pair"].as_bool().unwrap_or(false);
        let side = self.near.lock().unwrap().get(id).and_then(|here| here.pairing.as_ref().map(|pairing| pairing.side));
        let name = self.near.lock().unwrap().get(id).map(|here| here.identity.name.clone()).unwrap_or_default();
        match (wants, side) {
            (true, Some(Side::Us)) => self.finish_pairing(id),
            (true, Some(Side::Them)) => {}
            (true, None) => {
                if self.linked(id).is_some() {
                    self.forget(id);
                }
                let version = self.near.lock().unwrap().get(id).map_or(0, |here| here.identity.version);
                let time = number(&body["timestamp"]);
                if version >= 8 && time.is_none_or(|time| time.abs_diff(packet::now().as_secs()) > CLOCKS) {
                    self.send_pair(id, json!({ "pair": false }));
                    let text = format!("The clocks of {name} and this computer are too far apart. Set both to the correct time and link them again.");
                    return self.desk.tell(Notice::new(question(id), "Not linked", text));
                }
                let Ok((name, code, number)) = self.begin_pairing(id, Side::Them, time) else { return };
                let (hub, id) = (Arc::clone(self), id.to_owned());
                std::thread::spawn(move || {
                    let text = format!("Only allow this if {name} also shows the code {code}.");
                    let notice = Notice::new(question(&id), format!("Link with {name}?"), text).with("yes", "Link").with("no", "Decline");
                    let yes = hub.ask(&question(&id), json!({ "kind": "link", "device": id, "name": name, "code": code }), notice, PATIENCE);
                    if yes == Some(true) {
                        let is_open = hub.near.lock().unwrap().get(&id).is_some_and(|here| here.pairing.as_ref().is_some_and(|pairing| pairing.number == number));
                        if is_open && hub.send_pair(&id, json!({ "pair": true })) {
                            hub.finish_pairing(&id);
                        }
                    } else if hub.end_pairing(&id, Some(number)).is_some() {
                        hub.send_pair(&id, json!({ "pair": false }));
                    }
                    hub.changed();
                });
            }
            (false, Some(side)) => {
                self.end_pairing(id, None);
                self.forget_question(&question(id));
                if side == Side::Us {
                    self.desk.event(json!({ "refused": { "device": id, "name": name } }));
                }
                self.changed();
            }
            (false, None) => {
                if self.linked(id).is_some() {
                    self.forget(id);
                    self.desk.tell(Notice::new(question(id), name, "This device ended the link with this computer."));
                }
            }
        }
    }

    /// The user wants to link a device. The code is shown on both, and the other one has to agree.
    pub fn link(self: &Arc<Self>, id: &str) -> Answer<Value> {
        if self.linked(id).is_some() {
            return Err("This device is already linked".into());
        }
        // Both want the same.
        if self.answer(&question(id), true).is_ok() {
            return Ok(Value::Null);
        }
        let time = packet::now().as_secs();
        let (_, code, number) = self.begin_pairing(id, Side::Us, Some(time))?;
        if !self.send_pair(id, json!({ "pair": true, "timestamp": time })) {
            self.end_pairing(id, None);
            return Err("This device is no longer available".into());
        }
        self.changed();
        let (hub, id) = (Arc::clone(self), id.to_owned());
        std::thread::spawn(move || {
            std::thread::sleep(PATIENCE);
            if hub.end_pairing(&id, Some(number)).is_some() {
                hub.send_pair(&id, json!({ "pair": false }));
                hub.desk.event(json!({ "refused": { "device": id, "late": true } }));
                hub.changed();
            }
        });
        Ok(json!({ "code": code }))
    }

    fn finish_pairing(self: &Arc<Self>, id: &str) {
        self.end_pairing(id, None);
        let device = {
            let near = self.near.lock().unwrap();
            let Some(here) = near.get(id) else { return };
            Linked {
                id: id.to_owned(), name: here.identity.name.clone(), kind: here.identity.kind.clone(), version: here.identity.version,
                certificate: here.certificate.clone(), off: Vec::new(), address: Some(here.link.address), bluetooth: None,
            }
        };
        let name = device.name.clone();
        let saved = self.with_store(|store| {
            store.devices.retain(|other| other.id != id);
            store.devices.push(device);
            ((), true)
        });
        if let Err(reason) = saved {
            self.desk.tell(Notice::new(question(id), name, reason));
        } else {
            self.desk.event(json!({ "linked": { "device": id, "name": name } }));
        }
        self.changed();
        self.begin_talk(id);
    }

    /// The user takes the link back, or stops linking.
    pub fn unlink(self: &Arc<Self>, id: &str) -> Answer<Value> {
        let side = self.end_pairing(id, None);
        if side.is_none() && self.linked(id).is_none() {
            return Err("This device is not linked".into());
        }
        self.send_pair(id, json!({ "pair": false }));
        self.forget_question(&question(id));
        if let Some(address) = self.linked(id).and_then(|device| device.bluetooth) {
            self.remove_phone(&address);
        }
        self.forget(id);
        Ok(Value::Null)
    }

    fn forget(&self, id: &str) {
        let _ = self.with_store(|store| {
            store.devices.retain(|device| device.id != id);
            ((), true)
        });
        self.end_talk(id);
        self.talks.lock().unwrap().remove(id);
        self.changed();
    }

    /// Turns an ability of a device on or off.
    pub fn allow(self: &Arc<Self>, id: &str, ability: &str, on: bool) -> Answer<Value> {
        let ability = ABILITIES.iter().find(|known| **known == ability).ok_or("Unknown ability")?;
        self.with_store(|store| {
            let Some(device) = store.device_mut(id) else { return ((), false) };
            device.off.retain(|off| off != ability);
            if !on {
                device.off.push((*ability).to_owned());
            }
            ((), true)
        })?;
        // Over Bluetooth it begins again with everything that is still on.
        if let Some(address) = self.linked(id).and_then(|device| device.bluetooth) {
            self.end_texts(&address);
        }
        if on {
            self.begin_talk(id);
        } else {
            self.stop_talk(id, ability);
        }
        self.changed();
        Ok(Value::Null)
    }

    pub fn rename(&self, name: &str) -> Answer<Value> {
        let name = packet::good_name(name);
        self.with_store(|store| {
            store.name = name;
            ((), true)
        })?;
        self.changed();
        self.call_out();
        Ok(Value::Null)
    }
}

fn question(id: &str) -> String {
    format!("link:{id}")
}

/// What can be done with a device, from what it understands and sends.
fn abilities(identity: &Identity) -> Vec<&'static str> {
    let takes = |kind: &str| identity.takes.iter().any(|other| other == kind);
    let sends = |kind: &str| identity.sends.iter().any(|other| other == kind);
    let can = [
        ("files", takes("share.request")),
        ("clipboard", takes("clipboard")),
        ("notifications", sends("notification")),
        ("messages", takes("sms.request")),
        ("calls", sends("telephony")),
        ("contacts", takes("contacts.request_all_uids_timestamps")),
        ("media", sends("mpris") && takes("mpris.request")),
        ("browse", takes("sftp.request")),
        ("find", takes("findmyphone.request")),
    ];
    can.into_iter().filter(|(_, can)| *can).map(|(name, _)| name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_turned_away_takes_no_place() {
        let taken = AtomicUsize::new(0);
        assert!(has_room(&taken, 2) && has_room(&taken, 2));
        assert!((0..50).all(|_| !has_room(&taken, 2)));
        taken.fetch_sub(1, Ordering::SeqCst);
        assert!(has_room(&taken, 2) && !has_room(&taken, 2));
    }

    #[test]
    fn networks_know_who_is_inside() {
        let network = |address: &str, prefix| Network {
            id: "n".into(), name: "Home".into(), device: "wlan0".into(), kind: "wifi".into(), address: address.parse().unwrap(), prefix,
        };
        let home = network("192.168.1.20", 24);
        assert_eq!(home.everybody().to_string(), "192.168.1.255");
        assert!(home.holds("192.168.1.7".parse().unwrap()));
        assert!(!home.holds("192.168.2.7".parse().unwrap()) && !home.holds("fe80::1".parse().unwrap()));
        assert_eq!(network("172.20.10.2", 28).everybody().to_string(), "172.20.10.15");
        assert!(!network("10.0.0.1", 32).holds("10.0.0.2".parse().unwrap()));
    }

    #[test]
    fn abilities_come_from_the_packets() {
        let list = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let phone = Identity {
            id: "a".repeat(32), name: "iPhone".into(), kind: "phone".into(), version: 8, takes: list(&["share.request", "clipboard", "findmyphone.request"]),
            sends: list(&["battery"]),
        };
        assert_eq!(abilities(&phone), ["files", "clipboard", "find"]);
        assert!(abilities(&phone).iter().all(|name| ABILITIES.contains(name)));
    }
}
