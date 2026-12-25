//! Connects shared folders of Windows, Mac and network disks for the user. The kernel knows how to
//! do it, but it only listens to root, and that is all this helper is for. It is started by systemd
//! when the bridge asks for something. See docs/servers.md.
//!
//! { "ask": "connect", "id", "host", "ip", "port", "share", "path", "user", "domain", "password" }
//! { "ask": "leave", "id" }
//!
//! A folder always lands at /run/universal-os-shares/<user>/<id>, belongs to that user alone, and
//! cannot bring programs with more rights, devices or links that lead out of it.

#[allow(dead_code)]
#[path = "../../socket.rs"]
mod socket;
#[allow(dead_code)]
#[path = "../../run.rs"]
mod run;

use run::Answer;
use serde_json::{json, Value};
use std::ffi::CString;
use std::fs::{self, DirBuilder};
use std::io;
use std::net::IpAddr;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::Duration;

const PLACES: &str = "/run/universal-os-shares";
/// The numbers of servers, see servers/mod.rs of the bridge.
const IDS: std::ops::Range<u64> = 2_000_000..3_000_000;

/// What was asked, after everything in it was looked at.
#[derive(Debug, PartialEq)]
struct Wish {
    source: String,
    ip: String,
    port: u16,
    user: String,
    domain: String,
    password: String,
}

fn plain<'a>(request: &'a Value, key: &str, longest: usize) -> Answer<&'a str> {
    let text = request[key].as_str().unwrap_or_default();
    let is_good = text.len() <= longest && !text.chars().any(char::is_control);
    if is_good { Ok(text) } else { Err(format!("This {key} cannot be used")) }
}

fn read(request: &Value) -> Answer<Wish> {
    let host = plain(request, "host", 253)?;
    let is_name = !host.is_empty() && host.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-._".contains(&byte));
    // The form in which Windows writes an address of IPv6 in the name of a folder.
    let host = match host.parse::<std::net::Ipv6Addr>() {
        Ok(ip) => format!("{}.ipv6-literal.net", ip.to_string().replace(':', "-")),
        Err(_) if is_name => host.to_owned(),
        Err(_) => return Err("This host cannot be used".into()),
    };
    let ip: IpAddr = plain(request, "ip", 60)?.parse().map_err(|_| "This address cannot be used")?;
    let share = plain(request, "share", 240)?;
    if share.is_empty() || share == "." || share == ".." || share.contains(['/', '\\']) {
        return Err("This share cannot be used".into());
    }
    let path = plain(request, "path", 1000)?;
    let is_way = path.is_empty() || path.split('/').all(|part| !["", ".", ".."].contains(&part) && !part.contains('\\'));
    if !is_way {
        return Err("This folder cannot be used".into());
    }
    let port = request["port"].as_u64().map_or(Ok(445), u16::try_from).ok().filter(|port| *port > 0).ok_or("This port cannot be used")?;
    Ok(Wish {
        source: format!("//{host}/{share}{}{path}", if path.is_empty() { "" } else { "/" }),
        ip: ip.to_string(),
        port,
        user: plain(request, "user", 250)?.to_owned(),
        domain: plain(request, "domain", 250)?.to_owned(),
        password: plain(request, "password", 1000)?.to_owned(),
    })
}

fn place_of(request: &Value, uid: u32) -> Answer<PathBuf> {
    let id = request["id"].as_u64().filter(|id| IDS.contains(id)).ok_or("Unknown server")?;
    Ok(Path::new(PLACES).join(uid.to_string()).join(id.to_string()))
}

/* ---------- The kernel ---------- */

/// A new file system is put together piece by piece. No piece can be mistaken for another one, as
/// a comma in a password could in the one line of options that mount() takes.
struct Making(OwnedFd);

const SET_FLAG: libc::c_uint = 0;
const SET_STRING: libc::c_uint = 1;
const CREATE: libc::c_uint = 6;
const CLOEXEC: libc::c_uint = 1;
/// No more rights by a program, no devices, no time of reading, and no links.
const LIMITS: libc::c_uint = 0x2 | 0x4 | 0x10 | 0x20_0000;
const MOVE_FROM_FD: libc::c_uint = 0x4;

