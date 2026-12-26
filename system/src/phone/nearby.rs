//! Sending files to devices around this one, without linking them first. It speaks the open
//! protocol of LocalSend, an app that exists for all phones and computers. Every file that comes
//! in is asked for, every time.

use super::http::{self, encode, words, Http};
use super::hub::{Hub, Notice};
use super::keys::{hex, sha256};
use super::packet::{good_name, number, text};
use super::secure::{client, server, Pipe, Trust};
use super::transfer::{copy, outgoing, room, Move, Outgoing};
use crate::mail::letter::clean_name;
use crate::run::Answer;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::os::fd::{AsRawFd, FromRawFd};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PORT: u16 = 53317;
const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);
/// Who did not say anything for so long is not shown any more.
const FORGET: Duration = Duration::from_secs(100);
const MOST: usize = 40;
const MOST_FILES: usize = 1000;
const MOST_VISITS: usize = 12;
/// The other user may need some time to say yes.
const PATIENCE: Duration = Duration::from_secs(150);

#[derive(Clone, Debug)]
struct Device {
    name: String,
    kind: &'static str,
    model: String,
    address: IpAddr,
    port: u16,
    secure: bool,
    seen: Instant,
}

struct Coming {
    token: String,
    name: String,
    size: u64,
    moved: Option<Arc<Move>>,
    taken: bool,
}

/// Files that the user said yes to.
struct Session {
    id: String,
    from: IpAddr,
    name: String,
    files: HashMap<String, Coming>,
    used: Instant,
}

#[derive(Default)]
pub struct Around {
    devices: Mutex<HashMap<String, Device>>,
    session: Mutex<Option<Session>>,
    /// Somebody asks at this moment.
    asks: Mutex<bool>,
    visits: AtomicUsize,
    socket: Mutex<Option<UdpSocket>>,
}

/// Takes one of `most` places. Who gets none also takes none away from those who come later.
pub fn has_room(taken: &AtomicUsize, most: usize) -> bool {
    taken.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |count| (count < most).then_some(count + 1)).is_ok()
}

fn failed(error: std::io::Error) -> String {
    error.to_string()
}

