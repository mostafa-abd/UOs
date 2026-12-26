//! A small client for D-Bus, the way in which the parts of a Linux system talk to each other.
//! It asks others, hears their news, and answers questions such as "May this file come in?".

use crate::run::Answer;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What can be sent. Only the kinds that are needed here.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Bool(bool),
    Byte(u8),
    U16(u16),
    I32(i32),
    U32(u32),
    Text(String),
    Path(String),
    Texts(Vec<String>),
    /// a{sv}
    Map(Vec<(&'static str, Arg)>),
    Variant(Box<Arg>),
}

impl From<&str> for Arg {
    fn from(text: &str) -> Arg {
        Arg::Text(text.to_owned())
    }
}

impl Arg {
    pub fn path(path: &str) -> Arg {
        Arg::Path(path.to_owned())
    }

    fn signature(&self) -> &'static str {
        match self {
            Arg::Bool(_) => "b",
            Arg::Byte(_) => "y",
            Arg::U16(_) => "q",
            Arg::I32(_) => "i",
            Arg::U32(_) => "u",
            Arg::Text(_) => "s",
            Arg::Path(_) => "o",
            Arg::Texts(_) => "as",
            Arg::Map(_) => "a{sv}",
            Arg::Variant(_) => "v",
        }
    }
}

/* ---------- Writing ---------- */

/// Every value begins at a place that fits its size.
fn pad(bytes: &mut Vec<u8>, size: usize) {
    bytes.resize(bytes.len().next_multiple_of(size), 0);
}

fn write_text(bytes: &mut Vec<u8>, text: &str) {
    pad(bytes, 4);
    bytes.extend((text.len() as u32).to_le_bytes());
    bytes.extend(text.as_bytes());
    bytes.push(0);
}

fn write_signature(bytes: &mut Vec<u8>, signature: &str) {
    bytes.push(signature.len() as u8);
    bytes.extend(signature.as_bytes());
    bytes.push(0);
}

/// The size of a list stands in front of it, without the space before its first entry.
fn write_list(bytes: &mut Vec<u8>, fit: usize, fill: impl FnOnce(&mut Vec<u8>)) {
    pad(bytes, 4);
    let place = bytes.len();
    bytes.extend([0; 4]);
    pad(bytes, fit);
    let start = bytes.len();
    fill(bytes);
    let size = (bytes.len() - start) as u32;
    bytes[place..place + 4].copy_from_slice(&size.to_le_bytes());
}

fn write(bytes: &mut Vec<u8>, arg: &Arg) {
    match arg {
        Arg::Byte(value) => bytes.push(*value),
        Arg::Bool(value) => {
            pad(bytes, 4);
            bytes.extend(u32::from(*value).to_le_bytes());
        }
        Arg::U16(value) => {
            pad(bytes, 2);
            bytes.extend(value.to_le_bytes());
        }
        Arg::I32(value) => {
            pad(bytes, 4);
            bytes.extend(value.to_le_bytes());
        }
        Arg::U32(value) => {
            pad(bytes, 4);
            bytes.extend(value.to_le_bytes());
        }
        Arg::Text(value) | Arg::Path(value) => write_text(bytes, value),
        Arg::Texts(list) => write_list(bytes, 4, |bytes| list.iter().for_each(|text| write_text(bytes, text))),
        Arg::Map(list) => write_list(bytes, 8, |bytes| {
            for (key, value) in list {
                pad(bytes, 8);
                write_text(bytes, key);
                write(bytes, &Arg::Variant(Box::new(value.clone())));
            }
        }),
        Arg::Variant(value) => {
            write_signature(bytes, value.signature());
            write(bytes, value);
        }
    }
}

/* ---------- Reading ---------- */

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    big: bool,
}

/// The first whole type of a signature, and what comes after it.
fn split_type(signature: &str) -> Option<(&str, &str)> {
    let mut depth = 0;
    for (at, letter) in signature.bytes().enumerate() {
        match letter {
            b'(' | b'{' => depth += 1,
            b')' | b'}' => depth -= 1,
            _ => {}
        }
        if depth == 0 && letter != b'a' {
            return signature.split_at_checked(at + 1);
        }
    }
    None
}

impl<'a> Reader<'a> {
    fn fit(&mut self, size: usize) {
        self.at = self.at.next_multiple_of(size);
    }

