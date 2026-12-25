//! universal-os-lock --keyboard: the keyboard on the desktop. It stands above all windows, also
//! above the shell, which fills the whole screen. It can be moved, and presses its keys through a
//! keyboard of its own (virtual-keyboard-v1), so every app sees real keys.
//!
//! The bridge writes a line whenever the look or the layout is another one, see `Board::read`. With
//! "keymap" and "group" in it comes what the compositor needs. This writes "layout" when the key
//! for the next layout was pressed, and "close" for the red button. It ends with its input.

use crate::board::{Board, Place, LAYOUT};
use crate::letters::Fonts;
use crate::paint::Canvas;
use crate::screen::{wait, Offers, Part};
use crate::wayland::Arg::{New, Number, Text};
use crate::wayland::{number, read_text, Wayland, REGISTRY};
use crate::{point, tell, Inbox, DISPLAY};
use serde_json::Value;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::process::exit;
use std::time::Instant;

/// Above all windows, also those that fill the screen.
const OVERLAY: u32 = 3;
const BOTTOM: u32 = 2;
const LEFT: u32 = 4;
const ALL_SIDES: u32 = 15;
/// The space below it at the beginning.
const FOOT: i32 = 12;

struct Keyboard {
    wayland: Wayland,
    offers: Offers,
    fonts: Fonts,
    board: Board,
    part: Option<Part>,
    layer: u32,
    scaler: u32,
    /// In parts of 120.
    scale: u32,
    screen: [i32; 2],
    /// From the left and from the bottom.
    place: [i32; 2],
    pointer: u32,
    touch: u32,
    shape: u32,
    /// Where the pointer or the finger is, and where the keyboard was taken to move it.
    at: [f32; 2],
    grip: Option<[f32; 2]>,

    /// Our own keyboard for the compositor.
    keys: u32,
    keymap: String,
    group: u32,
    /// The key that is down now.
    down: Option<u32>,
    start: Instant,
}

fn fail(reason: &str) -> ! {
    eprintln!("The keyboard on the screen ended: {reason}");
    exit(1);
}

impl Keyboard {
    fn offered(&mut self, args: &[u8]) {
        let (name, interface) = (number(args, 0), read_text(args, 4));
        let version = number(args, 8 + (number(args, 4) as usize).next_multiple_of(4));
        let offers = &mut self.offers;
        let place = match interface.as_str() {
            "wl_compositor" => (&mut offers.compositor, 4),
            "wl_shm" => (&mut offers.shm, 1),
            "wp_viewporter" => (&mut offers.viewporter, 1),
            "wp_fractional_scale_manager_v1" => (&mut offers.scales, 1),
            "wp_cursor_shape_manager_v1" => (&mut offers.shapes, 1),
            "zwlr_layer_shell_v1" => (&mut offers.layers, 1),
            "zwp_virtual_keyboard_manager_v1" => (&mut offers.keyboards, 1),
            "wl_seat" if offers.seat == 0 => (&mut offers.seat, 4),
            _ => return,
        };
        *place.0 = self.wayland.bind(name, &interface, version.min(place.1));
    }

    /// Asks for the whole screen first, because nothing else says how large it is.
    fn begin(&mut self) {
        let offers = &self.offers;
        if [offers.compositor, offers.shm, offers.viewporter, offers.layers, offers.keyboards, offers.seat].contains(&0) {
            fail("the compositor does not let a program type");
        }
        let surface = self.wayland.send(offers.compositor, 0, &[New]);
        let mut part = Part::on(&self.wayland, offers, surface, 0, [1, 1]);
        part.stale = false;
        self.part = Some(part);
        if offers.scales != 0 {
            self.scaler = self.wayland.send(offers.scales, 1, &[New, Number(surface)]);
        }
        let args = [New, Number(surface), Number(0), Number(OVERLAY), Text("universal-os-keyboard")];
        self.layer = self.wayland.send(offers.layers, 0, &args);
        self.wayland.send(self.layer, 1, &[Number(ALL_SIDES)]);
        // It does not care for the space of others, and takes none from them.
        self.wayland.send(self.layer, 2, &[Number(-1i32 as u32)]);
        self.wayland.send(surface, 6, &[]);
        self.keys = self.wayland.send(offers.keyboards, 0, &[Number(offers.seat), New]);
    }

