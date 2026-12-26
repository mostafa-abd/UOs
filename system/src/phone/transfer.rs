//! Files on their way from or to a device. They go over a connection of their own, encrypted for
//! the same two devices.
//!
//! This process sees no files of the user. The bridge puts what is sent into the folder of this
//! process, and takes what arrived from there to its folder, see save_places.rs.

use super::hub::{Hub, Notice};
use super::link::Link;
use super::packet::{number, packet};
use super::secure::{client, server, Pipe, Trust};
use super::store::Linked;
use crate::mail::letter::clean_name;
use crate::run::Answer;
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Other devices fetch files from these ports. The firewall opens no more than these.
pub const PORTS: std::ops::RangeInclusive<u16> = 1739..=1746;
const PATIENCE: Duration = Duration::from_secs(30);
const PART: usize = 64 * 1024;
const LARGEST_ICON: u64 = 256 * 1024;

/// A file on its way, or one that arrived.
pub struct Move {
    pub id: u64,
    /// The name of the other device.
    pub device: String,
    pub name: Mutex<String>,
    /// The folder where it is now, from the home folder on.
    place: Mutex<String>,
    pub out: bool,
    /// Nothing when the other side did not say it.
    pub size: Option<u64>,
    pub done: AtomicU64,
    state: AtomicU8,
    note: Mutex<Option<String>>,
    stopped: AtomicBool,
}

const MOVING: u8 = 0;
const ARRIVED: u8 = 1;
const FAILED: u8 = 2;

impl Move {
    pub fn view(&self) -> Value {
        let state = match self.state.load(Ordering::Relaxed) {
            MOVING => "moving",
            ARRIVED => "done",
            _ => "failed",
        };
        json!({
            "id": self.id, "device": self.device, "name": *self.name.lock().unwrap(), "out": self.out, "size": self.size,
            "done": self.done.load(Ordering::Relaxed), "state": state, "note": *self.note.lock().unwrap(), "place": *self.place.lock().unwrap(),
        })
    }

    pub fn is_moving(&self) -> bool {
        self.state.load(Ordering::Relaxed) == MOVING
    }

    pub fn end(&self, result: &Answer<()>) {
        *self.note.lock().unwrap() = result.as_ref().err().cloned();
        self.state.store(if result.is_ok() { ARRIVED } else { FAILED }, Ordering::Relaxed);
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    pub fn set_done(&self, done: u64) {
        self.done.store(done, Ordering::Relaxed);
    }

    /// Why it did not work, when that was not the wish of the user.
    pub fn problem(&self) -> Option<String> {
        self.note.lock().unwrap().clone().filter(|reason| reason != "Stopped")
    }
}

/// A file that the bridge put into the folder of this process.
#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    pub file: String,
    pub name: String,
    pub size: u64,
    /// In milliseconds since 1970.
    pub modified: Option<u64>,
}

impl Outgoing {
    /// The file is alone in a folder, where it has its own name. Bluetooth takes the name from there.
    pub fn path(&self, folder: &Path) -> PathBuf {
        let place = folder.join(&self.file);
        let inside = fs::read_dir(&place).ok().and_then(|mut inside| inside.next()).and_then(Result::ok).map(|file| file.path());
        inside.unwrap_or(place)
    }
}

/// Only names that the bridge makes, so a request cannot reach anything else in the folder.
pub fn outgoing(about: &Value) -> Answer<Vec<Outgoing>> {
    let read = |file: &Value| {
        let good = |name: &&str| name.strip_prefix("out-").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()));
        Some(Outgoing {
            file: file["file"].as_str().filter(good)?.to_owned(), name: file["name"].as_str()?.to_owned(), size: file["size"].as_u64()?,
            modified: file["modified"].as_u64(),
        })
    };
    let files: Option<Vec<Outgoing>> = about["files"].as_array().into_iter().flatten().map(read).collect();
    files.filter(|files| !files.is_empty()).ok_or("There is nothing to send".into())
}

/// "Pictures/Phone" as people read it.
fn folder_name(place: &str) -> String {
    if place.is_empty() { "their folders".into() } else { place.replace('/', " › ") }
}

fn words(error: std::io::Error) -> String {
    use std::io::ErrorKind::{StorageFull, TimedOut, WouldBlock};
    match error.kind() {
        StorageFull => "The disk is full".into(),
        TimedOut | WouldBlock => "The other device did not respond in time".into(),
        _ => format!("The connection was interrupted: {error}"),
    }
}

fn prepare(socket: &TcpStream) -> Answer<()> {
    socket.set_read_timeout(Some(PATIENCE)).and_then(|()| socket.set_write_timeout(Some(PATIENCE))).map_err(words)
}

