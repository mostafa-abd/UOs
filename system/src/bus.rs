//! Speaks D-Bus, the way apps talk with each other: only as much of it as answering calls and
//! sending signals on the bus of the user needs. See notices.rs.

use std::io::{BufRead, BufReader, Error, ErrorKind, Read, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

const NAME: &str = "org.freedesktop.DBus";
/// A message with a picture is smaller than this. Larger ones are not read.
const LARGEST: usize = 16 << 20;
/// Values in values in values: more than this has no good reason.
const DEEPEST: usize = 16;

/// A value that an app sent.
#[derive(Debug, PartialEq)]
pub enum Data {
    Number(i64),
    Text(String),
    Bytes(Vec<u8>),
    /// Lists, structures and the pairs of a dictionary.
    List(Vec<Data>),
}

impl Data {
    pub fn text(&self) -> Option<&str> {
        if let Data::Text(text) = self { Some(text) } else { None }
    }

    pub fn number(&self) -> Option<i64> {
        if let Data::Number(number) = self { Some(*number) } else { None }
    }

    pub fn list(&self) -> &[Data] {
        if let Data::List(list) = self { list } else { &[] }
    }

    /// The value with this name in a dictionary.
    pub fn get(&self, name: &str) -> Option<&Data> {
        self.list().iter().find_map(|pair| match pair.list() {
            [key, value] if key.text() == Some(name) => Some(value),
            _ => None,
        })
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Message {
    pub kind: u8,
    pub wants_answer: bool,
    pub serial: u32,
    pub answers: u32,
    pub path: String,
    pub interface: String,
    pub member: String,
    pub sender: String,
    pub body: Vec<Data>,
}

/* ---------- Reading ---------- */

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    is_little: bool,
}

/// Where the type that starts here ends.
fn end_of_type(kinds: &[u8], at: usize, depth: usize) -> Option<usize> {
    if depth > DEEPEST {
        return None;
    }
    match kinds.get(at)? {
        b'a' => end_of_type(kinds, at + 1, depth + 1),
        open @ (b'(' | b'{') => {
            let close = if *open == b'(' { b')' } else { b'}' };
            let mut at = at + 1;
            while *kinds.get(at)? != close {
                at = end_of_type(kinds, at, depth + 1)?;
            }
            Some(at + 1)
        }
        _ => Some(at + 1),
    }
}

impl<'a> Reader<'a> {
    fn align(&mut self, size: usize) {
        self.at = self.at.next_multiple_of(size);
    }

    fn take(&mut self, size: usize) -> Option<&'a [u8]> {
        let part = self.bytes.get(self.at..self.at.checked_add(size)?)?;
        self.at += size;
        Some(part)
    }

    /// A number of so many bytes.
    fn number(&mut self, size: usize) -> Option<u64> {
        self.align(size);
        let part = self.take(size)?;
        let add = |all: u64, byte: &u8| all << 8 | u64::from(*byte);
        Some(if self.is_little { part.iter().rev().fold(0, add) } else { part.iter().fold(0, add) })
    }

    fn text(&mut self, length: usize) -> Option<String> {
        let text = String::from_utf8_lossy(self.take(length)?).into_owned();
        (self.take(1)? == [0]).then_some(text)
    }

    /// Reads one value of the type at this place and moves behind the type.
    fn value(&mut self, kinds: &[u8], at: &mut usize, depth: usize) -> Option<Data> {
        if depth > DEEPEST {
            return None;
        }
        let kind = *kinds.get(*at)?;
        *at += 1;
        Some(match kind {
            b'y' => Data::Number(self.number(1)? as i64),
            b'n' => Data::Number((self.number(2)? as i16).into()),
            b'q' => Data::Number(self.number(2)? as i64),
            b'i' => Data::Number((self.number(4)? as i32).into()),
            b'b' | b'u' | b'h' => Data::Number(self.number(4)? as i64),
            b'x' | b't' => Data::Number(self.number(8)? as i64),
            b'd' => Data::Number(f64::from_bits(self.number(8)?) as i64),
            b's' | b'o' => {
                let length = self.number(4)? as usize;
                Data::Text(self.text(length)?)
            }
            b'g' => {
                let length = self.number(1)? as usize;
                Data::Text(self.text(length)?)
            }
            b'v' => {
                let length = self.number(1)? as usize;
                let kind = self.text(length)?;
                let mut start = 0;
                let value = self.value(kind.as_bytes(), &mut start, depth + 1)?;
                // Exactly one type, no more.
                return (start == kind.len()).then_some(value);
            }
            b'a' => {
                let length = self.number(4)? as usize;
                let inner = *kinds.get(*at)?;
                self.align(match inner { b'x' | b't' | b'd' | b'(' | b'{' => 8, b'y' | b'g' | b'v' => 1, b'n' | b'q' => 2, _ => 4 });
                let end = self.at.checked_add(length).filter(|end| *end <= self.bytes.len())?;
                let start = *at;
                *at = end_of_type(kinds, start, depth)?;
                if inner == b'y' {
                    return Some(Data::Bytes(self.take(length)?.to_vec()));
                }
                let mut list = Vec::new();
                while self.at < end {
                    let mut again = start;
                    list.push(self.value(kinds, &mut again, depth + 1)?);
                }
                (self.at == end).then_some(Data::List(list))?
            }
            b'(' | b'{' => {
                self.align(8);
                let close = if kind == b'(' { b')' } else { b'}' };
                let mut list = Vec::new();
                while *kinds.get(*at)? != close {
                    list.push(self.value(kinds, at, depth + 1)?);
                }
                *at += 1;
                // An empty one takes no room, and a list of them would never end.
                (!list.is_empty()).then_some(Data::List(list))?
            }
            _ => return None,
        })
    }
}

/// How long a message is, by its first 16 bytes: the head with its padding, and the body.
fn lengths(head: &[u8; 16]) -> Option<(usize, usize)> {
    let mut reader = Reader { bytes: head, at: 4, is_little: head[0] == b'l' };
    let body = reader.number(4)? as usize;
    reader.at = 12;
    let fields = reader.number(4)? as usize;
    (body <= LARGEST && fields <= 1 << 16).then_some(((16 + fields).next_multiple_of(8), body))
}

fn parse(bytes: &[u8], body: usize) -> Option<(Message, String)> {
    let mut reader = Reader { bytes, at: 8, is_little: bytes[0] == b'l' };
    let mut message = Message { kind: bytes[1], wants_answer: bytes[2] & 1 == 0, ..Message::default() };
    message.serial = reader.number(4)? as u32;
    let fields = reader.value(b"a(yv)", &mut 0, 0)?;
    let mut kinds = String::new();
    for field in fields.list() {
        let [Data::Number(code), value] = field.list() else { return None };
        let text = || value.text().unwrap_or_default().to_owned();
        match code {
            1 => message.path = text(),
            2 => message.interface = text(),
            3 => message.member = text(),
            5 => message.answers = value.number()? as u32,
            7 => message.sender = text(),
            8 => kinds = text(),
            _ => {}
        }
    }
    reader.at = body;
    let mut at = 0;
    while at < kinds.len() {
        message.body.push(reader.value(kinds.as_bytes(), &mut at, 0)?);
    }
    Some((message, kinds))
}

/* ---------- Writing ---------- */

/// What is sent to apps.
pub enum Word<'a> {
    Number(u32),
    Text(&'a str),
    Texts(&'a [&'a str]),
    Flag(bool),
    Large(u64),
    Path(&'a str),
    Paths(&'a [String]),
    /// A value that says itself what it is.
    Any(Box<Word<'a>>),
    /// Names with values of any kind.
    Facts(Vec<(&'a str, Word<'a>)>),
    /// Names with texts.
    Pairs(&'a [(String, String)]),
    /// The same as a plain list.
    Twins(&'a [(String, String)]),
    /// A filter for files: its name, and patterns with their kind.
    Filter(&'a str, &'a [(u32, String)]),
    Secret(Secret<'a>),
    /// Secrets by the path of what they belong to.
    Secrets(&'a [(String, Secret<'a>)]),
}

/// A secret as org.freedesktop.Secret sends it: for which session, and what.
#[derive(Clone, Copy)]
pub struct Secret<'a> {
    pub session: &'a str,
    pub value: &'a [u8],
    pub kind: &'a str,
}

impl Word<'_> {
    fn kind(&self) -> &'static str {
        match self {
            Word::Number(_) => "u",
            Word::Text(_) => "s",
            Word::Texts(_) => "as",
            Word::Flag(_) => "b",
            Word::Large(_) => "t",
            Word::Path(_) => "o",
            Word::Paths(_) => "ao",
            Word::Any(_) => "v",
            Word::Facts(_) => "a{sv}",
            Word::Pairs(_) => "a{ss}",
            Word::Twins(_) => "a(ss)",
            Word::Filter(..) => "(sa(us))",
            Word::Secret(_) => "(oayays)",
            Word::Secrets(_) => "a{o(oayays)}",
        }
    }
}

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn align(&mut self, size: usize) {
        self.0.resize(self.0.len().next_multiple_of(size), 0);
    }

    fn number(&mut self, value: u32) {
        self.align(4);
        self.0.extend(value.to_le_bytes());
    }

    fn kind(&mut self, kind: &str) {
        self.0.push(kind.len() as u8);
        self.0.extend(kind.as_bytes());
        self.0.push(0);
    }

    /// The length of a list stands before it, without the room up to its first part.
    fn list(&mut self, fit: usize, fill: impl FnOnce(&mut Self)) {
        self.number(0);
        let place = self.0.len();
        self.align(fit);
        let start = self.0.len();
        fill(self);
        let length = (self.0.len() - start) as u32;
        self.0[place - 4..place].copy_from_slice(&length.to_le_bytes());
    }

    fn secret(&mut self, secret: &Secret) {
        self.align(8);
        self.text(secret.session);
        self.list(1, |_| ());
        self.list(1, |out| out.0.extend(secret.value));
        self.text(&clean(secret.kind));
    }

    fn word(&mut self, word: &Word) {
        match word {
            Word::Number(number) => self.number(*number),
            Word::Text(text) | Word::Path(text) => self.text(&clean(text)),
            Word::Texts(list) => self.list(4, |out| list.iter().for_each(|text| out.text(&clean(text)))),
            Word::Paths(list) => self.list(4, |out| list.iter().for_each(|text| out.text(text))),
            Word::Flag(on) => self.number(u32::from(*on)),
            Word::Large(number) => {
                self.align(8);
                self.0.extend(number.to_le_bytes());
            }
            Word::Any(word) => {
                self.kind(word.kind());
                self.word(word);
            }
            Word::Facts(list) => self.list(8, |out| {
                for (name, value) in list {
                    out.align(8);
                    out.text(name);
                    out.kind(value.kind());
                    out.word(value);
                }
            }),
            Word::Filter(name, patterns) => {
                self.align(8);
                self.text(&clean(name));
                self.list(8, |out| {
                    for (kind, pattern) in *patterns {
                        out.align(8);
                        out.number(*kind);
                        out.text(&clean(pattern));
                    }
                });
            }
            Word::Pairs(list) | Word::Twins(list) => self.list(8, |out| {
                for (name, value) in *list {
                    out.align(8);
                    out.text(&clean(name));
                    out.text(&clean(value));
                }
            }),
            Word::Secret(secret) => self.secret(secret),
            Word::Secrets(list) => self.list(8, |out| {
                for (path, secret) in *list {
                    out.align(8);
                    out.text(path);
                    out.secret(secret);
                }
            }),
        }
    }

    fn text(&mut self, text: &str) {
        self.number(text.len() as u32);
        self.0.extend(text.as_bytes());
        self.0.push(0);
    }

    /// A field of the head: its number, its type and its value.
    fn field(&mut self, code: u8, kind: u8, write: impl FnOnce(&mut Self)) {
        self.align(8);
        self.0.extend([code, 1, kind, 0]);
        write(self);
    }
}