    fn take(&mut self, size: usize) -> Option<&'a [u8]> {
        let part = self.bytes.get(self.at..self.at.checked_add(size)?)?;
        self.at += size;
        Some(part)
    }

    fn number(&mut self, size: usize) -> Option<u64> {
        self.fit(size);
        let part = self.take(size)?;
        let add = |number: u64, byte: &u8| number << 8 | u64::from(*byte);
        Some(if self.big { part.iter().fold(0, add) } else { part.iter().rev().fold(0, add) })
    }

    fn text(&mut self, size: usize) -> Option<String> {
        let text = String::from_utf8_lossy(self.take(size)?).into_owned();
        self.take(1)?;
        Some(text)
    }

    /// Reads one value of the type at the start of `kind`. Variants become what is in them.
    fn value(&mut self, kind: &str, depth: usize) -> Option<Value> {
        if depth > 32 {
            return None;
        }
        Some(match kind.as_bytes().first()? {
            b'y' => self.number(1)?.into(),
            b'b' => (self.number(4)? != 0).into(),
            b'q' => self.number(2)?.into(),
            b'n' => (self.number(2)? as u16 as i16).into(),
            b'u' | b'h' => self.number(4)?.into(),
            b'i' => (self.number(4)? as u32 as i32).into(),
            b't' => self.number(8)?.into(),
            b'x' => (self.number(8)? as i64).into(),
            b'd' => f64::from_bits(self.number(8)?).into(),
            b's' | b'o' => {
                let size = self.number(4)? as usize;
                self.text(size)?.into()
            }
            b'g' => {
                let size = self.number(1)? as usize;
                self.text(size)?.into()
            }
            b'v' => {
                let size = self.number(1)? as usize;
                let inner = self.text(size)?;
                self.value(split_type(&inner)?.0, depth + 1)?
            }
            b'(' => {
                self.fit(8);
                let (mut inner, mut list) = (kind.get(1..kind.len() - 1)?, Vec::new());
                while !inner.is_empty() {
                    let (first, rest) = split_type(inner)?;
                    list.push(self.value(first, depth + 1)?);
                    inner = rest;
                }
                list.into()
            }
            b'a' => {
                let inner = &kind[1..];
                let size = self.number(4)? as usize;
                self.fit(match inner.as_bytes().first()? {
                    b'(' | b'{' | b't' | b'x' | b'd' => 8,
                    b'y' | b'g' | b'v' => 1,
                    b'q' | b'n' => 2,
                    _ => 4,
                });
                let end = self.at.checked_add(size).filter(|end| *end <= self.bytes.len())?;
                if let Some(pair) = inner.strip_prefix('{').and_then(|pair| pair.strip_suffix('}')) {
                    let (key, value) = split_type(pair)?;
                    let mut map = Map::new();
                    while self.at < end {
                        self.fit(8);
                        let name = match self.value(key, depth + 1)? {
                            Value::String(name) => name,
                            other => other.to_string(),
                        };
                        map.insert(name, self.value(value, depth + 1)?);
                    }
                    return Some(map.into());
                }
                let mut list = Vec::new();
                while self.at < end {
                    let before = self.at;
                    list.push(self.value(inner, depth + 1)?);
                    // A list of nothing would never end.
                    if self.at == before {
                        return None;
                    }
                }
                list.into()
            }
            _ => return None,
        })
    }
}

/* ---------- Messages ---------- */

const CALL: u8 = 1;
const ANSWER: u8 = 2;
const ERROR: u8 = 3;
const SIGNAL: u8 = 4;

#[derive(Debug, Default)]
pub struct Message {
    kind: u8,
    serial: u32,
    pub path: String,
    pub interface: String,
    pub member: String,
    error: String,
    reply: u32,
    pub sender: String,
    pub body: Vec<Value>,
}

impl Message {
    pub fn text(&self, at: usize) -> &str {
        self.body.get(at).and_then(Value::as_str).unwrap_or_default()
    }
}

fn encode(kind: u8, serial: u32, fields: &[(u8, Arg)], body: &[Arg]) -> Vec<u8> {
    let mut content = Vec::new();
    body.iter().for_each(|arg| write(&mut content, arg));
    let mut bytes = vec![b'l', kind, 0, 1];
    bytes.extend((content.len() as u32).to_le_bytes());
    bytes.extend(serial.to_le_bytes());
    write_list(&mut bytes, 8, |bytes| {
        for (key, value) in fields {
            pad(bytes, 8);
            bytes.push(*key);
            write(bytes, &Arg::Variant(Box::new(value.clone())));
        }
        if !body.is_empty() {
            pad(bytes, 8);
            bytes.push(8);
            write_signature(bytes, "g");
            write_signature(bytes, &body.iter().map(Arg::signature).collect::<String>());
        }
    });
    pad(&mut bytes, 8);
    bytes.extend(content);
    bytes
}

