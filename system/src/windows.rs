//! Follows the windows of real apps through the "foreign toplevel" protocol of the compositor,
//! so the dock can show, bring forward and close them. It speaks the few messages it needs.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};

const REGISTRY: u32 = 2;
const SEAT: u32 = 3;
const MANAGER: u32 = 4;

#[derive(Default, Clone)]
struct Window {
    title: String,
    app: String,
    maximized: bool,
    minimized: bool,
    active: bool,
    full: bool,
}

#[derive(Default)]
struct State {
    windows: BTreeMap<u32, Window>,
    /// From the back to the front, as far as the focus tells.
    order: Vec<u32>,
}

pub struct Windows {
    socket: Mutex<UnixStream>,
    state: Arc<Mutex<State>>,
    /// The name of the window that holds the shell.
    shell: Mutex<Option<u32>>,
}

fn message(object: u32, opcode: u16, args: &[u8]) -> Vec<u8> {
    let size = (8 + args.len()) as u32;
    let mut bytes = object.to_ne_bytes().to_vec();
    bytes.extend((size << 16 | u32::from(opcode)).to_ne_bytes());
    bytes.extend(args);
    bytes
}

fn text(value: &str) -> Vec<u8> {
    let mut bytes = (value.len() as u32 + 1).to_ne_bytes().to_vec();
    bytes.extend(value.as_bytes());
    bytes.push(0);
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes
}

fn number(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 4).map_or(0, |part| u32::from_ne_bytes(part.try_into().unwrap()))
}

fn read_text(bytes: &[u8], at: usize) -> String {
    let length = number(bytes, at) as usize;
    let end = (at + 4 + length).min(bytes.len());
    let part = bytes.get(at + 4..end).unwrap_or_default();
    String::from_utf8_lossy(part.strip_suffix(&[0]).unwrap_or(part)).into_owned()
}

impl Windows {
    pub fn connect() -> std::io::Result<Self> {
        let folder = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
        let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
        let mut socket = UnixStream::connect(std::path::Path::new(&folder).join(display))?;
        socket.write_all(&message(1, 1, &REGISTRY.to_ne_bytes()))?;
        Ok(Windows { socket: Mutex::new(socket), state: Arc::default(), shell: Mutex::new(None) })
    }

    fn send(&self, object: u32, opcode: u16, args: &[u8]) {
        let _ = self.socket.lock().unwrap().write_all(&message(object, opcode, args));
    }

    /// Reads events until the compositor ends, and tells `on_change` when a window changed.
    pub fn listen(&self, mut on_change: impl FnMut(Value)) {
        let Ok(mut socket) = self.socket.lock().unwrap().try_clone() else { return };
        let mut head = [0; 8];
        while socket.read_exact(&mut head).is_ok() {
            let (object, word) = (number(&head, 0), number(&head, 4));
            let mut args = vec![0; (word >> 16).saturating_sub(8) as usize];
            if socket.read_exact(&mut args).is_err() {
                return;
            }
            if self.handle(object, word as u16, &args) {
                on_change(self.list());
            }
        }
    }

    /// Returns true when there is something new to tell.
    fn handle(&self, object: u32, opcode: u16, args: &[u8]) -> bool {
        match (object, opcode) {
            (1, 0) => eprintln!("Wayland: {}", read_text(args, 8)),
            (REGISTRY, 0) => self.offered(number(args, 0), &read_text(args, 4)),
            (MANAGER, 0) => {
                let mut state = self.state.lock().unwrap();
                let id = number(args, 0);
                state.windows.insert(id, Window::default());
                state.order.push(id);
            }
            _ => return self.window_event(object, opcode, args),
        }
        false
    }

    fn offered(&self, name: u32, interface: &str) {
        let (id, version) = match interface {
            "wl_seat" => (SEAT, 1u32),
            "zwlr_foreign_toplevel_manager_v1" => (MANAGER, 2),
            _ => return,
        };
        let mut args = name.to_ne_bytes().to_vec();
        args.extend(text(interface));
        args.extend(version.to_ne_bytes());
        args.extend(id.to_ne_bytes());
        self.send(REGISTRY, 0, &args);
    }