fn checked(result: libc::c_long) -> io::Result<libc::c_int> {
    if result < 0 { Err(io::Error::last_os_error()) } else { Ok(result as libc::c_int) }
}

impl Making {
    fn begin() -> io::Result<Making> {
        let fd = checked(unsafe { libc::syscall(libc::SYS_fsopen, c"cifs".as_ptr(), CLOEXEC) })?;
        Ok(Making(unsafe { OwnedFd::from_raw_fd(fd) }))
    }

    fn tell(&self, what: libc::c_uint, key: Option<&str>, value: Option<&str>) -> io::Result<()> {
        let text = |text: &str| CString::new(text).map_err(|_| io::Error::from_raw_os_error(libc::EINVAL));
        let (key, value) = (key.map(text).transpose()?, value.map(text).transpose()?);
        let pointer = |text: &Option<CString>| text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr());
        checked(unsafe { libc::syscall(libc::SYS_fsconfig, self.0.as_raw_fd(), what, pointer(&key), pointer(&value), 0) }).map(drop)
    }

    fn set(&self, key: &str, value: &str) -> io::Result<()> {
        self.tell(SET_STRING, Some(key), Some(value))
    }

    /// Speaks with the server, and puts the folder at its place.
    fn finish(self, place: &Path) -> io::Result<()> {
        self.tell(CREATE, None, None)?;
        let made = checked(unsafe { libc::syscall(libc::SYS_fsmount, self.0.as_raw_fd(), CLOEXEC, LIMITS) })?;
        let made = unsafe { OwnedFd::from_raw_fd(made) };
        let place = CString::new(place.as_os_str().as_bytes())?;
        checked(unsafe { libc::syscall(libc::SYS_move_mount, made.as_raw_fd(), c"".as_ptr(), libc::AT_FDCWD, place.as_ptr(), MOVE_FROM_FD) }).map(drop)
    }
}

fn make(wish: &Wish, uid: u32, place: &Path) -> io::Result<()> {
    let making = Making::begin()?;
    making.set("source", &wish.source)?;
    making.set("ip", &wish.ip)?;
    making.set("port", &wish.port.to_string())?;
    making.set("username", &wish.user)?;
    if !wish.domain.is_empty() {
        making.set("domain", &wish.domain)?;
    }
    making.set("password", &wish.password)?;
    // The rights on the server count, and here all of it belongs to the user.
    for (key, value) in [("uid", uid.to_string()), ("gid", uid.to_string()), ("file_mode", "0600".into()), ("dir_mode", "0700".into()), ("iocharset", "utf8".into())] {
        making.set(key, &value)?;
    }
    // A server that is gone is noticed after half a minute, and then its files say so.
    making.set("echo_interval", "15")?;
    making.tell(SET_FLAG, Some("soft"), None)?;
    making.finish(place)
}

/// One word for each reason. The bridge has the sentences.
fn reason(error: &io::Error) -> String {
    match error.raw_os_error() {
        Some(libc::EACCES | libc::EPERM | libc::ENOKEY | libc::EKEYREJECTED) => "password".into(),
        Some(libc::EKEYEXPIRED) => "expired".into(),
        Some(libc::ENOENT | libc::ENXIO | libc::ENOTDIR | libc::ELOOP) => "folder".into(),
        Some(libc::ETIMEDOUT | libc::EHOSTDOWN | libc::EHOSTUNREACH | libc::ENETUNREACH | libc::ECONNREFUSED | libc::ECONNRESET | libc::ENOTCONN | libc::ECONNABORTED | libc::EAGAIN) => "silent".into(),
        Some(libc::EOPNOTSUPP | libc::EPROTONOSUPPORT) => "old".into(),
        Some(libc::ENODEV) => "kernel".into(),
        _ => error.to_string(),
    }
}

/* ---------- Requests ---------- */

