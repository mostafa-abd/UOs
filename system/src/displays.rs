//! The displays: which are on, where they stand, their resolution and size of text, turning
//! them off when nobody is there, and warmer colours. The compositor offers a protocol for each.
//! It tells by itself when a display is connected, so nothing here looks again and again.

use crate::displays_plan::{is_in_place, key, plan, view, Arrangement, Choice, Head, Mode, Place};
use crate::files::home;
use crate::run::{run, Answer};
use crate::wayland::Arg::{New, Number};
use crate::wayland::{number, read_text, Wayland, REGISTRY};
use crate::{owner, session};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::os::fd::FromRawFd;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// So long a new picture stays unless somebody who can see it says that it is good.
const TRY: Duration = Duration::from_secs(15);
const GONE: &str = "The displays cannot be managed here";

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Done,
    Refused,
    /// Something changed in between.
    TooLate,
}

/// The colours of a display that is on.
#[derive(Default)]
struct Light {
    output: u32,
    control: u32,
    steps: u32,
}

#[derive(Default)]
struct State {
    manager: u32,
    power: u32,
    gamma: u32,
    serial: u32,
    heads: BTreeMap<u32, Head>,
    /// By the names that the registry gave.
    lights: BTreeMap<u32, Light>,
    request: u32,
    outcome: Option<Outcome>,
    /// Which displays `choice` is for.
    key: String,
    choice: Option<Choice>,
    /// The choice to go back to, and when.
    before: Option<(Choice, Instant)>,
    asleep: bool,
    warmth: u32,
    cannot_warm: bool,
}

impl State {
    fn heads(&self) -> Vec<Head> {
        self.heads.values().cloned().collect()
    }
}

pub struct Displays {
    wayland: Wayland,
    state: Mutex<State>,
    news: Condvar,
    /// Only one change at a time.
    changing: Mutex<()>,
    tell: OnceLock<Box<dyn Fn(Value) + Send + Sync>>,
}

fn file() -> PathBuf {
    home().join(".config/universal-os/displays.json")
}

fn saved() -> Value {
    fs::read_to_string(file()).ok().and_then(|text| serde_json::from_str(&text).ok()).filter(Value::is_object).unwrap_or(json!({}))
}

fn save(key: &str, choice: &Choice) -> std::io::Result<()> {
    let mut all = saved();
    all[key] = choice.write();
    let new = file().with_extension("new");
    fs::create_dir_all(new.parent().unwrap_or(&new))?;
    fs::write(&new, all.to_string())?;
    fs::rename(new, file())
}

impl Displays {
    /// Connects and waits until all displays are known, so they can be set up before the desktop.
    pub fn connect() -> std::io::Result<Arc<Self>> {
        let displays = Arc::new(Displays {
            wayland: Wayland::connect()?,
            state: Mutex::default(),
            news: Condvar::new(),
            changing: Mutex::new(()),
            tell: OnceLock::new(),
        });
        let listener = Arc::clone(&displays);
        std::thread::spawn(move || listener.wayland.listen(|object, opcode, args| Self::handle(&listener, object, opcode, args)));
        let state = displays.state.lock().unwrap();
        drop(displays.news.wait_timeout_while(state, Duration::from_secs(2), |state| state.serial == 0));
        Ok(displays)
    }

    /// `tell` hears about every change.
    pub fn listen(&self, tell: impl Fn(Value) + Send + Sync + 'static) {
        let _ = self.tell.set(Box::new(tell));
    }

    fn announce(&self) {
        if let Some(tell) = self.tell.get() {
            tell(self.view());
        }
    }

    pub fn view(&self) -> Value {
        let state = self.state.lock().unwrap();
        let Some(choice) = &state.choice else { return Value::Null };
        let mut view = view(&state.heads(), choice);
        view["left"] = state.before.as_ref().map(|(_, end)| end.saturating_duration_since(Instant::now()).as_secs()).into();
        view["cannotWarm"] = state.cannot_warm.into();
        view
    }

    /* ---------- News from the compositor ---------- */