/// How long a message is, from its first 16 bytes.
fn length(start: &[u8; 16]) -> usize {
    let mut reader = Reader { bytes: start, at: 4, big: start[0] == b'B' };
    let body = reader.number(4).unwrap_or(0) as usize;
    reader.at = 12;
    let fields = reader.number(4).unwrap_or(0) as usize;
    (16 + fields).next_multiple_of(8) + body
}

fn decode(bytes: &[u8]) -> Option<Message> {
    let mut reader = Reader { bytes, at: 4, big: bytes.first()? == &b'B' };
    let size = reader.number(4)? as usize;
    let mut message = Message { kind: bytes[1], serial: reader.number(4)? as u32, ..Message::default() };
    let mut signature = String::new();
    for field in reader.value("a(yv)", 0)?.as_array()? {
        let text = || field[1].as_str().unwrap_or_default().to_owned();
        match field[0].as_u64()? {
            1 => message.path = text(),
            2 => message.interface = text(),
            3 => message.member = text(),
            4 => message.error = text(),
            5 => message.reply = field[1].as_u64()? as u32,
            7 => message.sender = text(),
            8 => signature = text(),
            _ => {}
        }
    }
    let mut body = Reader { bytes: bytes.get(bytes.len().checked_sub(size)?..)?, at: 0, big: reader.big };
    let mut rest = signature.as_str();
    while !rest.is_empty() {
        let (first, after) = split_type(rest)?;
        message.body.push(body.value(first, 0)?);
        rest = after;
    }
    Some(message)
}

/* ---------- The connection ---------- */

type Hears = Arc<dyn Fn(&Message) + Send + Sync>;
type Serves = Arc<dyn Fn(&Message) -> Answer<Vec<Arg>> + Send + Sync>;
type Waiting = Mutex<HashMap<u32, Sender<Answer<Vec<Value>>>>>;

pub struct Bus {
    door: Mutex<(UnixStream, u32)>,
    waiting: Waiting,
    hears: Mutex<Vec<Hears>>,
    serves: Mutex<HashMap<String, Serves>>,
}

const TOP: &str = "org.freedesktop.DBus";
const LARGEST: usize = 32 << 20;

/// "unix:path=/run/user/1000/bus,guid=…"
fn place(addresses: &str) -> Option<&str> {
    addresses.split(';').find_map(|address| address.strip_prefix("unix:")?.split(',').find_map(|part| part.strip_prefix("path=")))
}

impl Bus {
    /// The one of the user, where apps and messages are.
    pub fn of_session() -> Answer<Arc<Bus>> {
        let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default();
        let folder = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
        Bus::connect(&place(&address).map_or_else(|| format!("{folder}/bus"), str::to_owned))
    }

    /// The one of the computer, where networks and Bluetooth are.
    pub fn of_system() -> Answer<Arc<Bus>> {
        let address = std::env::var("DBUS_SYSTEM_BUS_ADDRESS").unwrap_or_default();
        Bus::connect(place(&address).unwrap_or("/run/dbus/system_bus_socket"))
    }

    pub fn connect(path: &str) -> Answer<Arc<Bus>> {
        let words = |error: std::io::Error| format!("The parts of the system cannot be reached: {error}");
        let mut socket = UnixStream::connect(path).map_err(words)?;
        let user: String = unsafe { libc::getuid() }.to_string().bytes().map(|digit| format!("{digit:02x}")).collect();
        socket.write_all(format!("\0AUTH EXTERNAL {user}\r\n").as_bytes()).map_err(words)?;
        let (mut line, mut byte) = (Vec::new(), [0]);
        while !line.ends_with(b"\n") && line.len() < 500 {
            socket.read_exact(&mut byte).map_err(words)?;
            line.push(byte[0]);
        }
        if !line.starts_with(b"OK ") {
            return Err("The parts of the system do not recognize this user".into());
        }
        socket.write_all(b"BEGIN\r\n").map_err(words)?;
        let input = socket.try_clone().map_err(words)?;
        let bus = Arc::new(Bus { door: Mutex::new((socket, 0)), waiting: Waiting::default(), hears: Mutex::default(), serves: Mutex::default() });
        let reader = Arc::clone(&bus);
        std::thread::spawn(move || reader.read(input));
        bus.call(TOP, "/org/freedesktop/DBus", TOP, "Hello", &[], 10)?;
        Ok(bus)
    }