/// Copies until the end, and ends early when the user stops it.
pub fn copy(hub: &Hub, moved: &Move, from: &mut dyn Read, to: &mut dyn Write, most: u64) -> Answer<u64> {
    let mut part = vec![0; PART];
    let (mut done, mut told) = (0, Instant::now());
    while done < most {
        if moved.stopped.load(Ordering::Relaxed) {
            return Err("Stopped".into());
        }
        let wanted = part.len().min(usize::try_from(most - done).unwrap_or(PART));
        let size = match from.read(&mut part[..wanted]) {
            Ok(0) => break,
            Ok(size) => size,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            // Some apps end a connection without saying so. The size tells whether all is there.
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(error) => return Err(words(error)),
        };
        to.write_all(&part[..size]).map_err(words)?;
        done += size as u64;
        moved.done.fetch_add(size as u64, Ordering::Relaxed);
        if told.elapsed() > Duration::from_millis(400) {
            told = Instant::now();
            hub.changed();
        }
    }
    Ok(done)
}

/// Bytes that still fit on the disk of a folder.
pub fn room(folder: &Path) -> u64 {
    let Ok(folder) = fs::File::open(folder) else { return u64::MAX };
    let mut about = unsafe { std::mem::zeroed::<libc::statvfs>() };
    if unsafe { libc::fstatvfs(folder.as_raw_fd(), &mut about) } != 0 {
        return u64::MAX;
    }
    about.f_bavail as u64 * about.f_frsize as u64
}

/// Removes what the bridge lent. The user's own file stays, because this is only a second name of it.
pub fn drop_lent(place: &Path) {
    let _ = if place.is_dir() { fs::remove_dir_all(place) } else { fs::remove_file(place) };
}

impl Hub {
    pub fn begin_move(&self, device: &str, name: &str, out: bool, size: Option<u64>) -> Arc<Move> {
        let moved = Arc::new(Move {
            id: self.number(), device: device.to_owned(), name: Mutex::new(name.to_owned()), place: Mutex::default(), out, size, done: AtomicU64::new(0),
            state: AtomicU8::new(MOVING), note: Mutex::default(), stopped: AtomicBool::new(false),
        });
        let mut moves = self.moves.lock().unwrap();
        // Only the newest ones are remembered, and all that are still on their way.
        while moves.len() >= 60 {
            let Some(old) = moves.iter().position(|moved| !moved.is_moving()) else { break };
            moves.remove(old);
        }
        moves.push(Arc::clone(&moved));
        drop(moves);
        self.changed();
        moved
    }

    pub fn stop_move(&self, id: u64) -> Answer<Value> {
        let moves = self.moves.lock().unwrap();
        moves.iter().find(|moved| moved.id == id).ok_or("This file is no longer being transferred")?.stop();
        Ok(Value::Null)
    }

    /// Forgets everything that has ended.
    pub fn clear_moves(&self) -> Answer<Value> {
        self.moves.lock().unwrap().retain(|moved| moved.is_moving());
        self.changed();
        Ok(Value::Null)
    }

    /// A new file in the folder of this process, for something that arrives.
    pub fn new_file(&self) -> Answer<(String, PathBuf, fs::File)> {
        let name = format!("in-{}", self.number());
        let path = self.folder.join(&name);
        let file = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(words)?;
        Ok((name, path, file))
    }

    /// Hands a file that arrived to the bridge, which puts it into its folder.
    pub fn hand_over(&self, moved: &Move, file: &str, from: &str) {
        // It is on the disk before the other device hears that it arrived.
        let _ = fs::File::open(self.folder.join(file)).and_then(|file| file.sync_data());
        let name = Some(clean_name(&moved.name.lock().unwrap())).filter(|name| !name.is_empty()).unwrap_or_else(|| "File".into());
        self.desk.event(json!({ "take": { "move": moved.id, "file": file, "name": name, "from": from } }));
    }

    /// The bridge says how a file is called now, and in which folder it is.
    pub fn taken(&self, id: u64, result: &Answer<(String, String)>) -> Answer<Value> {
        let moved = self.moves.lock().unwrap().iter().find(|moved| moved.id == id).cloned().ok_or("Unknown file")?;
        if let Ok((name, place)) = result {
            moved.name.lock().unwrap().clone_from(name);
            moved.place.lock().unwrap().clone_from(place);
        }
        moved.end(&result.as_ref().map(drop).map_err(String::clone));
        self.changed();
        self.tell_arrived(&moved);
        Ok(Value::Null)
    }

