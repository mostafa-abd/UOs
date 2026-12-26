//! The keyboard as the compositor tells about it: which layout is on now. And a keyboard of our
//! own, which presses keys for the app in front, for example for a button of the mouse.
//!
//! The compositor tells every program about the layout, also those without a window. It has no way
//! to choose one, see keyboard.rs for that.

use crate::keys::{COMMAND, CONTROL, OPTION, SHIFT};
use crate::run::{run, Answer};
use crate::wayland::Arg::{New, Number};
use crate::wayland::{number, read_text, Wayland, REGISTRY};
use crate::xkb;
use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::net::UnixStream;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub enum News {
    /// The text of the keymap that is in use from now on.
    Keymap(String),
    /// The number of the layout in it.
    Group(usize),
    /// Whether Ctrl, Alt or the Windows key is held now, also by an app in front.
    Held(bool),
}

/// The bits of Ctrl, Alt and the Windows key in a keymap.
const HELPERS: u32 = 4 | 8 | 64;

struct Keyboard {
    wayland: Wayland,
    /// The numbers of the seat, and of what makes keyboards, on our connection.
    seat: u32,
    manager: u32,
    /// Our own keyboard, made when the first key is pressed.
    own: Mutex<u32>,
    start: Instant,
}

static KEYBOARD: OnceLock<Keyboard> = OnceLock::new();

/// Reads what the compositor sends, with the open files in it.
pub fn read(socket: &UnixStream, mut handle: impl FnMut(u32, u16, &[u8], &mut VecDeque<File>)) {
    let (mut bytes, mut files) = (Vec::new(), VecDeque::new());
    let mut room = vec![0u8; 16 * 1024];
    loop {
        let mut space = [0u64; 32];
        unsafe {
            let mut part = libc::iovec { iov_base: room.as_mut_ptr().cast(), iov_len: room.len() };
            let mut head: libc::msghdr = std::mem::zeroed();
            head.msg_iov = &mut part;
            head.msg_iovlen = 1;
            head.msg_control = space.as_mut_ptr().cast();
            head.msg_controllen = std::mem::size_of_val(&space) as _;
            let size = libc::recvmsg(socket.as_raw_fd(), &mut head, libc::MSG_CMSG_CLOEXEC);
            if size < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            if size < 1 {
                return;
            }
            bytes.extend(&room[..size as usize]);
            let mut control = libc::CMSG_FIRSTHDR(&head);
            while let Some(message) = control.as_ref() {
                if (message.cmsg_level, message.cmsg_type) == (libc::SOL_SOCKET, libc::SCM_RIGHTS) {
                    let count = (message.cmsg_len as usize - libc::CMSG_LEN(0) as usize) / 4;
                    let first = libc::CMSG_DATA(control).cast::<libc::c_int>();
                    files.extend((0..count).map(|at| File::from_raw_fd(first.add(at).read_unaligned())));
                }
                control = libc::CMSG_NXTHDR(&head, control);
            }
        }
        let mut at = 0;
        while bytes.len() - at >= 8 {
            let word = number(&bytes, at + 4);
            let size = (word >> 16).max(8) as usize;
            if bytes.len() - at < size {
                break;
            }
            handle(number(&bytes, at), word as u16, &bytes[at + 8..at + size], &mut files);
            at += size;
        }
        bytes.drain(..at);
    }
}

fn text_of(file: &File, size: u32) -> Option<String> {
    let mut bytes = vec![0; size.min(4 * 1024 * 1024) as usize];
    std::os::unix::fs::FileExt::read_exact_at(file, &mut bytes, 0).ok()?;
    let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
    bytes.truncate(end);
    String::from_utf8(bytes).ok()
}