/// A socket that shares its port with other programs that listen to the same group.
fn listen() -> std::io::Result<UdpSocket> {
    let raw = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if raw < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let socket = unsafe { UdpSocket::from_raw_fd(raw) };
    let on: libc::c_int = 1;
    unsafe { libc::setsockopt(raw, libc::SOL_SOCKET, libc::SO_REUSEADDR, (&raw const on).cast(), size_of::<libc::c_int>() as u32) };
    let mut address = unsafe { std::mem::zeroed::<libc::sockaddr_in>() };
    (address.sin_family, address.sin_port) = (libc::AF_INET as u16, PORT.to_be());
    if unsafe { libc::bind(raw, (&raw const address).cast(), size_of::<libc::sockaddr_in>() as u32) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(socket)
}

/// Which network a message to the group goes out of.
fn send_from(socket: &UdpSocket, address: Ipv4Addr) {
    let address = libc::in_addr { s_addr: u32::from(address).to_be() };
    unsafe { libc::setsockopt(socket.as_raw_fd(), libc::IPPROTO_IP, libc::IP_MULTICAST_IF, (&raw const address).cast(), size_of::<libc::in_addr>() as u32) };
}

impl Hub {
    fn fingerprint(&self) -> String {
        hex(&sha256(&[&self.keys.certificate])).to_uppercase()
    }

    /// How this computer introduces itself.
    fn card(&self) -> Value {
        json!({
            "alias": self.name(), "version": "2.1", "deviceModel": "Universal OS", "deviceType": "desktop", "fingerprint": self.fingerprint(),
            "port": PORT, "protocol": "https", "download": false,
        })
    }

    /// Whether others may see this computer now.
    fn is_open(&self) -> bool {
        self.store().nearby || self.is_watched()
    }

    pub fn start_nearby(self: &Arc<Self>) -> Answer<()> {
        let door = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).map_err(|_| "Another program on this computer is already using LocalSend")?;
        let socket = listen().map_err(failed)?;
        *self.around.socket.lock().unwrap() = Some(socket.try_clone().map_err(failed)?);
        let hub = Arc::clone(self);
        std::thread::spawn(move || hub.hear_around(&socket));
        let hub = Arc::clone(self);
        std::thread::spawn(move || {
            for stream in door.incoming() {
                let Ok(stream) = stream else {
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                };
                if !hub.may_come(&stream) || !hub.is_open() || !has_room(&hub.around.visits, MOST_VISITS) {
                    continue;
                }
                let hub = Arc::clone(&hub);
                std::thread::spawn(move || {
                    if let Err(reason) = hub.serve(stream) {
                        eprintln!("A device nearby left: {reason}");
                    }
                    hub.around.visits.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        let hub = Arc::clone(self);
        std::thread::spawn(move || hub.call_around());
        Ok(())
    }

    /// Says that this computer is here, for as long as somebody could want to know it.
    fn call_around(&self) {
        let mut before: Vec<Ipv4Addr> = Vec::new();
        let mut last = Instant::now() - Duration::from_secs(60);
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let Some(socket) = self.around.socket.lock().unwrap().as_ref().and_then(|socket| socket.try_clone().ok()) else { return };
            let own: Vec<Ipv4Addr> = self.own_networks().iter().map(|network| network.address).collect();
            before.iter().filter(|address| !own.contains(address)).for_each(|address| drop(socket.leave_multicast_v4(&GROUP, address)));
            own.iter().filter(|address| !before.contains(address)).for_each(|address| drop(socket.join_multicast_v4(&GROUP, address)));
            let is_new = own != before;
            before = own;
            let pause = Duration::from_secs(if self.is_watched() { 5 } else { 45 });
            if self.is_open() && (is_new || last.elapsed() > pause) {
                last = Instant::now();
                self.announce(&socket, &before, true);
            }
            self.forget_quiet();
        }
    }

    fn announce(&self, socket: &UdpSocket, addresses: &[Ipv4Addr], ask: bool) {
        let mut card = self.card();
        card["announce"] = ask.into();
        for address in addresses {
            send_from(socket, *address);
            let _ = socket.send_to(card.to_string().as_bytes(), SocketAddrV4::new(GROUP, PORT));
        }
    }

    fn forget_quiet(&self) {
        let mut devices = self.around.devices.lock().unwrap();
        let before = devices.len();
        devices.retain(|_, device| device.seen.elapsed() < FORGET);
        let is_less = devices.len() < before;
        drop(devices);
        if is_less {
            self.changed();
        }
        self.around.session.lock().unwrap().take_if(Session::is_over);
    }

    fn hear_around(self: &Arc<Self>, socket: &UdpSocket) {
        let mut bytes = [0; 8192];
        loop {
            let Ok((size, from)) = socket.recv_from(&mut bytes) else {
                std::thread::sleep(Duration::from_secs(1));
                continue;
            };
            let Ok(card) = serde_json::from_slice::<Value>(&bytes[..size]) else { continue };
            if !self.is_open() || !self.is_in_own_network(from.ip()) {
                continue;
            }
            let Some((id, device)) = self.meet(&card, from.ip()) else { continue };
            if card["announce"] != true && card["announcement"] != true || !self.is_time(&id) {
                continue;
            }
            // It wants to know who is here.
            let hub = Arc::clone(self);
            std::thread::spawn(move || {
                let known = hub.ask_nearby(&device, &id, "POST", "/api/localsend/v2/register", &hub.card(), Duration::from_secs(4));
                if known.is_err() {
                    if let Some(socket) = hub.around.socket.lock().unwrap().as_ref() {
                        let addresses: Vec<Ipv4Addr> = hub.own_networks().iter().map(|network| network.address).collect();
                        hub.announce(socket, &addresses, false);
                    }
                }
            });
        }
    }

    /// Remembers a device that introduced itself.
    fn meet(&self, card: &Value, address: IpAddr) -> Option<(String, Device)> {
        let id = card["fingerprint"].as_str().filter(|id| (8..=128).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_graphic()))?.to_owned();
        if id.eq_ignore_ascii_case(&self.fingerprint()) {
            return None;
        }
        let kind = match card["deviceType"].as_str() {
            Some("mobile") => "phone",
            Some("web") => "web",
            _ => "desktop",
        };
        let device = Device {
            name: Some(good_name(card["alias"].as_str()?)).filter(|name| !name.is_empty())?, kind, model: text(&card["deviceModel"], 60), address,
            port: number(&card["port"]).and_then(|port| u16::try_from(port).ok()).filter(|port| *port >= 1024).unwrap_or(PORT),
            secure: card["protocol"] != "http", seen: Instant::now(),
        };
        let mut devices = self.around.devices.lock().unwrap();
        if devices.len() >= MOST && !devices.contains_key(&id) {
            return None;
        }
        let is_new = devices.insert(id.clone(), device.clone()).is_none_or(|old| old.name != device.name || old.address != device.address);
        drop(devices);
        if is_new {
            self.changed();
        }
        Some((id, device))
    }

    pub fn view_nearby(&self) -> Value {
        let devices = self.around.devices.lock().unwrap();
        let mut list: Vec<Value> = devices.iter().map(|(id, device)| {
            json!({ "id": id, "name": device.name, "kind": device.kind, "model": device.model, "address": device.address.to_string(), "secure": device.secure })
        }).collect();
        list.sort_by_key(|device| device["name"].as_str().map(str::to_lowercase));
        list.into()
    }

    /* ---------- Others send something ---------- */

    fn serve(self: &Arc<Self>, socket: TcpStream) -> Answer<()> {
        let from = socket.peer_addr().map_err(failed)?.ip();
        socket.set_read_timeout(Some(Duration::from_secs(30))).and_then(|()| socket.set_write_timeout(Some(Duration::from_secs(30)))).map_err(failed)?;
        let session = server(&self.keys, Trust::Anybody, false)?;
        let mut http = Http::new(Pipe::open(session, socket)?.0);
        let head = http.head().map_err(words)?;
        // Pages of the web have no business here.
        let result = if head.field("origin").is_some() {
            Err((403, "Not available for pages"))
        } else {
            match (head.method(), head.path().trim_start_matches("/api/localsend/")) {
                ("GET", "v2/info" | "v1/info") => Ok(self.card()),
                ("POST", "v2/register") => {
                    let card = http.note(&head, false).map_err(words)?;
                    self.meet(&card, from);
                    Ok(self.card())
                }
                ("POST", "v2/prepare-upload") => {
                    let note = http.note(&head, false).map_err(words)?;
                    self.prepare(from, &note)
                }
                ("POST", "v2/upload") => self.take(from, &mut http, &head),
                ("POST", "v2/cancel") => {
                    self.cancel(from, &head.asked("sessionId"));
                    Ok(Value::Null)
                }
                _ => Err((404, "Unknown")),
            }
        };
        let kind = "Content-Type: application/json\r\n";
        let sent = match result {
            Ok(Value::Null) => http.answer(200, "", b""),
            // The text is all there was, and no file has to come.
            Ok(Value::Bool(_)) => http.answer(204, "", b""),
            Ok(note) => http.answer(200, kind, note.to_string().as_bytes()),
            Err((status, reason)) => http.answer(status, kind, json!({ "message": reason }).to_string().as_bytes()),
        };
        sent.map_err(words)?;
        http.socket.finish();
        Ok(())
    }

    fn prepare(self: &Arc<Self>, from: IpAddr, note: &Value) -> Result<Value, (u16, &'static str)> {
        let name = good_name(note["info"]["alias"].as_str().unwrap_or_default());
        let files = note["files"].as_object().filter(|files| !files.is_empty() && files.len() <= MOST_FILES).ok_or((400, "No files"))?;
        let name = if name.is_empty() { from.to_string() } else { name };
        let list: Vec<(&String, String, u64)> = files.iter().map(|(id, file)| (id, clean_name(file["fileName"].as_str().unwrap_or_default()), number(&file["size"]).unwrap_or(0))).collect();
        let total: u64 = list.iter().fold(0, |sum, (_, _, size)| sum.saturating_add(*size));
        let words = files.values().next().filter(|file| files.len() == 1 && file["fileType"].as_str().is_some_and(|kind| kind.starts_with("text/"))).and_then(|file| file["preview"].as_str());
        if words.is_none() && total.saturating_add(100 << 20) > room(&self.folder) {
            return Err((500, "Not enough space"));
        }
        {
            let mut asks = self.around.asks.lock().unwrap();
            let is_busy = self.around.session.lock().unwrap().as_ref().is_some_and(|session| session.files.values().any(Coming::is_moving));
            if *asks || is_busy {
                return Err((409, "Busy"));
            }
            *asks = true;
        }
        let names: Vec<&str> = list.iter().take(6).map(|(_, name, _)| name.as_str()).collect();
        let about = json!({ "kind": "files", "name": name, "address": from.to_string(), "files": names, "count": list.len(), "size": total, "text": words.map(|words| text(&words.into(), 2000)) });
        let what = match (words, names.as_slice()) {
            (Some(words), _) => text(&words.into(), 200),
            (None, [only]) => (*only).to_owned(),
            _ => format!("{} files", list.len()),
        };
        let notice = Notice::new("near", format!("{name} wants to send you something"), what).with("yes", "Accept").with("no", "Decline");
        let yes = self.ask("near", about, notice, Duration::from_secs(60));
        *self.around.asks.lock().unwrap() = false;
        if yes != Some(true) {
            return Err((403, "Rejected"));
        }
        if let Some(words) = words {
            let words: String = words.chars().filter(|letter| *letter == '\n' || !letter.is_control()).take(20_000).collect();
            self.desk.event(json!({ "clip": { "device": null, "name": name, "text": words } }));
            return Ok(Value::Bool(true));
        }
        let id = super::keys::secret(16);
        let coming: HashMap<String, Coming> = list.iter().map(|(id, name, size)| {
            let name = if name.is_empty() { "File".to_owned() } else { name.clone() };
            ((*id).clone(), Coming { token: super::keys::secret(16), name, size: *size, moved: None, taken: false })
        }).collect();
        let tokens: Map<String, Value> = coming.iter().map(|(id, file)| (id.clone(), Value::from(file.token.clone()))).collect();
        *self.around.session.lock().unwrap() = Some(Session { id: id.clone(), from, name, files: coming, used: Instant::now() });
        Ok(json!({ "sessionId": id, "files": tokens }))
    }

    fn take(&self, from: IpAddr, http: &mut Http<Pipe>, head: &http::Head) -> Result<Value, (u16, &'static str)> {
        let (moved, size, name) = {
            let mut session = self.around.session.lock().unwrap();
            let session = session.as_mut().filter(|session| session.from == from && session.id == head.asked("sessionId")).ok_or((403, "Unknown session"))?;
            session.used = Instant::now();
            let name = session.name.clone();
            let file = session.files.get_mut(&head.asked("fileId")).filter(|file| !file.taken && file.token == head.asked("token")).ok_or((403, "Unknown file"))?;
            file.taken = true;
            let moved = self.begin_move(&name, &file.name, false, Some(file.size));
            file.moved = Some(Arc::clone(&moved));
            (moved, file.size, name)
        };
        let result = self.new_file().and_then(|(file, path, mut to)| {
            // One byte more than promised tells whether somebody sends more.
            let done = copy(self, &moved, &mut http.body(head, false), &mut to, size.saturating_add(1));
            match done {
                Ok(done) if done == size => Ok(file),
                other => {
                    let _ = std::fs::remove_file(path);
                    Err(other.err().unwrap_or_else(|| "Only a part of it was delivered".into()))
                }
            }
        });
        match result {
            Ok(file) => {
                self.hand_over(&moved, &file, &name);
                Ok(Value::Null)
            }
            Err(reason) => {
                moved.end(&Err(reason));
                self.changed();
                self.tell_arrived(&moved);
                Err((500, "It was not delivered"))
            }
        }
    }

    fn cancel(&self, from: IpAddr, id: &str) {
        // While the user is still asked, the other side has no number yet.
        if *self.around.asks.lock().unwrap() {
            let _ = self.answer("near", false);
        }
        let mut session = self.around.session.lock().unwrap();
        if let Some(session) = session.take_if(|session| session.from == from && (id.is_empty() || session.id == id)) {
            session.files.values().filter_map(|file| file.moved.as_ref()).for_each(|moved| moved.stop());
        }
    }

    /* ---------- This computer sends something ---------- */

    fn connect(&self, device: &Device, id: &str, wait: Duration) -> Answer<Pipe> {
        if !device.secure {
            return Err(format!("Encryption is turned off in LocalSend on {}. Turn it on there and try again.", device.name));
        }
        let socket = TcpStream::connect_timeout(&SocketAddr::new(device.address, device.port), Duration::from_secs(6)).map_err(words)?;
        socket.set_read_timeout(Some(wait)).and_then(|()| socket.set_write_timeout(Some(wait))).map_err(words)?;
        // It has to be the device that introduced itself.
        let session = client(&self.keys, Trust::Hash(id.to_lowercase()), device.address)?;
        Ok(Pipe::open(session, socket)?.0)
    }

    fn ask_nearby(&self, device: &Device, id: &str, method: &str, target: &str, note: &Value, wait: Duration) -> Answer<(u16, Value)> {
        let pipe = self.connect(device, id, wait)?;
        http::exchange(pipe, method, target, &format!("{}:{}", device.address, device.port), note)
    }

    pub fn send_nearby(self: &Arc<Self>, id: &str, about: &Value) -> Answer<Value> {
        let files = outgoing(about)?;
        let Some(device) = self.around.devices.lock().unwrap().get(id).cloned() else {
            self.drop_files(&files);
            return Err("This device is no longer available".into());
        };
        let moves: Vec<Arc<Move>> = files.iter().map(|file| self.begin_move(&device.name, &file.name, true, Some(file.size))).collect();
        let (hub, id) = (Arc::clone(self), id.to_owned());
        std::thread::spawn(move || {
            let result = hub.send_all(&device, &id, &files, &moves);
            for moved in moves.iter().filter(|moved| moved.is_moving()) {
                moved.end(&result.clone().and(Err("The other device declined it".into())));
            }
            hub.drop_files(&files);
            hub.changed();
            if let Err(reason) = result {
                hub.desk.tell(Notice::new(format!("sent:{id}"), format!("Not sent to {}", device.name), reason));
            }
        });
        Ok(Value::Null)
    }

    fn send_all(&self, device: &Device, id: &str, files: &[Outgoing], moves: &[Arc<Move>]) -> Answer<()> {
        let list: Map<String, Value> = files.iter().map(|file| {
            (file.file.clone(), json!({ "id": file.file, "fileName": file.name, "size": file.size, "fileType": kind_of(&file.name) }))
        }).collect();
        let (status, note) = self.ask_nearby(device, id, "POST", "/api/localsend/v2/prepare-upload", &json!({ "info": self.card(), "files": list }), PATIENCE)?;
        match status {
            200 => {}
            204 => return Ok(()),
            401 => return Err(format!("{} asks for a PIN. Turn it off in LocalSend there, or send the files from there.", device.name)),
            403 => return Err(format!("{} declined", device.name)),
            409 => return Err(format!("{} is busy with other files", device.name)),
            _ => return Err(format!("{} did not accept the files ({status})", device.name)),
        }
        let session = note["sessionId"].as_str().unwrap_or_default();
        let mut problem = None;
        for (file, moved) in files.iter().zip(moves) {
            let Some(token) = note["files"][&file.file].as_str() else { continue };
            let target = format!("/api/localsend/v2/upload?sessionId={}&fileId={}&token={}", encode(session), encode(&file.file), encode(token));
            let result = self.send_one(device, id, file, moved, &target);
            moved.end(&result);
            self.changed();
            if let Err(reason) = result {
                if reason == "Stopped" {
                    let _ = self.ask_nearby(device, id, "POST", &format!("/api/localsend/v2/cancel?sessionId={}", encode(session)), &Value::Null, Duration::from_secs(5));
                    moves.iter().filter(|moved| moved.is_moving()).for_each(|moved| moved.end(&Err("Stopped".into())));
                    return Ok(());
                }
                problem = Some(reason);
            }
        }
        problem.map_or(Ok(()), Err)
    }

    fn send_one(&self, device: &Device, id: &str, file: &Outgoing, moved: &Move, target: &str) -> Answer<()> {
        let mut from = std::fs::File::open(file.path(&self.folder)).map_err(failed)?;
        let mut http = Http::new(self.connect(device, id, Duration::from_secs(30))?);
        http.ask("POST", target, &format!("{}:{}", device.address, device.port), "application/octet-stream", file.size).map_err(words)?;
        let done = copy(self, moved, &mut from, &mut http.socket, file.size)?;
        if done != file.size {
            return Err("The file was changed while it was being sent".into());
        }
        http.socket.flush().map_err(words)?;
        match http.head().map_err(words)?.status() {
            200..=299 => Ok(()),
            status => Err(format!("{} did not accept this file ({status})", device.name)),
        }
    }
}

impl Session {
    /// Whether the other side sends nothing more. The time counts from the end of the last file, as
    /// one file alone can take longer than that.
    fn is_over(&mut self) -> bool {
        if self.files.values().any(Coming::is_moving) {
            self.used = Instant::now();
        }
        self.used.elapsed() > Duration::from_secs(120)
    }
}

impl Coming {
    fn is_moving(&self) -> bool {
        self.moved.as_ref().is_some_and(|moved| moved.is_moving())
    }
}

/// What a file is, from its name. Phones put pictures and films into their gallery.
pub fn kind_of(name: &str) -> &'static str {
    let end = name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    match end.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "zip" => "application/zip",
        "apk" => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_file_does_not_end_the_session() {
        let one = super::super::tests::Computer::new("session");
        let long_ago = Instant::now().checked_sub(Duration::from_secs(600)).unwrap();
        let moved = one.hub.begin_move("Phone", "Film.mp4", false, Some(5));
        let film = Coming { token: "t".into(), name: "Film.mp4".into(), size: 5, moved: Some(Arc::clone(&moved)), taken: true };
        let mut session = Session { id: "s".into(), from: IpAddr::V4(GROUP), name: "Phone".into(), files: HashMap::from([("1".into(), film)]), used: long_ago };
        assert!(!session.is_over());
        // The next file is asked for a moment after the end of this one.
        moved.end(&Ok(()));
        assert!(!session.is_over());
        session.used = long_ago;
        assert!(session.is_over());
    }
}