    fn send(&self, kind: u8, fields: &[(u8, Arg)], body: &[Arg], before: impl FnOnce(u32)) -> Answer<()> {
        let mut door = self.door.lock().unwrap();
        door.1 += 1;
        let serial = door.1;
        before(serial);
        door.0.write_all(&encode(kind, serial, fields, body)).map_err(|error| error.to_string())
    }

    fn read(self: Arc<Self>, mut input: UnixStream) {
        // Signals are handed on in their order, and whoever hears them may ask something again.
        let (sender, signals) = channel::<Message>();
        let bus = Arc::clone(&self);
        std::thread::spawn(move || {
            for message in signals {
                let hears = bus.hears.lock().unwrap().clone();
                hears.iter().for_each(|hear| hear(&message));
            }
        });
        let mut start = [0; 16];
        while input.read_exact(&mut start).is_ok() {
            let size = length(&start);
            if !(16..=LARGEST).contains(&size) {
                break;
            }
            let mut bytes = start.to_vec();
            bytes.resize(size, 0);
            if input.read_exact(&mut bytes[16..]).is_err() {
                break;
            }
            let Some(message) = decode(&bytes) else { continue };
            match message.kind {
                ANSWER | ERROR => {
                    let Some(waiting) = self.waiting.lock().unwrap().remove(&message.reply) else { continue };
                    let _ = waiting.send(if message.kind == ANSWER { Ok(message.body) } else { Err(format!("{}: {}", message.error, message.text(0))) });
                }
                SIGNAL => drop(sender.send(message)),
                CALL => self.answer(message),
                _ => {}
            }
        }
        self.waiting.lock().unwrap().clear();
    }

    /// Somebody asks this program. An answer can take as long as the user needs.
    fn answer(self: &Arc<Self>, message: Message) {
        let serve = self.serves.lock().unwrap().get(&message.path).cloned();
        let bus = Arc::clone(self);
        std::thread::spawn(move || {
            let result = serve.map_or_else(|| Err("org.freedesktop.DBus.Error.UnknownObject".to_owned()), |serve| serve(&message));
            let mut fields = vec![(5, Arg::U32(message.serial)), (6, Arg::Text(message.sender.clone()))];
            let _ = match result {
                Ok(body) => bus.send(ANSWER, &fields, &body, |_| ()),
                Err(reason) => {
                    let is_name = reason.contains('.') && !reason.contains(' ');
                    fields.push((4, Arg::Text(if is_name { reason.clone() } else { "org.freedesktop.DBus.Error.Failed".into() })));
                    bus.send(ERROR, &fields, &[Arg::Text(reason)], |_| ())
                }
            };
        });
    }

    /// Asks and waits. An error is "name.of.the.Error: words".
    pub fn call(&self, who: &str, path: &str, interface: &str, method: &str, args: &[Arg], seconds: u64) -> Answer<Vec<Value>> {
        let (sender, answer) = channel();
        let fields = [(1, Arg::path(path)), (2, interface.into()), (3, method.into()), (6, who.into())];
        let mut number = 0;
        self.send(CALL, &fields, args, |serial| {
            number = serial;
            self.waiting.lock().unwrap().insert(serial, sender);
        })?;
        answer.recv_timeout(Duration::from_secs(seconds)).unwrap_or_else(|reason| {
            self.waiting.lock().unwrap().remove(&number);
            Err(if reason == RecvTimeoutError::Timeout { "It did not respond in time".into() } else { "The connection to the system ended".into() })
        })
    }

    pub fn get(&self, who: &str, path: &str, interface: &str, name: &str) -> Answer<Value> {
        let answer = self.call(who, path, "org.freedesktop.DBus.Properties", "Get", &[interface.into(), name.into()], 10)?;
        Ok(answer.into_iter().next().unwrap_or_default())
    }

    pub fn all(&self, who: &str, path: &str, interface: &str) -> Answer<Value> {
        let answer = self.call(who, path, "org.freedesktop.DBus.Properties", "GetAll", &[interface.into()], 10)?;
        Ok(answer.into_iter().next().unwrap_or_default())
    }

    pub fn set(&self, who: &str, path: &str, interface: &str, name: &str, value: Arg) -> Answer<()> {
        self.call(who, path, "org.freedesktop.DBus.Properties", "Set", &[interface.into(), name.into(), Arg::Variant(Box::new(value))], 10).map(drop)
    }