    /// One message for all files that a device sends at once.
    pub fn tell_arrived(&self, last: &Move) {
        static BEFORE: Mutex<Option<(String, usize, String, Instant)>> = Mutex::new(None);
        let key = format!("files:{}", last.device);
        let name = last.name.lock().unwrap().clone();
        if let Some(reason) = last.problem() {
            return self.desk.tell(Notice::new(key, format!("“{name}” was not received"), reason));
        }
        if last.is_moving() || last.state.load(Ordering::Relaxed) != ARRIVED {
            return;
        }
        let mut place = last.place.lock().unwrap().clone();
        let count = {
            let mut before = BEFORE.lock().unwrap();
            let same = before.take().filter(|(device, .., time)| *device == last.device && time.elapsed() < Duration::from_secs(20));
            let count = same.as_ref().map_or(1, |(_, count, ..)| count + 1);
            // Pictures go to another folder than the rest.
            if same.is_some_and(|(_, _, before, _)| before != place) {
                place.clear();
            }
            *before = Some((last.device.clone(), count, place.clone(), Instant::now()));
            count
        };
        let text = if count == 1 { name } else { format!("{count} files") };
        self.desk.tell(Notice::new(key, format!("From {}", last.device), format!("{text} – now in {}", folder_name(&place))).with("open", "Show"));
    }

    /* ---------- With linked devices ---------- */

    /// Fetches what belongs to a packet, from the device that sent it.
    pub fn fetch(&self, device: &Linked, link: &Link, packet: &Value) -> Answer<(Pipe, Option<u64>)> {
        let port = number(&packet["payloadTransferInfo"]["port"]).and_then(|port| u16::try_from(port).ok()).filter(|port| *port >= 1024);
        let port = port.ok_or("The device did not specify where the file is")?;
        let size = number(&packet["payloadSize"]).filter(|size| *size > 0);
        let socket = TcpStream::connect_timeout(&SocketAddr::new(link.address, port), Duration::from_secs(8)).map_err(words)?;
        prepare(&socket)?;
        let session = client(&self.keys, Trust::Certificate(device.certificate.clone()), link.address)?;
        Ok((Pipe::open(session, socket)?.0, size))
    }

    /// A small picture that comes with a message, as an address for the page.
    pub fn fetch_picture(&self, device: &Linked, link: &Link, packet: &Value) -> Answer<String> {
        let (mut pipe, size) = self.fetch(device, link, packet)?;
        if size.is_none_or(|size| size > LARGEST_ICON) {
            return Err("This picture is too large".into());
        }
        let mut bytes = Vec::new();
        let _ = (&mut pipe).take(LARGEST_ICON).read_to_end(&mut bytes);
        if !bytes.starts_with(b"\x89PNG\r\n") {
            return Err("This is not a picture".into());
        }
        Ok(format!("data:image/png;base64,{}", crate::mail::imap::base64(&bytes)))
    }

    /// A linked device sends a file.
    pub fn receive(self: &Arc<Self>, device: Linked, link: Arc<Link>, packet: Value) {
        let size = number(&packet["payloadSize"]).filter(|size| *size > 0);
        let name = clean_name(packet["body"]["filename"].as_str().unwrap_or_default());
        let moved = self.begin_move(&device.name, if name.is_empty() { "File" } else { &name }, false, size);
        let hub = Arc::clone(self);
        std::thread::spawn(move || {
            let result = hub.receive_now(&device, &link, &packet, &moved);
            match result {
                Ok(file) => hub.hand_over(&moved, &file, &device.name),
                Err(reason) => {
                    moved.end(&Err(reason));
                    hub.changed();
                    hub.tell_arrived(&moved);
                }
            }
        });
    }

    fn receive_now(&self, device: &Linked, link: &Link, packet: &Value, moved: &Move) -> Answer<String> {
        // An empty file has nothing that could be fetched.
        if packet["payloadTransferInfo"]["port"].is_null() {
            return self.new_file().map(|(name, ..)| name);
        }
        let (mut pipe, size) = self.fetch(device, link, packet)?;
        // Some space has to stay for the system itself.
        if size.is_some_and(|size| size.saturating_add(100 << 20) > room(&self.folder)) {
            return Err("There is not enough space on the disk".into());
        }
        let (name, path, mut file) = self.new_file()?;
        let done = copy(self, moved, &mut pipe, &mut file, size.unwrap_or(u64::MAX));
        let done = done.and_then(|done| file.sync_data().map(|()| done).map_err(words));
        let whole = done.and_then(|done| if size.is_none_or(|size| size == done) { Ok(()) } else { Err("Only a part of it was delivered".to_owned()) });
        if let Err(reason) = whole {
            let _ = fs::remove_file(path);
            return Err(reason);
        }
        Ok(name)
    }