/// Text on the bus is UTF-8 without zeros.
fn clean(text: &str) -> String {
    text.replace('\0', "")
}

/// `fields`: the numbers of the head with their type and text.
fn compose(kind: u8, serial: u32, answers: u32, fields: &[(u8, u8, &str)], words: &[Word]) -> Vec<u8> {
    let (mut kinds, mut body) = (String::new(), Writer::default());
    for word in words {
        kinds.push_str(word.kind());
        body.word(word);
    }
    frame(kind, serial, answers, fields, &Raw { kinds, body: body.0 })
}

/// What a message carries, as it is on the bus: the types and their bytes. So it can be handed on
/// to another program without being understood.
pub struct Raw {
    kinds: String,
    body: Vec<u8>,
}

fn frame(kind: u8, serial: u32, answers: u32, fields: &[(u8, u8, &str)], Raw { kinds, body }: &Raw) -> Vec<u8> {
    // Nobody has to answer this. Only the calls below want one, and their answers are read.
    let mut head = Writer(vec![b'l', kind, 0, 1]);
    head.number(body.len() as u32);
    head.number(serial);
    head.number(0);
    if answers != 0 {
        head.field(5, b'u', |head| head.number(answers));
    }
    for (code, kind, text) in fields.iter().filter(|(.., text)| !text.is_empty()) {
        head.field(*code, *kind, |head| head.text(text));
    }
    if !kinds.is_empty() {
        head.field(8, b'g', |head| {
            head.kind(kinds);
        });
    }
    let length = (head.0.len() - 16) as u32;
    head.0[12..16].copy_from_slice(&length.to_le_bytes());
    head.align(8);
    head.0.extend(body);
    head.0
}