    fn handle(self: &Arc<Self>, object: u32, opcode: u16, args: &[u8]) {
        let mut state = self.state.lock().unwrap();
        let state = &mut *state;
        if object == REGISTRY {
            return self.offered(state, opcode, args);
        }
        if object == state.manager {
            match opcode {
                0 => drop(state.heads.insert(number(args, 0), Head { scale: 256, ..Head::default() })),
                1 => {
                    state.serial = number(args, 0);
                    self.news.notify_all();
                    if !state.asleep && key(&state.heads()) != state.key {
                        self.settle_soon();
                    }
                }
                _ => {}
            }
        } else if object == state.request && state.outcome.is_none() {
            state.outcome = [Outcome::Done, Outcome::Refused, Outcome::TooLate].get(usize::from(opcode)).copied();
            self.news.notify_all();
        } else if state.heads.contains_key(&object) {
            head_event(&mut state.heads, object, opcode, args);
        } else if let Some(light) = state.lights.values_mut().find(|light| light.control == object) {
            if opcode == 0 {
                light.steps = number(args, 0);
                self.color(light, state.warmth);
            } else {
                self.wayland.send(light.control, 1, &[]);
                light.control = 0;
                state.cannot_warm = true;
            }
        } else {
            mode_event(&mut state.heads, object, opcode, args);
        }
    }

    fn offered(&self, state: &mut State, opcode: u16, args: &[u8]) {
        let name = number(args, 0);
        if opcode == 1 {
            state.lights.remove(&name);
            return;
        }
        let interface = read_text(args, 4);
        match interface.as_str() {
            "zwlr_output_manager_v1" => state.manager = self.wayland.bind(name, &interface, 2),
            "zwlr_output_power_manager_v1" => state.power = self.wayland.bind(name, &interface, 1),
            "zwlr_gamma_control_manager_v1" => state.gamma = self.wayland.bind(name, &interface, 1),
            "wl_output" => {
                let output = self.wayland.bind(name, &interface, 1);
                state.lights.insert(name, Light { output, ..Light::default() });
                self.warm_all(state);
            }
            _ => {}
        }
    }

    /* ---------- Where they stand ---------- */

    fn settle_soon(self: &Arc<Self>) {
        let displays = Arc::clone(self);
        std::thread::spawn(move || {
            // A display that was just connected often comes and goes once.
            std::thread::sleep(Duration::from_millis(400));
            displays.settle();
            displays.announce();
        });
    }

    /// Shows the displays that are connected as they were chosen the last time. While the screen
    /// is locked only the main one is on, because the lock covers no other.
    pub fn settle(&self) {
        let (choice, known) = {
            let mut state = self.state.lock().unwrap();
            let heads = state.heads();
            let now = key(&heads);
            if now != state.key || state.choice.is_none() {
                state.before = None;
                let saved = Choice::read(&saved()[&now]).filter(|choice| plan(&heads, choice).is_ok());
                state.choice = saved.or_else(|| Choice::first(&heads));
                state.key = now;
            }
            (state.choice.clone(), heads.len())
        };
        let Some(choice) = choice else { return };
        if let Err(reason) = self.show(&choice) {
            eprintln!("The {known} displays were not set up: {reason}");
        }
    }

    fn show(&self, choice: &Choice) -> Answer<()> {
        let _one = self.changing.lock().unwrap();
        let mut choice = choice.clone();
        if owner::is_locked() {
            choice.arrangement = Arrangement::One;
        }
        for _ in 0..4 {
            let state = self.state.lock().unwrap();
            let heads = state.heads();
            let places = plan(&heads, &choice)?;
            let moved = !is_in_place(&heads, &places);
            if moved {
                match self.request(state, &places)? {
                    Outcome::Done => {}
                    Outcome::Refused => return Err("This display does not work with these settings".into()),
                    Outcome::TooLate => {
                        std::thread::sleep(Duration::from_millis(200));
                        continue;
                    }
                }
            } else {
                drop(state);
            }
            let several = heads.len() > 1 && choice.arrangement != Arrangement::One;
            let main = session::MainDisplay { name: choice.main, has_neighbours: choice.arrangement != Arrangement::Mirror };
            let changed = session::set_main_display(several.then_some(main))?;
            // Before the shell is there, a rule in rc.xml opens it at the right place.
            if several && (moved || changed) && self.tell.get().is_some() {
                move_shell();
            }
            return Ok(());
        }
        Err("The displays keep changing. Try again".into())
    }

