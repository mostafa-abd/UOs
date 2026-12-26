//! A small HTTP client for calendars, contacts and signing in. It speaks only encrypted, checks
//! every certificate (mail/net.rs), and follows no redirect by itself, so that a password never
//! goes to a server that nobody has seen.

use super::xml;
use crate::mail::accounts::Server;
use crate::mail::imap::base64;
use crate::mail::net::Wire;
use crate::run::Answer;
use std::collections::HashMap;

/// A calendar of many years in one answer.
const LARGEST: usize = 48 << 20;
const LONGEST_LINE: usize = 64 << 10;
const MOST_HEADERS: usize = 200;
/// How such an answer begins, so that others can tell it from a lost connection.
pub const REFUSED: &str = "The server did not accept the user name or the password";

/* ---------- Addresses ---------- */

#[derive(Clone, Debug, PartialEq)]
pub struct Url {
    pub host: String,
    pub port: u16,
    /// Begins with "/", with what follows a "?".
    pub path: String,
}

/// Signs that cannot stand in an address, and that would begin a line of their own in a request.
fn is_path(text: &str) -> bool {
    text.len() <= 4000 && text.bytes().all(|letter| letter.is_ascii_graphic())
}

impl Url {
    /// "https://cloud.example.org/dav" or the same without its beginning.
    pub fn parse(text: &str) -> Answer<Url> {
        let bad = || "This address of a server cannot be used".to_owned();
        let text = text.trim();
        let rest = match text.split_once("://") {
            Some((way, rest)) if way.eq_ignore_ascii_case("https") => rest,
            Some((way, _)) if way.eq_ignore_ascii_case("http") => return Err("This address is not encrypted. Use one that begins with https://".into()),
            Some(_) => return Err(bad()),
            None => text,
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (place, path) = rest.split_at(end);
        let (host, port) = match place.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().ok().filter(|port| *port > 0).ok_or_else(bad)?),
            None => (place, 443),
        };
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        let good = !host.is_empty() && host.len() <= 253 && host.bytes().all(|letter| letter.is_ascii_alphanumeric() || b".-".contains(&letter));
        let path = path.split('#').next().unwrap_or_default();
        let path = if path.starts_with('/') { path.to_owned() } else { format!("/{path}") };
        if good && is_path(&path) { Ok(Url { host, port, path }) } else { Err(bad()) }
    }

    /// An address as a server writes it, seen from this one: whole, or only its path.
    pub fn join(&self, href: &str) -> Answer<Url> {
        let href = href.trim();
        if href.contains("://") {
            return Url::parse(href);
        }
        let path = if href.starts_with('/') {
            href.to_owned()
        } else {
            let own = self.path.split('?').next().unwrap_or_default();
            format!("{}{href}", &own[..=own.rfind('/').unwrap_or(0)])
        };
        if !is_path(&path) || path.starts_with("//") {
            return Err("The server sent an address that cannot be used".into());
        }
        Ok(Url { path, ..self.clone() })
    }

    pub fn show(&self) -> String {
        if self.port == 443 { format!("https://{}{}", self.host, self.path) } else { format!("https://{}:{}{}", self.host, self.port, self.path) }
    }

    /// Whether a password for one server may go to another: only within the same house, such as
    /// from caldav.icloud.com to p12-caldav.icloud.com.
    pub fn is_near(&self, other: &Url) -> bool {
        fn house(host: &str) -> &str {
            let parts: Vec<&str> = host.split('.').collect();
            // "co.uk" and its like belong to nobody.
            let short = parts.len() >= 2 && parts[parts.len() - 1].len() == 2 && parts[parts.len() - 2].len() <= 3;
            let most = if short { 3 } else { 2 };
            if parts.len() <= most { host } else { &host[host.len() - parts[parts.len() - most..].join(".").len()..] }
        }
        self.host == other.host || house(&self.host) == house(&other.host)
    }
}

/// One way of writing for a path, because servers write "@" and "%40" as they like.
pub fn canon(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = String::with_capacity(path.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| path.get(at + 1..at + 3).and_then(|code| u8::from_str_radix(code, 16).ok())).flatten();
        let letter = code.unwrap_or(bytes[at]);
        // A "/" that was written as a number is a part of a name.
        if letter.is_ascii_alphanumeric() || b"-._~".contains(&letter) || (letter == b'/' && code.is_none()) {
            out.push(letter as char);
        } else {
            out += &format!("%{letter:02X}");
        }
        at += if code.is_some() { 3 } else { 1 };
    }
    out
}