    fn configured(&mut self, serial: u32, size: [i32; 2]) {
        self.wayland.send(self.layer, 6, &[Number(serial)]);
        if self.screen[0] > 0 || size[0] < 1 {
            return;
        }
        self.screen = size;
        let board = self.board.size(size);
        self.place = [(size[0] - board[0]) / 2, FOOT];
        self.wayland.send(self.layer, 1, &[Number(BOTTOM | LEFT)]);
        self.wayland.send(self.layer, 0, &board.map(|side| Number(side as u32)));
        self.put();
        if let Some(part) = &mut self.part {
            (part.size, part.stale) = (board, true);
        }
    }

    /// The next picture is at the new place.
    fn put(&self) {
        self.wayland.send(self.layer, 3, &[0, 0, self.place[1] as u32, self.place[0] as u32].map(Number));
    }

    /* ---------- Keys ---------- */

    /// The helpers count without a key of their own, also for a click of the pointer.
    fn hold(&self, bits: u32) {
        self.wayland.send(self.keys, 2, &[bits, 0, self.board.locks(), self.group].map(Number));
    }

    fn key(&self, code: u32, is_down: bool) {
        let time = self.start.elapsed().as_millis() as u32;
        self.wayland.send(self.keys, 1, &[time, code, is_down.into()].map(Number));
    }

    fn press(&mut self) {
        let Some(part) = &mut self.part else { return };
        self.grip = None;
        match self.board.at(self.at, part.size.map(|side| side as f32)) {
            Place::Close => tell("close"),
            Place::Ground => self.grip = Some(self.at),
            Place::Key(code) => {
                part.stale = true;
                if self.keymap.is_empty() {
                    return;
                }
                let writes = self.board.press(code);
                if code == LAYOUT {
                    return tell("layout");
                }
                self.hold(self.board.mods());
                if writes {
                    self.key(code, true);
                    self.down = Some(code);
                }
            }
        }
    }

    /// While a key is down, the app repeats it by itself.
    fn let_go(&mut self) {
        self.grip = None;
        let last = self.down.take();
        if let Some(code) = last {
            self.key(code, false);
        }
        self.board.release();
        if last.is_some() {
            self.hold(self.board.mods());
        }
        if let Some(part) = &mut self.part {
            part.stale = true;
        }
    }

    /// The surface moves with the finger, so the finger stays at the same place on it.
    fn moved(&mut self, at: [f32; 2]) {
        self.at = at;
        let (Some(grip), Some(part)) = (self.grip, &self.part) else { return };
        let most = [self.screen[0] - part.size[0], self.screen[1] - part.size[1]];
        let place = [self.place[0] + (at[0] - grip[0]) as i32, self.place[1] - (at[1] - grip[1]) as i32];
        let place = [place[0].clamp(0, most[0].max(0)), place[1].clamp(0, most[1].max(0))];
        if place != self.place {
            self.place = place;
            self.put();
            self.wayland.send(part.surface, 6, &[]);
        }
    }

    /// A line of the bridge.
    fn read(&mut self, line: &[u8]) {
        let Ok(news) = serde_json::from_slice::<Value>(line) else { return };
        self.board.read(&news, &mut self.fonts);
        self.group = news["group"].as_u64().unwrap_or(0) as u32;
        let keymap = news["keymap"].as_str().unwrap_or_default();
        if !keymap.is_empty() && keymap != self.keymap && self.use_keymap(keymap).is_ok() {
            keymap.clone_into(&mut self.keymap);
        }
        if let Some(part) = self.part.as_mut().filter(|_| self.screen[0] > 0) {
            part.stale = true;
        }
    }

    fn use_keymap(&self, text: &str) -> std::io::Result<()> {
        let mut file = unsafe {
            let file = libc::memfd_create(c"keymap".as_ptr(), libc::MFD_CLOEXEC);
            if file < 0 {
                return Err(std::io::Error::last_os_error());
            }
            File::from_raw_fd(file)
        };
        file.write_all(text.as_bytes())?;
        file.write_all(&[0])?;
        // Format 1 is the text of XKB.
        self.wayland.send_file(self.keys, 0, &[Number(1), Number(text.len() as u32 + 1)], &file);
        Ok(())
    }

    /* ---------- The compositor ---------- */

    fn seat_event(&mut self, abilities: u32) {
        let seat = self.offers.seat;
        if abilities & 1 != 0 && self.pointer == 0 {
            self.pointer = self.wayland.send(seat, 0, &[New]);
        }
        if abilities & 4 != 0 && self.touch == 0 {
            self.touch = self.wayland.send(seat, 2, &[New]);
        }
    }