/* ---------- The connection ---------- */

pub struct Bus {
    socket: Mutex<UnixStream>,
    serial: AtomicU32,
}

/// "unix:path=/run/user/1000/bus,guid=…", also with "abstract", and several of them with ";".
fn connect(address: &str) -> std::io::Result<UnixStream> {
    let mut last = Error::new(ErrorKind::NotFound, "There is no bus");
    for part in address.split(';').filter_map(|part| part.strip_prefix("unix:")) {
        for (key, value) in part.split(',').filter_map(|pair| pair.split_once('=')) {
            let value = unescape(value);
            let tried = match key {
                "path" => UnixStream::connect(value),
                "abstract" => SocketAddr::from_abstract_name(value).and_then(|address| UnixStream::connect_addr(&address)),
                _ => continue,
            };
            match tried {
                Ok(socket) => return Ok(socket),
                Err(error) => last = error,
            }
        }
    }
    Err(last)
}

fn unescape(value: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = value.as_bytes();
    while let [first, others @ ..] = rest {
        let code = others.get(..2).and_then(|code| std::str::from_utf8(code).ok()).and_then(|code| u8::from_str_radix(code, 16).ok());
        match code.filter(|_| *first == b'%') {
            Some(code) => {
                bytes.push(code);
                rest = &others[2..];
            }
            None => {
                bytes.push(*first);
                rest = others;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

impl Bus {
    /// Connects and takes a name, so that apps find this program under it.
    pub fn connect(name: &str) -> std::io::Result<(Self, BufReader<UnixStream>)> {
        Self::connect_to(&std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default(), name)
    }

    pub fn connect_to(address: &str, name: &str) -> std::io::Result<(Self, BufReader<UnixStream>)> {
        // Take it from another program, and do not wait in line.
        Self::connect_with(address, name, 2 | 4)
    }

    /// The same for a program that gives the name away when another one asks for it.
    pub fn connect_for_now(name: &str) -> std::io::Result<(Self, BufReader<UnixStream>)> {
        Self::connect_with(&std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default(), name, 1 | 4)
    }

    fn connect_with(address: &str, name: &str, how: u32) -> std::io::Result<(Self, BufReader<UnixStream>)> {
        let mut socket = connect(address)?;
        let user = unsafe { libc::getuid() }.to_string();
        let code: String = user.bytes().map(|byte| format!("{byte:02x}")).collect();
        socket.write_all(format!("\0AUTH EXTERNAL {code}\r\n").as_bytes())?;
        let mut reader = BufReader::new(socket.try_clone()?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if !line.starts_with("OK ") {
            return Err(Error::new(ErrorKind::PermissionDenied, "The bus did not accept the connection"));
        }
        socket.write_all(b"BEGIN\r\n")?;
        let bus = Bus { socket: Mutex::new(socket), serial: AtomicU32::new(1) };
        bus.ask("Hello", &[]);
        let asked = bus.ask("RequestName", &[Word::Text(name), Word::Number(how)]);
        loop {
            let message = read(&mut reader)?;
            if message.answers != asked {
                continue;
            }
            return match message.body.first().and_then(Data::number) {
                Some(1 | 4) => Ok((bus, reader)),
                _ => Err(Error::new(ErrorKind::AddrInUse, "Another program is using this name")),
            };
        }
    }

    fn send(&self, kind: u8, answers: u32, fields: &[(u8, u8, &str)], words: &[Word]) -> u32 {
        let serial = self.serial.fetch_add(1, Ordering::Relaxed);
        let bytes = compose(kind, serial, answers, fields, words);
        // Without the bus there is no app that could miss it.
        let _ = self.socket.lock().unwrap().write_all(&bytes);
        serial
    }

    /// Asks the bus itself.
    fn ask(&self, member: &str, words: &[Word]) -> u32 {
        self.send(1, 0, &[(1, b'o', "/org/freedesktop/DBus"), (2, b's', NAME), (3, b's', member), (6, b's', NAME)], words)
    }

    /// Asks for the process behind a name. The answer comes with the other messages, under this number.
    pub fn who_is(&self, name: &str) -> u32 {
        self.ask("GetConnectionUnixProcessID", &[Word::Text(name)])
    }

    pub fn answer(&self, to: &Message, words: &[Word]) {
        if to.wants_answer {
            self.send(2, to.serial, &[(6, b's', &to.sender)], words);
        }
    }

    pub fn refuse(&self, to: &Message, name: &str, reason: &str) {
        if to.wants_answer {
            self.send(3, to.serial, &[(4, b's', name), (6, b's', &to.sender)], &[Word::Text(reason)]);
        }
    }

    /// Asks another program the same thing. Its answer comes with the other messages, under this number.
    pub fn hand_on(&self, to: &str, message: &Message, raw: &Raw) -> u32 {
        self.send_raw(1, 0, &[(1, b'o', &message.path), (2, b's', &message.interface), (3, b's', &message.member), (6, b's', to)], raw)
    }

    /// Answers an app with what another program said.
    pub fn hand_back(&self, to: &Message, raw: &Raw) {
        self.send_raw(2, to.serial, &[(6, b's', &to.sender)], raw);
    }

    fn send_raw(&self, kind: u8, answers: u32, fields: &[(u8, u8, &str)], raw: &Raw) -> u32 {
        let serial = self.serial.fetch_add(1, Ordering::Relaxed);
        let _ = self.socket.lock().unwrap().write_all(&frame(kind, serial, answers, fields, raw));
        serial
    }

    /// Asks a program for something whose answer nobody waits for.
    pub fn call(&self, to: &str, path: &str, interface: &str, member: &str) {
        self.send(1, 0, &[(1, b'o', path), (2, b's', interface), (3, b's', member), (6, b's', to)], &[]);
    }

    /// Tells one app that something happened.
    pub fn signal(&self, to: &str, path: &str, interface: &str, member: &str, words: &[Word]) {
        self.send(4, 0, &[(1, b'o', path), (2, b's', interface), (3, b's', member), (6, b's', to)], words);
    }
}

/// The next message. One that makes no sense is left out.
pub fn read(reader: &mut impl Read) -> std::io::Result<Message> {
    read_whole(reader).map(|(message, _)| message)
}

/// The same, with what it carries. That is missing when it was written by another kind of computer.
pub fn read_whole(reader: &mut impl Read) -> std::io::Result<(Message, Option<Raw>)> {
    loop {
        let mut start = [0; 16];
        reader.read_exact(&mut start)?;
        let (head, body) = lengths(&start).ok_or_else(|| Error::new(ErrorKind::InvalidData, "A message is too large"))?;
        let mut bytes = start.to_vec();
        bytes.resize(head + body, 0);
        reader.read_exact(&mut bytes[16..])?;
        if let Some((message, kinds)) = parse(&bytes, head) {
            let raw = (bytes[0] == b'l').then(|| Raw { kinds, body: bytes.split_off(head) });
            return Ok((message, raw));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Notify" with a dictionary, as notify-send writes it.
    fn call() -> Vec<u8> {
        let mut body = Writer::default();
        body.text("Mail");
        body.number(0);
        body.text("");
        body.text("Hello");
        body.text("How are you?");
        // One pair of actions.
        body.number(0);
        let start = body.0.len();
        body.text("default");
        body.text("Open");
        let length = (body.0.len() - start) as u32;
        body.0[start - 4..start].copy_from_slice(&length.to_le_bytes());
        // Two hints: a byte, and a picture of one dot.
        body.number(0);
        let room = body.0.len();
        body.align(8);
        let start = body.0.len();
        body.text("urgency");
        body.0.extend([1, b'y', 0, 2]);
        body.align(8);
        body.text("image-data");
        body.0.push(10);
        body.0.extend(b"(iiibiiay)\0");
        body.align(8);
        [1, 1, 4, 1, 8, 4, 4].iter().for_each(|number| body.number(*number));
        body.0.extend([9, 8, 7, 6]);
        let length = (body.0.len() - start) as u32;
        body.0[room - 4..room].copy_from_slice(&length.to_le_bytes());
        body.number(5000);
        let mut head = Writer(vec![b'l', 1, 0, 1]);
        head.number(body.0.len() as u32);
        head.number(7);
        head.number(0);
        head.field(2, b's', |head| head.text("org.freedesktop.Notifications"));
        head.field(3, b's', |head| head.text("Notify"));
        head.field(7, b's', |head| head.text(":1.5"));
        head.field(8, b'g', |head| {
            head.0.push(13);
            head.0.extend(b"susssasa{sv}i\0");
        });
        let length = (head.0.len() - 16) as u32;
        head.0[12..16].copy_from_slice(&length.to_le_bytes());
        head.align(8);
        head.0.extend(body.0);
        head.0
    }

    #[test]
    fn a_call_is_read_whole() {
        let message = read(&mut &call()[..]).unwrap();
        assert_eq!((message.member.as_str(), message.sender.as_str(), message.serial), ("Notify", ":1.5", 7));
        assert!(message.wants_answer);
        assert_eq!(message.body.len(), 8);
        assert_eq!(message.body[4].text(), Some("How are you?"));
        assert_eq!(message.body[5].list()[1].text(), Some("Open"));
        let hints = &message.body[6];
        assert_eq!(hints.get("urgency").and_then(Data::number), Some(2));
        assert_eq!(hints.get("image-data").unwrap().list()[6], Data::Bytes(vec![9, 8, 7, 6]));
        assert_eq!(message.body[7].number(), Some(5000));
    }

    #[test]
    fn broken_messages_do_not_end_the_program() {
        let good = call();
        for end in 0..good.len() {
            assert!(read(&mut &good[..end]).is_err());
        }
        // Any byte can be wrong.
        for at in 0..good.len() {
            for wrong in [0, 1, 0x7f, 0xff, b'a', b'(', b'v'] {
                let mut bytes = good.clone();
                bytes[at] = wrong;
                let _ = read(&mut &bytes[..]);
            }
        }
        let deep = [b'a'; 200];
        assert!(end_of_type(&deep, 0, 0).is_none());
    }

    #[test]
    fn what_is_written_can_be_read() {
        let bytes = compose(4, 3, 9, &[(3, b's', "ActionInvoked"), (6, b's', ":1.5"), (2, b's', "")], &[
            Word::Number(4), Word::Text("de\0fault"), Word::Texts(&["body", "actions"]),
        ]);
        let message = read(&mut &bytes[..]).unwrap();
        assert_eq!((message.kind, message.serial, message.answers, message.member.as_str()), (4, 3, 9, "ActionInvoked"));
        assert_eq!(message.body[0], Data::Number(4));
        assert_eq!(message.body[1].text(), Some("default"));
        assert_eq!(message.body[2].list().len(), 2);
    }

    #[test]
    fn a_message_is_handed_on_as_it_is() {
        let (message, raw) = read_whole(&mut &call()[..]).unwrap();
        let bytes = frame(1, 9, 0, &[(3, b's', "Notify")], &raw.unwrap());
        let again = read(&mut &bytes[..]).unwrap();
        assert_eq!((again.serial, &again.body), (9, &message.body));
    }

    #[test]
    fn filters_and_lists_of_pairs_are_written() {
        let pairs = [("coding".to_owned(), "utf8".to_owned()), ("bom".to_owned(), "true".to_owned())];
        let patterns = [(0, "*.png".to_owned()), (1, "image/jpeg".to_owned())];
        let facts = vec![("choices", Word::Twins(&pairs)), ("current_filter", Word::Filter("Pictures", &patterns))];
        let message = read(&mut &compose(2, 1, 4, &[], &[Word::Number(0), Word::Facts(facts)])[..]).unwrap();
        let (choices, filter) = (message.body[1].get("choices").unwrap(), message.body[1].get("current_filter").unwrap());
        assert_eq!(choices.get("bom").and_then(Data::text), Some("true"));
        assert_eq!(filter.list()[0].text(), Some("Pictures"));
        assert_eq!(filter.list()[1].list()[1].list(), [Data::Number(1), Data::Text("image/jpeg".into())]);
    }

    #[test]
    fn addresses_are_understood() {
        assert_eq!(unescape("/run/a%20b%2fc%"), "/run/a b/c%");
        assert!(connect("tcp:host=example.org").is_err() && connect("").is_err());
        assert!(connect("unix:path=/nowhere/at/all;unix:tmpdir=/tmp").is_err());
    }
}
