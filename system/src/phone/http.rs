//! The part of HTTP that is needed to send files to other devices and to take files from them.

use crate::run::Answer;
use serde_json::Value;
use std::io::{Error, ErrorKind, Read, Result, Write};

const LONGEST_HEAD: usize = 32 * 1024;
/// Everything that is no file.
const LARGEST_NOTE: u64 = 4 << 20;

/// One connection, with what was read too early.
pub struct Http<S> {
    pub socket: S,
    buffer: Vec<u8>,
}

/// The first line and the fields of a request or an answer.
#[derive(Debug, PartialEq)]
pub struct Head {
    first: Vec<String>,
    fields: Vec<(String, String)>,
}

impl Head {
    fn read(text: &str) -> Option<Head> {
        let mut lines = text.split("\r\n");
        let first: Vec<String> = lines.next()?.splitn(3, ' ').map(str::to_owned).collect();
        let fields = lines.filter(|line| !line.is_empty()).map(|line| line.split_once(':').map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_owned())));
        Some(Head { first, fields: fields.collect::<Option<_>>()? })
    }

    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    pub fn method(&self) -> &str {
        self.first.first().map_or("", String::as_str)
    }

    fn target(&self) -> (&str, &str) {
        let target = self.first.get(1).map_or("", String::as_str);
        target.split_once('?').unwrap_or((target, ""))
    }

    pub fn path(&self) -> &str {
        self.target().0
    }

    /// A value from the end of the address.
    pub fn asked(&self, name: &str) -> String {
        let pairs = self.target().1.split('&').filter_map(|pair| pair.split_once('='));
        pairs.into_iter().find(|(key, _)| *key == name).map(|(_, value)| decode(value)).unwrap_or_default()
    }

    pub fn status(&self) -> u16 {
        self.first.get(1).and_then(|status| status.parse().ok()).unwrap_or(0)
    }

    pub fn length(&self) -> Option<u64> {
        self.field("content-length").and_then(|length| length.parse().ok())
    }

    fn is_chunked(&self) -> bool {
        self.field("transfer-encoding").is_some_and(|encoding| encoding.to_ascii_lowercase().contains("chunked"))
    }
}

/// "Plan%20A+B" becomes "Plan A B".
pub fn decode(text: &str) -> String {
    let (mut bytes, mut rest) = (Vec::new(), text.as_bytes());
    while let [first, after @ ..] = rest {
        let value = after.get(..2).filter(|_| *first == b'%').and_then(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok());
        bytes.push(value.unwrap_or(if *first == b'+' { b' ' } else { *first }));
        rest = if value.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn encode(text: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte);
    text.bytes().map(|byte| if plain(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

#[derive(Debug)]
enum Left {
    /// This many bytes.
    Size(u64),
    /// Until the connection ends.
    All,
    /// This many bytes, and then a line that says how many come after them.
    Part(u64),
    Nothing,
}

/// What comes after the head.
pub struct Body<'a, S> {
    http: &'a mut Http<S>,
    left: Left,
}

fn broken(words: &str) -> Error {
    Error::new(ErrorKind::InvalidData, words)
}

impl<S: Read + Write> Http<S> {
    pub fn new(socket: S) -> Http<S> {
        Http { socket, buffer: Vec::new() }
    }

    fn more(&mut self) -> Result<usize> {
        let mut part = [0; 8192];
        let size = self.socket.read(&mut part)?;
        self.buffer.extend(&part[..size]);
        Ok(size)
    }

    /// Everything until `end`, which is taken away too.
    fn until(&mut self, end: &[u8], longest: usize) -> Result<String> {
        let mut from = 0;
        loop {
            if let Some(at) = self.buffer[from..].windows(end.len()).position(|part| part == end) {
                let text = String::from_utf8_lossy(&self.buffer[..from + at]).into_owned();
                self.buffer.drain(..from + at + end.len());
                return Ok(text);
            }
            from = self.buffer.len().saturating_sub(end.len());
            if self.buffer.len() > longest || self.more()? == 0 {
                return Err(broken("This is not a valid web request"));
            }
        }
    }

    pub fn head(&mut self) -> Result<Head> {
        Head::read(&self.until(b"\r\n\r\n", LONGEST_HEAD)?).ok_or_else(|| broken("This is not a valid web request"))
    }

    pub fn body(&mut self, head: &Head, is_answer: bool) -> Body<'_, S> {
        let left = match head.length() {
            _ if head.is_chunked() => Left::Part(0),
            Some(size) => Left::Size(size),
            None if is_answer => Left::All,
            None => Left::Nothing,
        };
        // The first part has no line of its own before it.
        let mut body = Body { http: self, left };
        if matches!(body.left, Left::Part(_)) && body.next_part().is_err() {
            body.left = Left::Size(u64::MAX);
        }
        body
    }

    /// A small text, such as JSON.
    pub fn note(&mut self, head: &Head, is_answer: bool) -> Result<Value> {
        let mut bytes = Vec::new();
        self.body(head, is_answer).take(LARGEST_NOTE).read_to_end(&mut bytes)?;
        Ok(serde_json::from_slice(&bytes).unwrap_or_default())
    }

    pub fn answer(&mut self, status: u16, fields: &str, body: &[u8]) -> Result<()> {
        self.start_answer(status, fields, body.len() as u64)?;
        self.socket.write_all(body)?;
        self.socket.flush()
    }

    pub fn start_answer(&mut self, status: u16, fields: &str, length: u64) -> Result<()> {
        let words = match status {
            200 => "OK",
            204 => "No Content",
            400 => "Bad Request",
            403 => "Forbidden",
            404 => "Not Found",
            409 => "Conflict",
            _ => "Error",
        };
        let head = format!("HTTP/1.1 {status} {words}\r\n{fields}Content-Length: {length}\r\nConnection: close\r\n\r\n");
        self.socket.write_all(head.as_bytes())
    }

    pub fn ask(&mut self, method: &str, target: &str, host: &str, kind: &str, length: u64) -> Result<()> {
        let head = format!("{method} {target} HTTP/1.1\r\nHost: {host}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
        self.socket.write_all(head.as_bytes())
    }
}

impl<S: Read + Write> Body<'_, S> {
    fn next_part(&mut self) -> Result<()> {
        let line = self.http.until(b"\r\n", 100)?;
        let size = u64::from_str_radix(line.split(';').next().unwrap_or_default().trim(), 16).map_err(|_| broken("The size of a part is missing"))?;
        self.left = if size == 0 { Left::Nothing } else { Left::Part(size) };
        Ok(())
    }
}

impl<S: Read + Write> Read for Body<'_, S> {
    fn read(&mut self, into: &mut [u8]) -> Result<usize> {
        let most = match self.left {
            Left::Nothing | Left::Size(0) => return Ok(0),
            Left::Size(size) | Left::Part(size) => into.len().min(usize::try_from(size).unwrap_or(usize::MAX)),
            Left::All => into.len(),
        };
        if most == 0 {
            return Ok(0);
        }
        let size = if self.http.buffer.is_empty() {
            self.http.socket.read(&mut into[..most])?
        } else {
            let size = most.min(self.http.buffer.len());
            into[..size].copy_from_slice(&self.http.buffer[..size]);
            self.http.buffer.drain(..size);
            size
        };
        if size == 0 {
            return if matches!(self.left, Left::All) { Ok(0) } else { Err(ErrorKind::UnexpectedEof.into()) };
        }
        match &mut self.left {
            Left::Size(left) => *left -= size as u64,
            Left::Part(left) => {
                *left -= size as u64;
                if *left == 0 {
                    self.http.until(b"\r\n", 10)?;
                    self.next_part()?;
                }
            }
            Left::All | Left::Nothing => {}
        }
        Ok(size)
    }
}

pub fn words(error: Error) -> String {
    match error.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => "The other device did not respond in time".into(),
        ErrorKind::ConnectionRefused | ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => "The other device cannot be reached".into(),
        _ => format!("The connection was interrupted: {error}"),
    }
}

