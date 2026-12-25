//! Speaks with the compositor: the few parts of the Wayland protocol that the bridge needs.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::Mutex;

pub const REGISTRY: u32 = 2;

pub fn message(object: u32, opcode: u16, args: &[u8]) -> Vec<u8> {
    let size = (8 + args.len()) as u32;
    let mut bytes = object.to_ne_bytes().to_vec();
    bytes.extend((size << 16 | u32::from(opcode)).to_ne_bytes());
    bytes.extend(args);
    bytes
}

pub fn text(value: &str) -> Vec<u8> {
    let mut bytes = (value.len() as u32 + 1).to_ne_bytes().to_vec();
    bytes.extend(value.as_bytes());
    bytes.push(0);
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes
}

pub fn number(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 4).map_or(0, |part| u32::from_ne_bytes(part.try_into().unwrap()))
}

pub fn read_text(bytes: &[u8], at: usize) -> String {
    let length = number(bytes, at) as usize;
    let end = (at + 4 + length).min(bytes.len());
    let part = bytes.get(at + 4..end).unwrap_or_default();
    String::from_utf8_lossy(part.strip_suffix(&[0]).unwrap_or(part)).into_owned()
}

pub fn open() -> std::io::Result<UnixStream> {
    let folder = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    let mut socket = UnixStream::connect(std::path::Path::new(&folder).join(display))?;
    socket.write_all(&message(1, 1, &REGISTRY.to_ne_bytes()))?;
    Ok(socket)
}

pub enum Arg<'a> {
    Number(u32),
    Text(&'a str),
    /// The place where the message names the object it makes.
    New,
}

/// `last` is the number of the newest object.
fn write_args(args: &[Arg], last: &mut u32) -> (Vec<u8>, u32) {
    let (mut bytes, mut new) = (Vec::new(), 0);
    for arg in args {
        match arg {
            Arg::Number(value) => bytes.extend(value.to_ne_bytes()),
            Arg::Text(value) => bytes.extend(text(value)),
            Arg::New => {
                *last += 1;
                new = *last;
                bytes.extend(new.to_ne_bytes());
            }
        }
    }
    (bytes, new)
}

/// A connection that gives every new object the next number, as the protocol asks for.
pub struct Wayland {
    socket: Mutex<(UnixStream, u32)>,
}

impl Wayland {
    pub fn connect() -> std::io::Result<Self> {
        Ok(Wayland { socket: Mutex::new((open()?, REGISTRY)) })
    }

    /// Returns the number of the new object, or 0 when the message makes none.
    pub fn send(&self, object: u32, opcode: u16, args: &[Arg]) -> u32 {
        let mut socket = self.socket.lock().unwrap();
        let (bytes, new) = write_args(args, &mut socket.1);
        // A closed socket means that the compositor ended, and the desktop ends with it.
        let _ = socket.0.write_all(&message(object, opcode, &bytes));
        new
    }

    /// The same for a message that also passes an open file.
    pub fn send_file(&self, object: u32, opcode: u16, args: &[Arg], file: &File) -> u32 {
        self.send_files(object, opcode, args, &[file.as_raw_fd()])
    }

    /// Not more than two files.
    pub fn send_files(&self, object: u32, opcode: u16, args: &[Arg], files: &[RawFd]) -> u32 {
        let mut socket = self.socket.lock().unwrap();
        let (bytes, new) = write_args(args, &mut socket.1);
        let bytes = message(object, opcode, &bytes);
        let mut part = libc::iovec { iov_base: bytes.as_ptr() as *mut _, iov_len: bytes.len() };
        let mut space = [0u64; 4];
        let size = size_of_val(files) as u32;
        unsafe {
            let mut head: libc::msghdr = std::mem::zeroed();
            head.msg_iov = &mut part;
            head.msg_iovlen = 1;
            head.msg_control = space.as_mut_ptr().cast();
            head.msg_controllen = libc::CMSG_SPACE(size) as _;
            assert!(head.msg_controllen as usize <= size_of_val(&space));
            let control = libc::CMSG_FIRSTHDR(&head);
            (*control).cmsg_level = libc::SOL_SOCKET;
            (*control).cmsg_type = libc::SCM_RIGHTS;
            (*control).cmsg_len = libc::CMSG_LEN(size) as _;
            for (at, file) in files.iter().enumerate() {
                libc::CMSG_DATA(control).cast::<libc::c_int>().add(at).write_unaligned(*file);
            }
            libc::sendmsg(socket.0.as_raw_fd(), &head, libc::MSG_NOSIGNAL);
        }
        new
    }

    /// Only the tests of the lock need it.
    #[cfg(test)]
    #[allow(dead_code)]
    pub fn on(socket: UnixStream) -> Self {
        Wayland { socket: Mutex::new((socket, REGISTRY)) }
    }

    /// The same connection once more, for a program that reads it in its own way.
    pub fn socket(&self) -> std::io::Result<UnixStream> {
        self.socket.lock().unwrap().0.try_clone()
    }

    /// Takes something that the registry offered.
    pub fn bind(&self, name: u32, interface: &str, version: u32) -> u32 {
        self.send(REGISTRY, 0, &[Arg::Number(name), Arg::Text(interface), Arg::Number(version), Arg::New])
    }

    /// Reads events until the compositor ends: the object, the number of the event, its arguments.
    pub fn listen(&self, mut handle: impl FnMut(u32, u16, &[u8])) {
        let Ok(socket) = self.socket() else { return };
        read_events(socket, |object, opcode, args| {
            if (object, opcode) == (1, 0) {
                eprintln!("Wayland: {}", read_text(args, 8));
            }
            handle(object, opcode, args);
        });
    }
}

pub fn read_events(mut socket: UnixStream, mut handle: impl FnMut(u32, u16, &[u8])) {
    let mut head = [0; 8];
    while socket.read_exact(&mut head).is_ok() {
        let (object, word) = (number(&head, 0), number(&head, 4));
        let mut args = vec![0; (word >> 16).saturating_sub(8) as usize];
        if socket.read_exact(&mut args).is_err() {
            return;
        }
        handle(object, word as u16, &args);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_padded_and_read_back() {
        assert_eq!(text("abc").len(), 8);
        assert_eq!(text("abcd").len(), 12);
        assert_eq!(read_text(&text("Dell 24"), 0), "Dell 24");
        assert_eq!(read_text(&[9, 0, 0, 0, b'a'], 0), "a");
        assert_eq!(number(&[1, 0], 0), 0);
    }

    #[test]
    fn a_message_starts_with_its_object_and_size() {
        let bytes = message(7, 3, &[1, 2, 3, 4]);
        assert_eq!((number(&bytes, 0), number(&bytes, 4)), (7, 12 << 16 | 3));
    }
}