    /// All objects of a program: { path: { interface: { name: value } } }.
    pub fn objects(&self, who: &str, path: &str) -> Answer<Value> {
        let answer = self.call(who, path, "org.freedesktop.DBus.ObjectManager", "GetManagedObjects", &[], 10)?;
        Ok(answer.into_iter().next().unwrap_or_default())
    }

    /// Whether a program runs that has this name. Asking it would start some of them.
    pub fn has(&self, who: &str) -> bool {
        self.call(TOP, "/org/freedesktop/DBus", TOP, "NameHasOwner", &[who.into()], 10).is_ok_and(|answer| answer.first() == Some(&Value::Bool(true)))
    }

    /// Hears signals. A rule is "type='signal',sender='…',…", and every signal goes to everybody
    /// who listens, so each looks again whether it is the right one.
    pub fn listen(&self, rules: &[&str], hear: impl Fn(&Message) + Send + Sync + 'static) -> Answer<()> {
        self.hears.lock().unwrap().push(Arc::new(hear));
        rules.iter().try_for_each(|rule| self.call(TOP, "/org/freedesktop/DBus", TOP, "AddMatch", &[(*rule).into()], 10).map(drop))
    }

    /// Ends the connection, for somebody who only had something small to ask.
    pub fn end(&self) {
        let _ = self.door.lock().unwrap().0.shutdown(std::net::Shutdown::Both);
    }

    /// Answers what others ask at a path.
    pub fn serve(&self, path: &str, serve: impl Fn(&Message) -> Answer<Vec<Arg>> + Send + Sync + 'static) {
        self.serves.lock().unwrap().insert(path.to_owned(), Arc::new(serve));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn messages_are_written_and_read() {
        let args = [
            Arg::Byte(7), "Ünï".into(), Arg::Bool(true), Arg::Texts(vec!["a".into(), "bcd".into()]), Arg::U16(17), Arg::I32(-5),
            Arg::Map(vec![("urgency", Arg::Byte(2)), ("name", "x".into()), ("on", Arg::Bool(false))]), Arg::path("/a/b"), Arg::Variant(Box::new(Arg::U32(9))),
        ];
        let bytes = encode(CALL, 3, &[(1, Arg::path("/o")), (3, "Do".into()), (5, Arg::U32(8)), (7, ":1.2".into())], &args);
        assert_eq!(length(bytes[..16].try_into().unwrap()), bytes.len());
        let message = decode(&bytes).unwrap();
        assert_eq!((message.kind, message.serial, message.path.as_str(), message.member.as_str(), message.reply), (CALL, 3, "/o", "Do", 8));
        assert_eq!(
            Value::from(message.body),
            json!([7, "Ünï", true, ["a", "bcd"], 17, -5, { "urgency": 2, "name": "x", "on": false }, "/a/b", 9])
        );
    }

    #[test]
    fn types_are_taken_apart() {
        assert_eq!(split_type("a{sa{sv}}as"), Some(("a{sa{sv}}", "as")));
        assert_eq!(split_type("(sa(ii))u"), Some(("(sa(ii))", "u")));
        assert_eq!((split_type("a"), split_type("")), (None, None));
        assert_eq!(place("unix:abstract=/x;unix:path=/run/user/1000/bus,guid=1"), Some("/run/user/1000/bus"));
    }

    #[test]
    fn broken_messages_end_nothing() {
        let good = encode(SIGNAL, 1, &[(1, Arg::path("/o")), (2, "a.b".into()), (3, "C".into())], &["text".into(), Arg::Texts(vec!["a".into()])]);
        for at in 0..good.len() {
            let mut bad = good.clone();
            bad[at] ^= 0x7f;
            let _ = decode(&bad);
            let _ = decode(&good[..at]);
        }
    }

    #[test]
    fn two_programs_talk() {
        // Only where a bus is running, as on every desktop.
        let Ok(one) = Bus::of_session() else { return };
        let two = Bus::of_session().unwrap();
        let name = two.call(TOP, "/org/freedesktop/DBus", TOP, "GetNameOwner", &[TOP.into()], 5).unwrap();
        assert_eq!(name, [json!(TOP)]);
        assert!(one.has(TOP) && !one.has("org.example.Nobody"));
        assert!(one.call(TOP, "/", TOP, "Nothing", &[], 5).unwrap_err().starts_with("org.freedesktop.DBus.Error."));
    }
}
