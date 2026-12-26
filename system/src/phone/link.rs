//! One open connection to a device: lines of JSON over an encrypted connection.
//!
//! Devices find each other with a message to the whole network. Whoever hears it connects, says
//! who it is, and then waits for the other side to begin with the encryption.

use super::keys::Keys;
use super::packet::{line_of, read, Identity, LONGEST_IDENTITY};
use super::secure::{client, server, shake_hands, Trust};
use crate::run::Answer;
use rustls::Connection;
use serde_json::{json, Value};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(10);
/// A device that is not linked can only ask for that.
const LONGEST_OF_STRANGERS: usize = 16 * 1024;
/// Contacts and messages of a linked phone come in long lines.
const LONGEST: usize = 24 << 20;

/// The end that sends. It never waits for the network.
pub struct Link {
    queue: Sender<Vec<u8>>,
    wake: UnixStream,
    socket: TcpStream,
    pub address: IpAddr,
}

impl Link {
    pub fn send(&self, packet: &Value) -> bool {
        self.queue.send(line_of(packet)).is_ok() && (&self.wake).write_all(&[1]).is_ok()
    }

    pub fn close(&self) {
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}

/// The end that hears, for a thread of its own.
pub struct Line {
    session: Connection,
    socket: TcpStream,
    text: Vec<u8>,
    queue: Receiver<Vec<u8>>,
    wake: UnixStream,
}

/// A device that is connected now.
pub struct Met {
    pub identity: Identity,
    pub certificate: Vec<u8>,
    pub link: Link,
    pub line: Line,
}

/// Notices within half a minute when the other device is gone without saying so.
fn prepare(socket: &TcpStream) -> std::io::Result<()> {
    socket.set_nodelay(true)?;
    socket.set_read_timeout(Some(PATIENCE))?;
    socket.set_write_timeout(Some(PATIENCE))?;
    for (level, name, value) in [
        (libc::SOL_SOCKET, libc::SO_KEEPALIVE, 1),
        (libc::IPPROTO_TCP, libc::TCP_KEEPIDLE, 10),
        (libc::IPPROTO_TCP, libc::TCP_KEEPINTVL, 5),
        (libc::IPPROTO_TCP, libc::TCP_KEEPCNT, 3),
        (libc::IPPROTO_TCP, libc::TCP_USER_TIMEOUT, 25_000),
    ] {
        let size = size_of::<i32>() as libc::socklen_t;
        unsafe { libc::setsockopt(socket.as_raw_fd(), level, name, (&raw const value).cast(), size) };
    }
    Ok(())
}

/// Reads the first line of a connection that is not encrypted yet, and nothing that comes after it.
fn first_line(socket: &mut TcpStream) -> Answer<Vec<u8>> {
    let end = Instant::now() + Duration::from_secs(5);
    let (mut line, mut byte) = (Vec::new(), [0]);
    while line.len() < LONGEST_IDENTITY && Instant::now() < end {
        match socket.read(&mut byte) {
            Ok(1) if byte[0] == b'\n' => return Ok(line),
            Ok(1) => line.push(byte[0]),
            Ok(_) => break,
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("The device did not identify itself".into())
}

/// What is needed to meet others: `me` is the packet with which this computer introduces itself.
pub struct Introduction<'a> {
    pub keys: &'a Keys,
    pub me: Value,
    /// Who the device with this number has to be, or nothing when it may not come in at all.
    pub trust: &'a dyn Fn(&Identity) -> Option<Trust>,
}

impl Introduction<'_> {
    /// Somebody connected to this computer and says first who it is.
    pub fn welcome(&self, mut socket: TcpStream) -> Answer<Met> {
        prepare(&socket).map_err(|error| error.to_string())?;
        let hello = read(&first_line(&mut socket)?).ok_or("The device did not identify itself")?;
        let theirs = Identity::read(&hello).ok_or("The device did not identify itself")?;
        // Both are only there when the device answers a message of this computer.
        let me = &self.me["body"];
        let wrong = |key: &str, mine: &Value| !hello["body"][key].is_null() && hello["body"][key] != *mine && hello["body"][key] != mine.to_string();
        if wrong("targetDeviceId", &me["deviceId"]) || wrong("targetProtocolVersion", &me["protocolVersion"]) {
            return Err("This was intended for another device".into());
        }
        let trust = (self.trust)(&theirs).ok_or("This device cannot connect")?;
        let address = socket.peer_addr().map_err(|error| error.to_string())?.ip();
        let session = client(self.keys, trust, address)?;
        self.finish(session, socket, theirs)
    }

    /// This computer heard a device and connects to it.
    pub fn visit(&self, address: SocketAddr, theirs: Identity) -> Answer<Met> {
        let trust = (self.trust)(&theirs).ok_or("This device cannot connect")?;
        let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(5)).map_err(|error| error.to_string())?;
        prepare(&socket).map_err(|error| error.to_string())?;
        let mut me = self.me.clone();
        me["body"]["targetDeviceId"] = json!(theirs.id);
        me["body"]["targetProtocolVersion"] = json!(theirs.version);
        socket.write_all(&line_of(&me)).map_err(|error| error.to_string())?;
        self.finish(server(self.keys, trust, true)?, socket, theirs)
    }