/// Follows the keyboard until the compositor ends.
pub fn listen(mut tell: impl FnMut(News)) -> std::io::Result<()> {
    let wayland = Wayland::connect()?;
    let socket = wayland.socket()?;
    let mut offers = Vec::new();
    let mut waiting = Some(wayland);
    let mut keyboard = 0;
    // Answers when everything that the registry offers was told.
    let done = waiting.as_ref().unwrap().send(1, 0, &[New]);
    read(&socket, |object, opcode, args, files| {
        if (object, opcode) == (REGISTRY, 0) {
            offers.push((number(args, 0), read_text(args, 4)));
        } else if object == done && waiting.is_some() {
            let wayland = waiting.take().expect("it was checked");
            let find = |name: &str| offers.iter().find(|(_, offer)| offer == name).map(|(id, _)| *id);
            let Some(seat) = find("wl_seat") else { return };
            let seat = wayland.bind(seat, "wl_seat", 5);
            let manager = "zwp_virtual_keyboard_manager_v1";
            let manager = find(manager).map_or(0, |id| wayland.bind(id, manager, 1));
            let _ = KEYBOARD.set(Keyboard { wayland, seat, manager, own: Mutex::new(0), start: Instant::now() });
        } else if let Some(known) = KEYBOARD.get() {
            // The seat has a keyboard only when one is connected.
            if (object, opcode) == (known.seat, 0) && keyboard == 0 && number(args, 0) & 2 != 0 {
                keyboard = known.wayland.send(known.seat, 1, &[New]);
            } else if keyboard != 0 && object == keyboard {
                match opcode {
                    0 => {
                        let text = files.pop_front().and_then(|file| text_of(&file, number(args, 4)));
                        tell(News::Keymap(text.unwrap_or_default()));
                    }
                    // The compositor tells it to every program, not only to the one in front.
                    4 => {
                        tell(News::Held((number(args, 4) | number(args, 8)) & HELPERS != 0));
                        tell(News::Group(number(args, 16) as usize));
                    }
                    _ => {}
                }
            }
        }
    });
    Ok(())
}

impl Keyboard {
    /// Always an English keyboard, whatever layout is on, so that Ctrl C is Ctrl C.
    fn own(&self) -> Answer<u32> {
        let mut own = self.own.lock().unwrap();
        if *own != 0 {
            return Ok(*own);
        }
        if self.manager == 0 {
            return Err("The compositor does not accept keys".into());
        }
        let text = xkb::compile("evdev", "us", "", "")?;
        let mut file = unsafe {
            let file = libc::memfd_create(c"keymap".as_ptr(), libc::MFD_CLOEXEC);
            if file < 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            File::from_raw_fd(file)
        };
        file.write_all(text.as_bytes()).and_then(|()| file.write_all(&[0])).map_err(|error| error.to_string())?;
        *own = self.wayland.send(self.manager, 0, &[Number(self.seat), New]);
        // Format 1 is the text of XKB.
        self.wayland.send_file(*own, 0, &[Number(1), Number(text.len() as u32 + 1)], &file);
        Ok(*own)
    }

    fn press(&self, held: u8, key: u32) -> Answer<()> {
        // The number of each key in Linux, and its bit in the keymap.
        let helpers = [(CONTROL, 29, 4), (OPTION, 56, 8), (SHIFT, 42, 1), (COMMAND, 125, 64)];
        let own = self.own()?;
        let time = || Number(self.start.elapsed().as_millis() as u32);
        let hold = |bits: u32| self.wayland.send(own, 2, &[Number(bits), Number(0), Number(0), Number(0)]);
        let mut bits = 0;
        for (_, code, bit) in helpers.iter().filter(|(one, ..)| held & one != 0) {
            self.wayland.send(own, 1, &[time(), Number(*code), Number(1)]);
            bits |= bit;
            hold(bits);
        }
        self.wayland.send(own, 1, &[time(), Number(key), Number(1)]);
        // Some apps miss a key that is let go at once.
        std::thread::sleep(Duration::from_millis(12));
        self.wayland.send(own, 1, &[time(), Number(key), Number(0)]);
        for (_, code, bit) in helpers.iter().rev().filter(|(one, ..)| held & one != 0) {
            self.wayland.send(own, 1, &[time(), Number(*code), Number(0)]);
            bits &= !bit;
            hold(bits);
        }
        Ok(())
    }
}

/// Presses a key for the app in front, while others are held.
pub fn press(held: u8, key: u32) -> Answer<()> {
    static ONE_BY_ONE: Mutex<()> = Mutex::new(());
    let _turn = ONE_BY_ONE.lock().unwrap();
    KEYBOARD.get().ok_or("The keyboard is not known")?.press(held, key)
}

/// The same with the program wtype, which brings a keymap with the one key that it needs.
pub fn press_named(held: &[&str], name: &str) -> Answer<()> {
    let mut args: Vec<&str> = held.iter().flat_map(|key| ["-M", key]).collect();
    args.extend(["-k", name]);
    args.extend(held.iter().rev().flat_map(|key| ["-m", key]));
    run("wtype", &args, 5).map(drop)
}
