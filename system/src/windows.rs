//! Follows the windows of real apps through the "foreign toplevel" protocol of the compositor,
//! so the dock can show, bring forward and close them. It speaks the few messages it needs.

use crate::wayland::{message, number, open, read_events, read_text, text, REGISTRY};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};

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

impl Windows {
    pub fn connect() -> std::io::Result<Self> {
        Ok(Windows { socket: Mutex::new(open()?), state: Arc::default(), shell: Mutex::new(None) })
    }

    fn send(&self, object: u32, opcode: u16, args: &[u8]) {
        let _ = self.socket.lock().unwrap().write_all(&message(object, opcode, args));
    }

    /// Reads events until the compositor ends, and tells `on_change` when a window changed.
    pub fn listen(&self, mut on_change: impl FnMut(Value)) {
        let Ok(socket) = self.socket.lock().unwrap().try_clone() else { return };
        read_events(socket, |object, opcode, args| {
            if self.handle(object, opcode, args) {
                on_change(self.list());
            }
        });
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
            crate::placing::forget(id);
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
            // Not a window for the user, see bin/universal-os-overlay.
            .filter(|(_, window)| window.app != "universal-os-backdrop")
            .map(|(id, window)| {
                json!({
                    "id": id, "app": window.app, "title": window.title, "active": window.active,
                    "minimized": window.minimized, "maximized": window.maximized, "full": window.full,
                    "desk": crate::placing::desk_of(*id, window.active && !window.minimized), "top": crate::placing::is_on_top(*id),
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
            "zoom-in" => (&["ctrl"], "KP_Add"),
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
        crate::keyboard::press(held, key)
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

    /// Gives a window the focus and waits until it has it, because keys work on that one.
    pub fn bring(&self, id: u32) -> Result<(), String> {
        let is_active = || self.state.lock().unwrap().windows.get(&id).is_some_and(|window| window.active);
        if !self.known(id) || *self.shell.lock().unwrap() == Some(id) {
            return Err("This window is not open any more".into());
        }
        if is_active() {
            return Ok(());
        }
        self.activate(id);
        for _ in 0..80 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            if is_active() {
                return Ok(());
            }
        }
        Err("This window does not answer".into())
    }

    /// The name by which its app calls itself.
    pub fn app_of(&self, id: u32) -> String {
        self.state.lock().unwrap().windows.get(&id).map(|window| window.app.clone()).unwrap_or_default()
    }

    /// Waits until a window has lost the focus, or for a moment.
    pub fn wait_until_resting(&self, id: u32) {
        for _ in 0..60 {
            if !self.state.lock().unwrap().windows.get(&id).is_some_and(|window| window.active) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    pub fn is_maximized(&self, id: u32) -> bool {
        self.state.lock().unwrap().windows.get(&id).is_some_and(|window| window.maximized)
    }

    /// Puts the shell in front of all apps, for example to show a menu or a search.
    pub fn front(&self) {
        if let Some(shell) = *self.shell.lock().unwrap() {
            self.activate(shell);
        }
    }

    /// Gives the shell the size of its display again. The compositor tells the size only when it
    /// changes, so the shell leaves the full screen and comes back before anything is drawn.
    pub fn fit(&self) {
        if let Some(shell) = *self.shell.lock().unwrap() {
            self.send(shell, 9, &[]);
            self.send(shell, 8, &[0; 4]);
        }
    }

    /// Puts the apps in front of the shell again, in the order they had.
    pub fn back(&self, order: &[u32]) {
        for id in order {
            // The compositor would go to the desktop of a window on another one.
            if crate::placing::is_shown(*id) && self.state.lock().unwrap().windows.get(id).is_some_and(|window| !window.minimized) {
                self.activate(*id);
            }
        }
    }
}