    fn request(&self, mut state: MutexGuard<State>, places: &[Place]) -> Answer<Outcome> {
        if state.manager == 0 {
            return Err(GONE.into());
        }
        let send = |object, opcode, args: &[_]| self.wayland.send(object, opcode, args);
        state.request = send(state.manager, 0, &[New, Number(state.serial)]);
        state.outcome = None;
        let request = state.request;
        for (id, head) in &state.heads {
            let Some(place) = places.iter().find(|place| place.name == head.name) else { continue };
            let Some(mode) = place.mode else {
                send(request, 1, &[Number(*id)]);
                continue;
            };
            let part = send(request, 0, &[New, Number(*id)]);
            match head.modes.iter().find(|(_, other)| *other == mode) {
                Some((mode, _)) => send(part, 0, &[Number(*mode)]),
                None => send(part, 1, &[Number(mode.width), Number(mode.height), Number(mode.refresh)]),
            };
            send(part, 2, &[Number(place.x), Number(0)]);
            send(part, 4, &[Number(place.scale)]);
        }
        send(request, 2, &[]);
        let wait = Duration::from_secs(8);
        let (mut state, _) = self.news.wait_timeout_while(state, wait, |state| state.outcome.is_none()).unwrap();
        send(request, 4, &[]);
        state.request = 0;
        state.outcome.ok_or_else(|| "The displays did not answer".into())
    }

    /// Shows what the user chose. It goes back by itself unless `keep` comes in time.
    pub fn try_out(self: &Arc<Self>, choice: &Value) -> Answer<Value> {
        let choice = Choice::read(choice).ok_or("Unknown request")?;
        let before = {
            let state = self.state.lock().unwrap();
            plan(&state.heads(), &choice)?;
            let now = state.choice.clone().ok_or(GONE)?;
            state.before.as_ref().map_or(now, |(before, _)| before.clone())
        };
        if let Err(reason) = self.show(&choice) {
            // The compositor may have changed one display before it refused another.
            let _ = self.show(&before);
            return Err(reason);
        }
        let end = Instant::now() + TRY;
        {
            let mut state = self.state.lock().unwrap();
            state.choice = Some(choice);
            state.before = Some((before, end));
        }
        let displays = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(TRY);
            let is_waiting = displays.state.lock().unwrap().before.as_ref().is_some_and(|(_, other)| *other == end);
            if is_waiting {
                let _ = displays.go_back();
            }
        });
        self.announce();
        Ok(self.view())
    }

    pub fn go_back(&self) -> Answer<Value> {
        let before = {
            let mut state = self.state.lock().unwrap();
            let Some((before, _)) = state.before.take() else { return Ok(Value::Null) };
            state.choice = Some(before.clone());
            before
        };
        let shown = self.show(&before);
        self.announce();
        shown.map(|()| Value::Null)
    }

    pub fn keep(&self) -> Answer<Value> {
        {
            let mut state = self.state.lock().unwrap();
            if state.before.take().is_none() {
                return Err("The displays went back to how they were before".into());
            }
            let choice = state.choice.as_ref().ok_or(GONE)?;
            save(&state.key, choice).map_err(|error| format!("The choice was not saved: {error}"))?;
        }
        self.announce();
        Ok(Value::Null)
    }

    /* ---------- Off and on ---------- */

    pub fn sleep(&self, asleep: bool) {
        {
            let mut state = self.state.lock().unwrap();
            state.asleep = asleep;
            if state.power != 0 {
                for light in state.lights.values() {
                    let power = self.wayland.send(state.power, 0, &[New, Number(light.output)]);
                    self.wayland.send(power, 0, &[Number(u32::from(!asleep))]);
                    self.wayland.send(power, 1, &[]);
                }
            }
        }
        if !asleep {
            // Some displays look disconnected while they are off.
            self.settle();
            self.warm_all(&mut self.state.lock().unwrap());
        }
    }

    /* ---------- Warmer colours ---------- */

    /// 0 shows the colours as they are, 100 takes most of the blue away.
    pub fn warm(&self, percent: u64) -> Answer<Value> {
        let mut state = self.state.lock().unwrap();
        state.warmth = percent.min(100) as u32;
        state.cannot_warm = false;
        self.warm_all(&mut state);
        Ok(Value::Null)
    }

    fn warm_all(&self, state: &mut State) {
        if state.gamma == 0 {
            state.cannot_warm = state.warmth > 0;
            return;
        }
        for light in state.lights.values_mut() {
            match (state.warmth, light.control) {
                (0, 0) => {}
                (0, control) => {
                    self.wayland.send(control, 1, &[]);
                    (light.control, light.steps) = (0, 0);
                }
                (_, 0) => light.control = self.wayland.send(state.gamma, 0, &[New, Number(light.output)]),
                (warmth, _) => self.color(light, warmth),
            }
        }
    }

    fn color(&self, light: &Light, warmth: u32) {
        // It has no steps until the compositor has answered.
        if light.steps == 0 {
            return;
        }
        let table = || -> std::io::Result<File> {
            let id = unsafe { libc::memfd_create(c"light".as_ptr(), libc::MFD_CLOEXEC) };
            if id < 0 {
                return Err(std::io::Error::last_os_error());
            }
            let mut file = unsafe { File::from_raw_fd(id) };
            file.write_all(&ramp(light.steps, warmth))?;
            std::io::Seek::rewind(&mut file)?;
            Ok(file)
        };
        match table() {
            Ok(file) => self.wayland.send_file(light.control, 0, &file),
            Err(error) => eprintln!("The colours were not changed: {error}"),
        }
    }
}