/// Asks for something small and gets something small.
pub fn exchange<S: Read + Write>(socket: S, method: &str, target: &str, host: &str, note: &Value) -> Answer<(u16, Value)> {
    let mut http = Http::new(socket);
    let body = note.to_string();
    http.ask(method, target, host, "application/json", body.len() as u64).and_then(|()| http.socket.write_all(body.as_bytes())).and_then(|()| http.socket.flush()).map_err(words)?;
    let head = http.head().map_err(words)?;
    let note = if head.status() == 204 { Value::Null } else { http.note(&head, true).unwrap_or_default() };
    Ok((head.status(), note))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tape(std::io::Cursor<Vec<u8>>, Vec<u8>);

    impl Read for Tape {
        /// Gives little at once, as a slow network does.
        fn read(&mut self, into: &mut [u8]) -> Result<usize> {
            let most = into.len().min(7);
            self.0.read(&mut into[..most])
        }
    }

    impl Write for Tape {
        fn write(&mut self, bytes: &[u8]) -> Result<usize> {
            self.1.write(bytes)
        }

        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }

    fn tape(text: &str) -> Http<Tape> {
        Http::new(Tape(std::io::Cursor::new(text.as_bytes().to_vec()), Vec::new()))
    }

    #[test]
    fn requests_are_read() {
        let mut http = tape("POST /up?name=Plan%20A%2FB.txt&x=1 HTTP/1.1\r\nHost: a\r\nContent-Length: 5\r\n\r\nhelloREST");
        let head = http.head().unwrap();
        assert_eq!((head.method(), head.path(), head.asked("name").as_str(), head.asked("y").as_str()), ("POST", "/up", "Plan A/B.txt", ""));
        let mut body = String::new();
        http.body(&head, false).read_to_string(&mut body).unwrap();
        assert_eq!(body, "hello");
    }

    #[test]
    fn parts_are_put_together() {
        let mut http = tape("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5;x=1\r\nhello\r\nb\r\n and so on.\r\n0\r\n\r\n");
        let head = http.head().unwrap();
        assert_eq!(head.status(), 200);
        let mut body = String::new();
        http.body(&head, true).read_to_string(&mut body).unwrap();
        assert_eq!(body, "hello and so on.");
    }

    #[test]
    fn what_is_cut_off_is_an_error() {
        for text in ["PUT / HTTP/1.1\r\nContent-Length: 50\r\n\r\nshort", "PUT / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n9\r\nshort", "PUT / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n"] {
            let mut http = tape(text);
            let head = http.head().unwrap();
            assert!(http.body(&head, false).read_to_end(&mut Vec::new()).is_err(), "{text}");
        }
        assert!(tape("GET / HTTP/1.1\r\nno end").head().is_err());
        assert!(tape(&"x".repeat(100_000)).head().is_err());
    }

    #[test]
    fn names_in_addresses() {
        for name in ["Große Datei & mehr?.txt", "صورة.jpg", "100%.txt", "a+b"] {
            assert_eq!(decode(&encode(name)), name);
        }
        assert_eq!(decode("%zz%4"), "%zz%4");
    }
}