fn is_mounted(place: &Path) -> bool {
    let device = |path: &Path| path.symlink_metadata().map(|about| about.dev());
    // A server that does not answer any more is still there.
    device(place).map_or_else(|error| error.kind() != io::ErrorKind::NotFound, |own| place.parent().is_some_and(|folder| device(folder).is_ok_and(|above| above != own)))
}

fn leave(place: &Path) -> Answer<()> {
    let path = CString::new(place.as_os_str().as_bytes()).map_err(|error| error.to_string())?;
    for _ in 0..4 {
        if !is_mounted(place) {
            break;
        }
        // A window can still have a file open. Then the folder goes as soon as it is closed.
        let is_done = unsafe { libc::umount2(path.as_ptr(), 0) == 0 || libc::umount2(path.as_ptr(), libc::MNT_DETACH) == 0 };
        if !is_done {
            return Err(io::Error::last_os_error().to_string());
        }
    }
    let _ = fs::remove_dir(place);
    Ok(())
}

fn connect(request: &Value, uid: u32) -> Answer<Value> {
    let (wish, place) = (read(request)?, place_of(request, uid)?);
    leave(&place)?;
    DirBuilder::new().recursive(true).mode(0o755).create(&place).map_err(|error| error.to_string())?;
    let result = make(&wish, uid, &place).map_err(|error| reason(&error));
    if result.is_err() {
        let _ = fs::remove_dir(&place);
    }
    result.map(|()| json!({ "place": place.to_string_lossy() }))
}

fn answer(request: &Value) -> Answer<Value> {
    let uid = socket::USER_ID;
    match request["ask"].as_str().unwrap_or_default() {
        "connect" => connect(request, uid),
        "leave" => leave(&place_of(request, uid)?).map(|()| Value::Null),
        _ => Err("Unknown request".into()),
    }
}

fn main() {
    if let Err(error) = socket::serve(Duration::from_secs(10), || true, |request, _| answer(request)) {
        eprintln!("{error}");
        exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wish(change: Value) -> Answer<Wish> {
        let mut request = json!({ "id": 2_000_004, "host": "nas", "ip": "192.168.1.5", "share": "films", "path": "old/one", "user": "mona", "domain": "", "password": "a,b=c" });
        request.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        read(&request)
    }

    #[test]
    fn a_share_is_put_together() {
        let good = wish(json!({})).unwrap();
        assert_eq!((good.source.as_str(), good.ip.as_str(), good.port, good.password.as_str()), ("//nas/films/old/one", "192.168.1.5", 445, "a,b=c"));
        assert_eq!(wish(json!({ "path": "", "port": 4450 })).map(|wish| (wish.source, wish.port)), Ok(("//nas/films".into(), 4450)));
        assert_eq!(wish(json!({ "host": "fd00::5", "ip": "fd00::5", "path": "" })).unwrap().source, "//fd00--5.ipv6-literal.net/films");
    }

    #[test]
    fn nothing_can_be_slipped_in() {
        for change in [
            json!({ "host": "" }), json!({ "host": "nas/x" }), json!({ "host": "a b" }), json!({ "ip": "nas" }), json!({ "ip": "" }), json!({ "share": "" }), json!({ "share": ".." }),
            json!({ "share": "a/b" }), json!({ "share": "a\\b" }), json!({ "path": "../x" }), json!({ "path": "a//b" }), json!({ "path": "/a" }), json!({ "path": "a\\..\\b" }),
            json!({ "user": "a\nb" }), json!({ "password": "a\u{0}b" }), json!({ "port": 0 }), json!({ "port": 70000 }), json!({ "domain": "x\u{7}" }),
        ] {
            assert!(wish(change.clone()).is_err(), "{change}");
        }
    }

    #[test]
    fn a_place_is_only_for_servers_of_this_user() {
        assert_eq!(place_of(&json!({ "id": 2_000_004 }), 1000), Ok("/run/universal-os-shares/1000/2000004".into()));
        for id in [json!(5), json!("2000004"), json!("../x"), json!(3_000_000), json!(-1), Value::Null] {
            assert!(place_of(&json!({ "id": id }), 1000).is_err());
        }
    }
}