    fn window_event(&self, id: u32, opcode: u16, args: &[u8]) -> bool {
        let mut state = self.state.lock().unwrap();
        if opcode == 6 {
            state.windows.remove(&id);
            state.order.retain(|other| *other != id);
            drop(state);
            self.send(id, 7, &[]);
            return true;
        }
        let Some(window) = state.windows.get_mut(&id) else { return false };
        match opcode {
            0 => window.title = read_text(args, 0),
            1 => window.app = read_text(args, 0),
            4 => {
                let has = |state: u32| (4..args.len()).step_by(4).any(|at| number(args, at) == state);
                window.maximized = has(0);
                window.minimized = has(1);
                window.active = has(2);
                window.full = has(3);
            }
            5 => {
                let (active, app) = (window.active, window.app.clone());
                if active {
                    state.order.retain(|other| *other != id);
                    state.order.push(id);
                }
                let mut shell = self.shell.lock().unwrap();
                // The first window of all is the shell itself.
                if shell.is_none() && !app.is_empty() {
                    *shell = Some(id);
                }
                return true;
            }
            _ => {}
        }
        false
    }

    /// Every window but the shell, from the back to the front.
    pub fn list(&self) -> Value {
        let shell = *self.shell.lock().unwrap();
        let state = self.state.lock().unwrap();
        let known = state.order.iter().filter(|id| Some(**id) != shell);
        known
            .filter_map(|id| state.windows.get(id).map(|window| (id, window)))
            .filter(|(_, window)| !window.app.is_empty() || !window.title.is_empty())
            .map(|(id, window)| {
                json!({
                    "id": id, "app": window.app, "title": window.title, "active": window.active,
                    "minimized": window.minimized, "maximized": window.maximized, "full": window.full,
                })
            })
            .collect()
    }

    fn known(&self, id: u32) -> bool {
        self.state.lock().unwrap().windows.contains_key(&id)
    }

    fn activate(&self, id: u32) {
        self.send(id, 4, &SEAT.to_ne_bytes());
    }

    /// Presses keys for the app in front, for its menu in the menu bar. The page can only name
    /// one of these, it cannot type.
    pub fn press(name: &str) -> Result<(), String> {
        let (held, key): (&[&str], &str) = match name {
            "undo" => (&["ctrl"], "z"),
            "redo" => (&["ctrl", "shift"], "z"),
            "cut" => (&["ctrl"], "x"),
            "copy" => (&["ctrl"], "c"),
            "paste" => (&["ctrl"], "v"),
            "select-all" => (&["ctrl"], "a"),
            "find" => (&["ctrl"], "f"),
            "print" => (&["ctrl"], "p"),
            "zoom-in" => (&["ctrl"], "plus"),
            "zoom-out" => (&["ctrl"], "minus"),
            "zoom-reset" => (&["ctrl"], "0"),
            "new-tab" => (&["ctrl"], "t"),
            "reopen-tab" => (&["ctrl", "shift"], "t"),
            "close-tab" => (&["ctrl"], "w"),
            "new-window" => (&["ctrl"], "n"),
            "new-private-window" => (&["ctrl", "shift"], "n"),
            "reload" => (&["ctrl"], "r"),
            "back" => (&["alt"], "Left"),
            "forward" => (&["alt"], "Right"),
            "history" => (&["ctrl"], "h"),
            "bookmark" => (&["ctrl"], "d"),
            "bookmarks" => (&["ctrl", "shift"], "o"),
            "terminal-copy" => (&["ctrl", "shift"], "c"),
            "terminal-paste" => (&["ctrl", "shift"], "v"),
            "terminal-find" => (&["ctrl", "shift"], "r"),
            "terminal-new-window" => (&["ctrl", "shift"], "n"),
            _ => return Err("Unknown request".into()),
        };
        let mut args: Vec<&str> = held.iter().flat_map(|key| ["-M", key]).collect();
        args.extend(["-k", key]);
        args.extend(held.iter().rev().flat_map(|key| ["-m", key]));
        crate::run::run("wtype", &args, 5).map(|_| ())
    }

    pub fn act(&self, id: u32, what: &str) -> Result<(), String> {
        if !self.known(id) || *self.shell.lock().unwrap() == Some(id) {
            return Err("This window is not open any more".into());
        }
        match what {
            "show" => {
                self.send(id, 3, &[]);
                self.activate(id);
            }
            "minimize" => self.send(id, 2, &[]),
            "close" => self.send(id, 5, &[]),
            _ => return Err("Unknown request".into()),
        }
        Ok(())
    }

    /// Puts the shell in front of all apps, for example to show a menu or a search.
    pub fn front(&self) {
        if let Some(shell) = *self.shell.lock().unwrap() {
            self.activate(shell);
        }
    }

    /// Puts the apps in front of the shell again, in the order they had.
    pub fn back(&self, order: &[u32]) {
        for id in order {
            if self.state.lock().unwrap().windows.get(id).is_some_and(|window| !window.minimized) {
                self.activate(*id);
            }
        }
    }
}