    /// Sends files to a linked device, one after the other.
    pub fn send_files(self: &Arc<Self>, id: &str, files: Vec<Outgoing>) -> Answer<Value> {
        if self.linked(id).is_some_and(|device| device.bluetooth.is_some()) {
            return self.send_over_bluetooth(id, files);
        }
        let (device, link) = match self.partner(id, "files") {
            Ok(partner) => partner,
            Err(reason) => {
                self.drop_files(&files);
                return Err(reason);
            }
        };
        let moves: Vec<Arc<Move>> = files.iter().map(|file| self.begin_move(&device.name, &file.name, true, Some(file.size))).collect();
        let hub = Arc::clone(self);
        std::thread::spawn(move || {
            // Two at once would mix up what the other device counts.
            static ONE: Mutex<()> = Mutex::new(());
            let _one = ONE.lock().unwrap();
            let total: u64 = files.iter().map(|file| file.size).sum();
            for (file, moved) in files.iter().zip(&moves) {
                // Folders are not known there, only the files in them.
                let name = file.name.rsplit('/').next().unwrap_or_default();
                let about = json!({ "filename": name, "numberOfFiles": files.len(), "totalPayloadSize": total, "lastModified": file.modified });
                let result = hub.send_now(&device, &link, file, about, moved);
                moved.end(&result);
                hub.changed();
            }
            hub.drop_files(&files);
            let failed = moves.iter().find_map(|moved| moved.problem());
            if let Some(reason) = failed {
                hub.desk.tell(Notice::new(format!("sent:{}", device.id), format!("Not all files were sent to {}", device.name), reason));
            }
        });
        Ok(Value::Null)
    }

    pub fn drop_files(&self, files: &[Outgoing]) {
        for file in files {
            drop_lent(&self.folder.join(&file.file));
        }
    }

    fn send_now(&self, device: &Linked, link: &Link, file: &Outgoing, about: Value, moved: &Move) -> Answer<()> {
        if moved.stopped.load(Ordering::Relaxed) {
            return Err("Stopped".into());
        }
        let mut from = fs::File::open(file.path(&self.folder)).map_err(words)?;
        let mut about = packet("share.request", about);
        if let Some(body) = about["body"].as_object_mut().filter(|_| file.modified.is_none()) {
            body.remove("lastModified");
        }
        // An empty file has nothing that could be fetched.
        if file.size == 0 {
            return if link.send(&about) { Ok(()) } else { Err("The device is no longer connected".into()) };
        }
        let door = PORTS.clone().find_map(|port| TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).ok()).ok_or("Too many files are being transferred at the same time")?;
        about["payloadSize"] = file.size.into();
        about["payloadTransferInfo"] = json!({ "port": door.local_addr().map_err(words)?.port() });
        if !link.send(&about) {
            return Err("The device is no longer connected".into());
        }
        let socket = wait_for(&door, link, moved)?;
        prepare(&socket)?;
        let session = server(&self.keys, Trust::Certificate(device.certificate.clone()), true)?;
        let (mut pipe, _) = Pipe::open(session, socket)?;
        let done = copy(self, moved, &mut from, &mut pipe, file.size)?;
        pipe.finish();
        if done == file.size { Ok(()) } else { Err("The file was changed while it was being sent".into()) }
    }
}

/// Waits until the device comes for its file. Nobody else gets in.
fn wait_for(door: &TcpListener, link: &Link, moved: &Move) -> Answer<TcpStream> {
    door.set_nonblocking(true).map_err(words)?;
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end && !moved.stopped.load(Ordering::Relaxed) {
        let mut waiting = libc::pollfd { fd: door.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        unsafe { libc::poll(&mut waiting, 1, 500) };
        if let Ok((socket, from)) = door.accept() {
            if from.ip() == link.address {
                socket.set_nonblocking(false).map_err(words)?;
                return Ok(socket);
            }
        }
    }
    Err("The other device did not accept the file".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_on_its_way_stays_in_the_list() {
        let one = super::super::tests::Computer::new("many");
        let ended = one.hub.begin_move("Phone", "before.txt", true, None);
        ended.end(&Ok(()));
        let moves: Vec<_> = (0..100).map(|number| one.hub.begin_move("Phone", &format!("{number}.txt"), true, None)).collect();
        let list = || one.hub.moves.lock().unwrap().iter().map(|moved| moved.id).collect::<Vec<_>>();
        assert_eq!(list(), moves.iter().map(|moved| moved.id).collect::<Vec<_>>());
        moves.iter().for_each(|moved| moved.end(&Ok(())));
        one.hub.begin_move("Phone", "after.txt", true, None);
        assert_eq!(list().len(), 60);
    }

    #[test]
    fn only_files_of_the_bridge_are_sent() {
        let file = |name: &str| json!({ "files": [{ "file": name, "name": "Plan.txt", "size": 3 }] });
        assert_eq!(outgoing(&file("out-7")).unwrap()[0].name, "Plan.txt");
        for name in ["key", "../out-7", "out-", "out-7/../key", "in-7"] {
            assert!(outgoing(&file(name)).is_err(), "{name}");
        }
        assert!(outgoing(&json!({ "files": [] })).is_err());
    }
}