    fn finish(&self, mut session: Connection, mut socket: TcpStream, mut identity: Identity) -> Answer<Met> {
        let certificate = shake_hands(&mut session, &mut socket)?;
        if certificate.is_empty() {
            return Err("The device showed no certificate".into());
        }
        let mut text = Vec::new();
        if identity.version >= 8 {
            // What was said before the encryption could come from anybody.
            session.writer().write_all(&line_of(&self.me)).map_err(|error| error.to_string())?;
            let end = Instant::now() + PATIENCE;
            let line = loop {
                if let Some(at) = text.iter().position(|byte| *byte == b'\n') {
                    let rest = text.split_off(at + 1);
                    break std::mem::replace(&mut text, rest);
                }
                if text.len() > LONGEST_IDENTITY || Instant::now() > end {
                    return Err("The device did not identify itself".into());
                }
                let before = text.len();
                let moved = session.complete_io(&mut socket).map_err(|error| error.to_string())?;
                take(&mut session, &mut text)?;
                if moved == (0, 0) && text.len() == before {
                    return Err("The device disconnected again".into());
                }
            };
            let again = read(&line).as_ref().and_then(Identity::read).ok_or("The device did not identify itself")?;
            if again.id != identity.id || again.version != identity.version {
                return Err("The device changed its name while it was connecting".into());
            }
            identity = again;
        }
        let address = socket.peer_addr().map_err(|error| error.to_string())?.ip();
        let (bell, wake) = UnixStream::pair().map_err(|error| error.to_string())?;
        let (sender, queue) = channel();
        for end in [&bell, &wake] {
            end.set_nonblocking(true).map_err(|error| error.to_string())?;
        }
        let link = Link { queue: sender, wake: bell, socket: socket.try_clone().map_err(|error| error.to_string())?, address };
        Ok(Met { identity, certificate, link, line: Line { session, socket, text, queue, wake } })
    }
}

/// Moves what was decrypted into `text`.
fn take(session: &mut Connection, text: &mut Vec<u8>) -> Answer<()> {
    let state = session.process_new_packets().map_err(|error| error.to_string())?;
    let start = text.len();
    text.resize(start + state.plaintext_bytes_to_read(), 0);
    session.reader().read_exact(&mut text[start..]).map_err(|error| error.to_string())
}

impl Line {
    /// Hands on every packet until the connection ends. `is_linked` says how long lines may be.
    pub fn listen(mut self, is_linked: impl Fn() -> bool, mut on_packet: impl FnMut(Value)) {
        self.session.set_buffer_limit(None);
        let _ = self.socket.set_nonblocking(true);
        let result = self.run(&is_linked, &mut on_packet);
        self.session.send_close_notify();
        let _ = self.session.write_tls(&mut self.socket);
        let _ = self.socket.shutdown(Shutdown::Both);
        if let Err(reason) = result {
            eprintln!("The connection to a device ended: {reason}");
        }
    }