    fn pointer_event(&mut self, opcode: u16, args: &[u8]) {
        match opcode {
            0 => {
                if self.offers.shapes != 0 {
                    if self.shape == 0 {
                        self.shape = self.wayland.send(self.offers.shapes, 1, &[New, Number(self.pointer)]);
                    }
                    // 1 is the usual arrow.
                    self.wayland.send(self.shape, 1, &[Number(number(args, 0)), Number(1)]);
                }
                self.at = point(args, 8);
            }
            1 if self.down.is_some() || self.grip.is_some() => self.let_go(),
            2 => self.moved(point(args, 4)),
            3 if number(args, 12) == 1 => self.press(),
            3 => self.let_go(),
            _ => {}
        }
    }

    fn touch_event(&mut self, opcode: u16, args: &[u8]) {
        match opcode {
            0 => {
                // A second finger ends the key of the first one, as when somebody types fast.
                self.let_go();
                self.at = point(args, 16);
                self.press();
            }
            1 | 4 => self.let_go(),
            2 => self.moved(point(args, 8)),
            _ => {}
        }
    }

    fn event(&mut self, object: u32, opcode: u16, args: &[u8]) {
        match (object, opcode) {
            (DISPLAY, 0) => fail(&read_text(args, 8)),
            (REGISTRY, 0) => self.offered(args),
            _ if object == 0 => {}
            _ if object == self.layer && opcode == 0 => self.configured(number(args, 0), [4, 8].map(|at| number(args, at) as i32)),
            // The display is gone. The bridge shows the keyboard again on another one.
            _ if object == self.layer => fail("the display is gone"),
            _ if object == self.scaler => {
                self.scale = number(args, 0).clamp(60, 480);
                if let Some(part) = self.part.as_mut().filter(|_| self.screen[0] > 0) {
                    part.stale = true;
                }
            }
            _ if object == self.offers.seat && opcode == 0 => self.seat_event(number(args, 0)),
            _ if object == self.pointer => self.pointer_event(opcode, args),
            _ if object == self.touch => self.touch_event(opcode, args),
            _ => {
                if let Some(part) = &mut self.part {
                    part.release(object);
                }
            }
        }
    }

    fn draw(&mut self) {
        let Some(part) = self.part.as_mut().filter(|part| part.stale) else { return };
        let factor = self.scale as f32 / 120.0;
        let paint = |canvas: &mut Canvas| self.board.draw(canvas, &mut self.fonts, factor);
        part.draw(&self.wayland, self.offers.shm, factor, paint);
    }
}

pub fn main() {
    let wayland = Wayland::connect().unwrap_or_else(|error| fail(&error.to_string()));
    let socket = wayland.socket().unwrap_or_else(|error| fail(&error.to_string()));
    let sync = wayland.send(DISPLAY, 0, &[New]);
    let mut keyboard = Keyboard {
        wayland, offers: Offers::default(), fonts: Fonts::new(), board: Board::of_desktop(), part: None, layer: 0, scaler: 0, scale: 120,
        screen: [0, 0], place: [0, 0], pointer: 0, touch: 0, shape: 0, at: [0.0, 0.0], grip: None, keys: 0, keymap: String::new(), group: 0,
        down: None, start: Instant::now(),
    };
    let mut inbox = Inbox::new(socket);
    let mut words = Vec::new();
    loop {
        // The bridge has to wait until the compositor knows this keyboard.
        let input = if keyboard.keys == 0 { -1 } else { 0 };
        let [compositor, bridge] = wait([inbox.socket.as_raw_fd(), input], -1);
        if compositor {
            if !inbox.fill() {
                fail("the compositor is gone");
            }
            inbox.take(|object, opcode, args, _| {
                if object == sync {
                    keyboard.begin();
                } else {
                    keyboard.event(object, opcode, args);
                }
            });
        }
        if bridge {
            let mut part = [0; 16 * 1024];
            let size = std::io::stdin().lock().read(&mut part).unwrap_or(0);
            if size == 0 {
                // A key that is down would stay so.
                keyboard.let_go();
                return keyboard.hold(0);
            }
            words.extend(&part[..size]);
            // Only the newest line counts.
            if let Some(end) = words.iter().rposition(|byte| *byte == b'\n') {
                let start = words[..end].iter().rposition(|byte| *byte == b'\n').map_or(0, |start| start + 1);
                keyboard.read(&words[start..end]);
                words.drain(..=end);
            }
        }
        keyboard.draw();
    }
}