/// How bright each step of red, green and blue is.
fn ramp(steps: u32, warmth: u32) -> Vec<u8> {
    // At most the light of a bulb with 2700 kelvin.
    let least = [100, 66, 34];
    let steps = u64::from(steps);
    let channel = |least: u64| {
        let most = 65535 * (10_000 - (100 - least) * u64::from(warmth)) / 10_000;
        (0..steps).flat_map(move |step| ((most * step / (steps - 1).max(1)) as u16).to_ne_bytes())
    };
    least.into_iter().flat_map(channel).collect()
}

fn head_event(heads: &mut BTreeMap<u32, Head>, id: u32, opcode: u16, args: &[u8]) {
    if opcode == 9 {
        heads.remove(&id);
        return;
    }
    let Some(head) = heads.get_mut(&id) else { return };
    let value = number(args, 0);
    match opcode {
        0 => head.name = read_text(args, 0),
        2 => head.size = value,
        3 => head.modes.push((value, Mode::default())),
        4 => head.on = value != 0,
        5 => head.mode = head.modes.iter().find(|(id, _)| *id == value).map_or(head.mode, |(_, mode)| *mode),
        6 => (head.x, head.y) = (value, number(args, 4)),
        7 => head.turned = value % 2 == 1,
        8 => head.scale = value.max(1),
        10 => head.make = read_text(args, 0),
        11 => head.model = read_text(args, 0),
        12 => head.serial = read_text(args, 0),
        _ => {}
    }
}

fn mode_event(heads: &mut BTreeMap<u32, Head>, id: u32, opcode: u16, args: &[u8]) {
    let Some(head) = heads.values_mut().find(|head| head.modes.iter().any(|(other, _)| *other == id)) else { return };
    let Some(at) = head.modes.iter().position(|(other, _)| *other == id) else { return };
    let mode = &mut head.modes[at].1;
    match opcode {
        0 => (mode.width, mode.height) = (number(args, 0), number(args, 4)),
        1 => mode.refresh = number(args, 0),
        2 => head.preferred = Some(id),
        _ => drop(head.modes.remove(at)),
    }
}

/// Moves the desktop to the main display. Only the compositor can move a window that fills the
/// screen, and it listens to a key for that. See rc.xml.
fn move_shell() {
    // The compositor reads its settings again first.
    std::thread::sleep(Duration::from_millis(250));
    let _ = run("wtype", &["-k", "XF86Launch9"], 5);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayland::text;

    #[test]
    fn a_display_is_read_from_its_events() {
        let mut heads = BTreeMap::from([(5, Head::default())]);
        let numbers = |values: &[u32]| values.iter().flat_map(|value| value.to_ne_bytes()).collect::<Vec<u8>>();
        head_event(&mut heads, 5, 0, &text("eDP-1"));
        head_event(&mut heads, 5, 3, &numbers(&[6]));
        mode_event(&mut heads, 6, 0, &numbers(&[1366, 768]));
        mode_event(&mut heads, 6, 1, &numbers(&[60012]));
        mode_event(&mut heads, 6, 2, &[]);
        head_event(&mut heads, 5, 4, &numbers(&[1]));
        head_event(&mut heads, 5, 5, &numbers(&[6]));
        let head = &heads[&5];
        assert_eq!(head.mode, Mode { width: 1366, height: 768, refresh: 60012 });
        assert!(head.on && head.name == "eDP-1" && head.preferred == Some(6));
        head_event(&mut heads, 5, 9, &[]);
        assert!(heads.is_empty());
    }

    #[test]
    fn warm_colours_have_less_blue() {
        let last = |ramp: &[u8], channel: usize| {
            let at = (channel + 1) * 512 - 2;
            u16::from_ne_bytes([ramp[at], ramp[at + 1]])
        };
        let normal = ramp(256, 0);
        assert_eq!((normal.len(), last(&normal, 0), last(&normal, 2)), (1536, 65535, 65535));
        let warm = ramp(256, 100);
        assert!(last(&warm, 0) == 65535 && last(&warm, 1) > last(&warm, 2) && last(&warm, 2) > 20000);
    }
}
