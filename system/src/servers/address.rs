//! Addresses of servers as people type them: "smb://server/films", "\\server\films",
//! "sftp://mona@host:2222/data". Everything that goes on to other programs is checked here.

use crate::run::Answer;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Shared folders of Windows, Mac and network disks.
    Smb,
    Sftp,
    WebDav,
    Ftp,
    /// Disks of companies on the internet, which ask for a sign-in on their own page.
    Drive,
    OneDrive,
    Dropbox,
}

pub const KINDS: [(Kind, &str); 7] = [
    (Kind::Smb, "smb"), (Kind::Sftp, "sftp"), (Kind::WebDav, "webdav"), (Kind::Ftp, "ftp"), (Kind::Drive, "drive"), (Kind::OneDrive, "onedrive"),
    (Kind::Dropbox, "dropbox"),
];

impl Kind {
    pub fn read(name: &str) -> Option<Kind> {
        KINDS.iter().find(|(_, known)| *known == name).map(|(kind, _)| *kind)
    }
    pub fn name(self) -> &'static str {
        KINDS.iter().find(|(kind, _)| *kind == self).map_or("", |(_, name)| name)
    }
    /// Whether rclone connects it, which is not in the system from the start.
    pub fn needs_tool(self) -> bool {
        !matches!(self, Kind::Smb | Kind::Sftp)
    }
    pub fn is_cloud(self) -> bool {
        matches!(self, Kind::Drive | Kind::OneDrive | Kind::Dropbox)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub kind: Kind,
    pub host: String,
    pub port: Option<u16>,
    /// The share and the folder in it, without a slash at the ends.
    pub path: String,
    pub user: String,
    /// Whether the way to a WebDAV or FTP server is encrypted.
    pub secure: bool,
}

/// "%20" is a space. What does not make sense stays as it is.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut plain, mut at) = (Vec::new(), 0);
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| text.get(at + 1..at + 3)).flatten().and_then(|code| u8::from_str_radix(code, 16).ok());
        plain.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&plain).into_owned()
}

/// A name, or an address of IPv4 or IPv6. A line of an option cannot begin in it.
fn good_host(host: &str) -> bool {
    let is_name = (1..=253).contains(&host.len())
        && !host.starts_with(['-', '.'])
        && host.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-._".contains(&byte));
    is_name || host.parse::<std::net::Ipv6Addr>().is_ok()
}

fn good_text(text: &str, longest: usize) -> bool {
    text.len() <= longest && !text.chars().any(char::is_control)
}

/// It stands in front of the server in a command, so it cannot look like an option.
pub fn good_user(user: &str) -> bool {
    good_text(user, 200) && !user.starts_with('-')
}

const UNCLEAR: &str = "This is not the address of a server. It looks like smb://server/folder";

pub fn read(text: &str) -> Answer<Address> {
    let text = text.trim();
    // The way in which Windows writes it.
    let windows = text.strip_prefix("\\\\").map(|rest| format!("smb://{}", rest.replace('\\', "/")));
    let text = windows.as_deref().unwrap_or(text);
    let (scheme, rest) = text.split_once("://").ok_or(UNCLEAR)?;
    let (kind, secure) = match scheme.to_ascii_lowercase().as_str() {
        "smb" | "cifs" => (Kind::Smb, true),
        "sftp" | "ssh" => (Kind::Sftp, true),
        "https" | "davs" | "webdavs" => (Kind::WebDav, true),
        "http" | "dav" | "webdav" => (Kind::WebDav, false),
        "ftps" => (Kind::Ftp, true),
        "ftp" => (Kind::Ftp, false),
        _ => return Err(UNCLEAR.into()),
    };
    let (place, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (user, place) = place.rsplit_once('@').unwrap_or(("", place));
    // A password in an address would be seen by everybody who sees the address.
    let user = decode(user.split(':').next().unwrap_or_default());
    let (host, port) = match place.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
        Some((host, port)) => (host, port.strip_prefix(':')),
        None => place.split_once(':').map_or((place, None), |(host, port)| (host, Some(port))),
    };
    let port = port.map(|port| port.parse::<u16>().ok().filter(|port| *port > 0).ok_or("This port cannot be used")).transpose()?;
    let path = decode(path.split(['?', '#']).next().unwrap_or_default()).trim_matches('/').to_owned();
    let has_step = path.split('/').any(|part| part == "..");
    if !good_host(host) || !good_text(&path, 1000) || !good_user(&user) || has_step {
        return Err(UNCLEAR.into());
    }
    Ok(Address { kind, host: host.to_owned(), port, path, user, secure })
}