/* ---------- Requests ---------- */

pub enum Pass {
    None,
    Password { user: String, password: String },
    Token(String),
}

impl Pass {
    fn header(&self) -> Option<String> {
        match self {
            Pass::None => None,
            Pass::Password { user, password } => Some(format!("Basic {}", base64(format!("{user}:{password}").as_bytes()))),
            Pass::Token(token) => Some(format!("Bearer {token}")),
        }
    }
}

pub struct Reply {
    pub status: u16,
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(own, _)| own == name).map(|(_, value)| value.as_str())
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// All answers of a server about several things.
    pub fn xml(&self) -> Answer<xml::Node> {
        xml::parse(&self.text())
    }

    pub fn is_good(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// What people can do with an answer that is not good.
    pub fn trouble(&self) -> String {
        match self.status {
            401 => REFUSED.into(),
            403 => "The server does not allow this (403)".into(),
            404 | 410 => format!("This no longer exists on the server ({})", self.status),
            413 | 507 => format!("There is not enough space for this on the server ({})", self.status),
            429 | 503 => format!("The server is busy. The request will be repeated later ({})", self.status),
            _ => format!("The server answered with an error ({})", self.status),
        }
    }
}

/// Keeps its connections open between requests.
pub struct Client {
    pub pass: Pass,
    open: HashMap<(String, u16), Wire>,
}

/// The connection was made for mail, and so its messages speak of a mail server.
fn plain(reason: String) -> String {
    reason.replace("mail server", "server")
}

impl Client {
    pub fn new(pass: Pass) -> Client {
        Client { pass, open: HashMap::new() }
    }

    /// Asks with the password or the token.
    pub fn ask(&mut self, method: &str, url: &Url, headers: &[(&str, &str)], body: &str) -> Answer<Reply> {
        let pass = self.pass.header();
        self.send(method, url, headers, body, pass)
    }

    /// Asks without telling who asks.
    pub fn ask_openly(&mut self, method: &str, url: &Url, headers: &[(&str, &str)], body: &str) -> Answer<Reply> {
        self.send(method, url, headers, body, None)
    }

    fn send(&mut self, method: &str, url: &Url, headers: &[(&str, &str)], body: &str, pass: Option<String>) -> Answer<Reply> {
        let port = if url.port == 443 { String::new() } else { format!(":{}", url.port) };
        let mut head = format!("{method} {} HTTP/1.1\r\nHost: {}{port}\r\nUser-Agent: UniversalOS\r\nAccept-Encoding: identity\r\n", url.path, url.host);
        for (name, value) in headers.iter().copied().chain(pass.as_deref().map(|pass| ("Authorization", pass))) {
            if value.bytes().any(|letter| letter < b' ' || letter == 127) {
                return Err("This cannot be sent to a server".into());
            }
            head += &format!("{name}: {value}\r\n");
        }
        if !body.is_empty() || ["PUT", "POST"].contains(&method) {
            head += &format!("Content-Length: {}\r\n", body.len());
        }
        let request = format!("{head}\r\n{body}");
        let place = (url.host.clone(), url.port);
        // A connection from before can be closed by now, and then a new one is made once.
        if let Some(mut wire) = self.open.remove(&place) {
            if let Ok((reply, stays)) = exchange(&mut wire, method, &request) {
                if stays {
                    self.open.insert(place, wire);
                }
                return Ok(reply);
            }
        }
        let server = Server { host: url.host.clone(), port: url.port, starttls: false, user: String::new() };
        let mut wire = Wire::open(&server).map_err(plain)?;
        let (reply, stays) = exchange(&mut wire, method, &request).map_err(plain)?;
        if stays {
            self.open.insert(place, wire);
        }
        Ok(reply)
    }
}

fn line(wire: &mut Wire) -> Answer<String> {
    let mut bytes = Vec::new();
    wire.line(&mut bytes, LONGEST_LINE)?;
    Ok(String::from_utf8_lossy(&bytes).trim_end().to_owned())
}

