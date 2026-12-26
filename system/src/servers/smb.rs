//! Shared folders of Windows, Mac and network disks. The kernel connects them, asked by the small
//! helper universal-os-shares, so nothing runs while they are connected. Only the question which
//! folders a server has needs a program, see mod.rs.

use super::address::Address;
use super::{Server, UNKNOWN};
use crate::run::Answer;
use crate::socket::ask;
use serde_json::json;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

const DOOR: &str = "/run/universal-os-shares.sock";
const PORT: u16 = 445;

/// Where the helper puts it.
pub fn place(id: u64) -> PathBuf {
    Path::new("/run/universal-os-shares").join(unsafe { libc::getuid() }.to_string()).join(id.to_string())
}

fn no_answer(host: &str) -> String {
    format!("“{host}” does not respond. Check whether it is turned on, in the same network, and shares files.")
}

/// The first address at which the server really answers. The kernel would wait for minutes.
fn find(address: &Address) -> Answer<SocketAddr> {
    let port = address.port.unwrap_or(PORT);
    let found = (address.host.as_str(), port).to_socket_addrs().map_err(|_| format!("There is no server with the name “{}”. Its numeric address often helps, such as 192.168.1.10.", address.host))?;
    found.into_iter().find(|one| TcpStream::connect_timeout(one, Duration::from_secs(5)).is_ok()).ok_or_else(|| no_answer(&address.host))
}

/// "OFFICE\mona" as the group and the name.
pub fn names(user: &str) -> (&str, &str) {
    user.split_once(['\\', ';']).unwrap_or(("", user))
}

fn sentence(reason: &str, address: &Address) -> String {
    let host = &address.host;
    match reason {
        "password" => "The name or the password is not correct, or this user may not open this folder.".into(),
        "expired" => "This password is too old. Choose a new one on the server.".into(),
        "folder" => "The server responds, but it does not have this folder.".into(),
        "silent" => no_answer(host),
        "old" => format!("“{host}” only supports a very old version of the protocol, which is no longer safe. Updating it often helps."),
        other => other.into(),
    }
}

pub fn connect(server: &Server, password: &str) -> Answer<()> {
    let address = &server.address;
    let (share, path) = address.path.split_once('/').unwrap_or((&address.path, ""));
    let found = find(address)?;
    let (domain, user) = names(&address.user);
    let request = json!({
        "ask": "connect", "id": server.id, "host": address.host, "ip": found.ip().to_string(), "port": found.port(), "share": share, "path": path,
        "user": if user.is_empty() { "guest" } else { user }, "domain": domain, "password": password,
    });
    ask(DOOR, &request, |_| ()).map(drop).map_err(|reason| sentence(&reason, address))
}

pub fn leave(id: u64) -> Answer<()> {
    if !place(id).exists() && place(id).symlink_metadata().is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound) {
        return Ok(());
    }
    ask(DOOR, &json!({ "ask": "leave", "id": id }), |_| ()).map(drop).map_err(|_| UNKNOWN.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::servers::address::read;

    #[test]
    fn a_name_can_have_a_group() {
        assert_eq!(names("OFFICE\\mona"), ("OFFICE", "mona"));
        assert_eq!(names("mona@office.org"), ("", "mona@office.org"));
    }

    #[test]
    fn reasons_are_sentences() {
        let nas = read("smb://nas/films").unwrap();
        for (reason, words) in [("password", "password"), ("folder", "does not have this folder"), ("silent", "“nas” does not respond"), ("old", "very old"), ("Something odd", "Something odd")] {
            assert!(sentence(reason, &nas).contains(words));
        }
    }
}