impl Address {
    pub fn host_part(&self) -> String {
        if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() }
    }

    /// How it is shown, and typed again.
    pub fn text(&self) -> String {
        let scheme = match (self.kind, self.secure) {
            (Kind::Smb, _) => "smb",
            (Kind::Sftp, _) => "sftp",
            (Kind::WebDav, true) => "https",
            (Kind::WebDav, false) => "http",
            (Kind::Ftp, true) => "ftps",
            (Kind::Ftp, false) => "ftp",
            (kind, _) => return kind.name().to_owned(),
        };
        let port = self.port.map_or_else(String::new, |port| format!(":{port}"));
        format!("{scheme}://{}{port}/{}", self.host_part(), self.path).trim_end_matches('/').to_owned()
    }

    /// A name for the sidebar: the last folder, and the server when there is none.
    pub fn label(&self) -> String {
        match self.path.rsplit('/').next().filter(|last| !last.is_empty()) {
            Some(last) if self.kind != Kind::WebDav => format!("{last} on {}", self.host),
            _ => self.host.clone(),
        }
    }

    pub fn save(&self) -> Value {
        json!({ "kind": self.kind.name(), "host": self.host, "port": self.port, "path": self.path, "user": self.user, "secure": self.secure })
    }

    /// Reads what was saved, as carefully as what is typed.
    pub fn load(value: &Value) -> Option<Address> {
        let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
        let kind = Kind::read(value["kind"].as_str()?)?;
        let port = value["port"].as_u64().and_then(|port| u16::try_from(port).ok());
        let address = Address { kind, host: text("host"), port, path: text("path"), user: text("user"), secure: value["secure"] == true };
        let is_good = (kind.is_cloud() || good_host(&address.host)) && good_text(&address.path, 1000) && good_user(&address.user);
        is_good.then_some(address)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_read_as_people_type_them() {
        let all = |text: &str| read(text).map(|address| (address.kind, address.host.clone(), address.port, address.path.clone(), address.user.clone())).unwrap();
        assert_eq!(all("smb://server/My%20Films/"), (Kind::Smb, "server".into(), None, "My Films".into(), String::new()));
        assert_eq!(all(r"\\SERVER\public\music"), (Kind::Smb, "SERVER".into(), None, "public/music".into(), String::new()));
        assert_eq!(all("sftp://mona:secret@192.168.1.5:2222/data"), (Kind::Sftp, "192.168.1.5".into(), Some(2222), "data".into(), "mona".into()));
        assert_eq!(all("ssh://[fd00::5]"), (Kind::Sftp, "fd00::5".into(), None, String::new(), String::new()));
        let cloud = read("https://cloud.example.org/remote.php/dav/files/mona?x#y").unwrap();
        assert_eq!((cloud.kind, cloud.secure, cloud.path.as_str()), (Kind::WebDav, true, "remote.php/dav/files/mona"));
        assert_eq!(cloud.text(), "https://cloud.example.org/remote.php/dav/files/mona");
        assert_eq!((read("smb://nas/films").unwrap().label(), read("smb://nas").unwrap().label()), ("films on nas".into(), "nas".into()));
    }

    #[test]
    fn nothing_can_be_slipped_in() {
        for text in ["", "server", "file:///etc", "smb://", "smb://-oProxyCommand=x/a", "sftp://a b/", "smb://x\ny/", "smb://x/..", "smb://x/a/%2e%2e/b",
            "smb://x:0/", "smb://x:99999/", "smb://x/a%0ab", "sftp://a%0ab@x/", "sftp://-oProxyCommand=x@y/", "javascript://x"] {
            assert!(read(text).is_err(), "{text}");
        }
    }

    #[test]
    fn what_was_saved_comes_back() {
        for text in ["smb://nas:4450/a b/c", "ftps://x.org", "sftp://[fd00::5]:22/d"] {
            let address = read(text).unwrap();
            assert_eq!(Address::load(&address.save()), Some(address.clone()));
            assert_eq!(read(&address.text()).unwrap(), address);
        }
        assert_eq!(Address::load(&json!({ "kind": "smb", "host": "-x" })), None);
        assert!(Address::load(&json!({ "kind": "drive" })).is_some());
    }
}