/// The answer, and whether the connection can be used again.
fn exchange(wire: &mut Wire, method: &str, request: &str) -> Answer<(Reply, bool)> {
    let bad = || "The answer of the server was not understood".to_owned();
    wire.send(request.as_bytes())?;
    let (mut reply, version) = loop {
        let first = line(wire)?;
        let (version, rest) = first.split_once(' ').filter(|(version, _)| version.starts_with("HTTP/1.")).ok_or_else(bad)?;
        let status = rest.get(..3).and_then(|code| code.parse().ok()).ok_or_else(bad)?;
        let mut headers = Vec::new();
        loop {
            let line = line(wire)?;
            if line.is_empty() {
                break;
            }
            if headers.len() >= MOST_HEADERS {
                return Err(bad());
            }
            if let Some((name, value)) = line.split_once(':') {
                headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
            }
        }
        // "Go on" and its like are no answers yet.
        if status >= 200 {
            break (Reply { status, headers, body: Vec::new() }, version.to_owned());
        }
    };
    let has = |name: &str, word: &str| reply.headers.iter().any(|(own, value)| own == name && value.to_ascii_lowercase().contains(word));
    let mut stays = version != "HTTP/1.0" && !has("connection", "close");
    let too_large = || "The server sent more data than this computer can process".to_owned();
    let mut body = Vec::new();
    if method == "HEAD" || matches!(reply.status, 204 | 304) {
        // Nothing follows.
    } else if has("transfer-encoding", "chunked") {
        loop {
            let size = line(wire)?;
            let size = usize::from_str_radix(size.split(';').next().unwrap_or_default().trim(), 16).map_err(|_| bad())?;
            if size > LARGEST || body.len() + size > LARGEST {
                return Err(too_large());
            }
            if size == 0 {
                while !line(wire)?.is_empty() {}
                break;
            }
            wire.exact(&mut body, size)?;
            line(wire)?;
        }
    } else if let Some(size) = reply.header("content-length") {
        let size: usize = size.parse().map_err(|_| bad())?;
        if size > LARGEST {
            return Err(too_large());
        }
        wire.exact(&mut body, size)?;
    } else {
        // It goes on until the server closes the connection.
        stays = false;
        while body.len() < LARGEST && wire.line(&mut body, LARGEST).is_ok() {}
    }
    reply.body = body;
    Ok((reply, stays))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_read_and_joined() {
        let url = Url::parse("cloud.Example.org/nextcloud").unwrap();
        assert_eq!(url.show(), "https://cloud.example.org/nextcloud");
        assert_eq!(url.join("/dav/a%40b/").unwrap().show(), "https://cloud.example.org/dav/a%40b/");
        assert_eq!(url.join("x.ics").unwrap().path, "/x.ics");
        assert_eq!(url.join("https://other.org:8443/x").unwrap().show(), "https://other.org:8443/x");
        for text in ["http://example.org", "ftp://example.org", "", "https://", "https://a b/", "https://a/b c", "https://a/\r\nX: y", "https://me@example.org/", "https://a:0/", "//x"] {
            assert!(Url::parse(text).is_err(), "{text}");
        }
        assert!(url.join("//evil.org/x").is_err() && url.join("/a\r\nb").is_err() && url.join("http://cloud.example.org/").is_err());
    }

    #[test]
    fn a_password_stays_in_its_house() {
        let near = |a: &str, b: &str| Url::parse(a).unwrap().is_near(&Url::parse(b).unwrap());
        assert!(near("caldav.icloud.com", "p12-caldav.icloud.com") && near("example.org", "dav.example.org"));
        assert!(!near("example.org", "example.com") && !near("a.co.uk", "b.co.uk") && !near("evil-icloud.com", "icloud.com"));
        assert!(near("dav.a.co.uk", "a.co.uk"));
    }

    #[test]
    fn paths_have_one_way_of_writing() {
        assert_eq!(canon("/a@b/c d%2fe%40/ä.ics"), "/a%40b/c%20d%2Fe%40/%C3%A4.ics");
        assert_eq!(canon(&canon("/a@b/%zz")), canon("/a@b/%zz"));
    }
}