    fn run(&mut self, is_linked: &dyn Fn() -> bool, on_packet: &mut dyn FnMut(Value)) -> Answer<()> {
        let words = |error: std::io::Error| error.to_string();
        // How much of the text was already looked at.
        let mut seen = 0;
        loop {
            while let Some(at) = self.text[seen..].iter().position(|byte| *byte == b'\n') {
                let rest = self.text.split_off(seen + at + 1);
                let line = std::mem::replace(&mut self.text, rest);
                seen = 0;
                if let Some(packet) = read(&line) {
                    on_packet(packet);
                }
            }
            seen = self.text.len();
            let longest = if is_linked() { LONGEST } else { LONGEST_OF_STRANGERS };
            if seen > longest {
                return Err("a line was too long".into());
            }

            while let Ok(bytes) = self.queue.try_recv() {
                self.session.writer().write_all(&bytes).map_err(words)?;
            }
            while self.session.wants_write() {
                match self.session.write_tls(&mut self.socket) {
                    Ok(_) => {}
                    Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                    Err(error) => return Err(words(error)),
                }
            }

            let more = if self.session.wants_write() { libc::POLLOUT } else { 0 };
            let mut waiting = [
                libc::pollfd { fd: self.socket.as_raw_fd(), events: libc::POLLIN | more, revents: 0 },
                libc::pollfd { fd: self.wake.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            ];
            if unsafe { libc::poll(waiting.as_mut_ptr(), 2, -1) } < 0 {
                continue;
            }
            if waiting[1].revents != 0 {
                let mut bells = [0; 64];
                // No bell any more: this computer let the device go.
                if matches!((&self.wake).read(&mut bells), Ok(0)) {
                    return Ok(());
                }
            }
            if waiting[0].revents & !libc::POLLOUT != 0 {
                match self.session.read_tls(&mut self.socket) {
                    Ok(0) => return Ok(()),
                    Ok(_) => {}
                    Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => continue,
                    Err(error) => return Err(words(error)),
                }
                take(&mut self.session, &mut self.text)?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::packet::{introduce, packet};
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc::channel;

    fn me(keys: &Keys, name: &str) -> Value {
        introduce(&keys.id, name, false)
    }

    #[test]
    fn two_devices_meet_and_talk() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = door.local_addr().unwrap();
        let (one, two) = (Keys::new().unwrap(), Keys::new().unwrap());
        let host = Identity::read(&me(&two, "Two")).unwrap();
        let (sender, heard) = channel();
        let other = std::thread::spawn(move || {
            let trust = |_: &Identity| Some(Trust::Anybody);
            let met = Introduction { keys: &two, me: me(&two, "Two"), trust: &trust }.welcome(door.accept().unwrap().0).unwrap();
            assert_eq!(met.identity.name, "One");
            let link = met.link;
            assert!(link.send(&packet("ping", json!({ "message": "hello" }))));
            met.line.listen(|| true, |packet| sender.send(packet["body"]["long"].as_str().map(str::len)).unwrap());
        });
        let trust = |_: &Identity| Some(Trust::Anybody);
        let met = Introduction { keys: &one, me: me(&one, "One"), trust: &trust }.visit(address, host).unwrap();
        assert_eq!(met.identity.name, "Two");
        // Longer than one part of an encrypted connection, and than what the kernel takes at once.
        let link = met.link;
        assert!(link.send(&packet("ping", json!({ "long": "x".repeat(3 << 20) }))));
        let (sender, pings) = channel();
        let reader = std::thread::spawn(move || met.line.listen(|| true, |packet| sender.send(packet["body"]["message"].clone()).unwrap()));
        assert_eq!(pings.recv().unwrap(), "hello");
        assert_eq!(heard.recv().unwrap(), Some(3 << 20));
        link.close();
        reader.join().unwrap();
        other.join().unwrap();
    }

    #[test]
    fn strangers_and_wrong_targets_stay_outside() {
        for wrong in ["target", "stranger", "noise"] {
            let door = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = door.local_addr().unwrap();
            let keys = Keys::new().unwrap();
            let other = std::thread::spawn(move || {
                let trust = |_: &Identity| (wrong != "stranger").then_some(Trust::Anybody);
                Introduction { keys: &keys, me: me(&keys, "Two"), trust: &trust }.welcome(door.accept().unwrap().0).is_err()
            });
            let mut hello = me(&Keys::new().unwrap(), "One");
            if wrong == "target" {
                hello["body"]["targetDeviceId"] = "somebody".into();
            }
            let line = if wrong == "noise" { b"GET / HTTP/1.1\n".to_vec() } else { line_of(&hello) };
            let mut socket = TcpStream::connect(address).unwrap();
            socket.write_all(&line).unwrap();
            assert!(other.join().unwrap(), "{wrong}");
        }
    }
}
