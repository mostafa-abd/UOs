//! Turns the displays off, and locks the screen, when nobody has used the computer for a while.
//! The compositor keeps the time and speaks up once, so nothing has to look again and again. It
//! waits while an app, such as a player of videos, asks to keep the screen on.

use crate::run::Answer;
use crate::wayland::Arg::{New, Number};
use crate::wayland::{number, read_text, Wayland, REGISTRY};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The page paints the screen black before the displays turn off. When they are on again, it is
/// the first thing on them, and not what was open before the screen was locked.
const PAINT: Duration = Duration::from_millis(900);
const MOST_MINUTES: u64 = 240;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// The page shows something that moves.
    Saver,
    Off,
    Lock,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Timer {
    seconds: u32,
    step: Step,
    /// Counts only while the computer runs on its battery.
    battery: bool,
}

/// `lock` counts from the moment the displays turn off. A battery halves the first time. The screen
/// saver comes before that or not at all.
fn timers(off: u64, lock: Option<u64>, saver: u64) -> Vec<Timer> {
    let mut timers = Vec::new();
    if saver != 0 {
        timers.push(Timer { seconds: saver as u32 * 60, step: Step::Saver, battery: false });
    }
    if off == 0 {
        return timers;
    }
    for (seconds, battery) in [(off * 60, false), (off * 30, true)] {
        let timer = |seconds: u64, step| Timer { seconds: seconds as u32, step, battery };
        timers.push(timer(seconds, Step::Off));
        timers.extend(lock.map(|lock| timer(seconds + lock * 60, Step::Lock)));
    }
    timers
}

/// What the timers need from the rest of the bridge.
pub trait Room: Send + Sync {
    fn on_battery(&self) -> bool;
    /// An app plays something on the whole screen, and does not tell the compositor.
    fn is_watching(&self) -> bool;
    /// Black on or off.
    fn paint(&self, black: bool);
    /// The screen saver on or off.
    fn save(&self, on: bool);
    fn power(&self, on: bool);
    fn lock(&self);
}

#[derive(Default)]
struct State {
    notifier: u32,
    seat: u32,
    timers: BTreeMap<u32, Timer>,
    off: bool,
    saves: bool,
    /// Grows with every sign of life.
    signs: u64,
}

pub struct Idle {
    wayland: Wayland,
    state: Mutex<State>,
    room: Box<dyn Room>,
}

impl Idle {
    pub fn connect(room: impl Room + 'static) -> std::io::Result<Arc<Self>> {
        let idle = Arc::new(Idle { wayland: Wayland::connect()?, state: Mutex::default(), room: Box::new(room) });
        let listener = Arc::clone(&idle);
        std::thread::spawn(move || listener.wayland.listen(|object, opcode, args| Self::handle(&listener, object, opcode, args)));
        Ok(idle)
    }

    /// In minutes. 0 never turns the displays off, and without `lock` the screen stays open. A
    /// `saver` of 0 is none.
    pub fn set(&self, off: u64, lock: Option<u64>, saver: u64) -> Answer<Value> {
        if off > MOST_MINUTES || saver > MOST_MINUTES || lock.is_some_and(|lock| lock > MOST_MINUTES) {
            return Err("Unknown request".into());
        }
        let mut state = self.state.lock().unwrap();
        if state.notifier == 0 || state.seat == 0 {
            return Err("The displays cannot turn off by themselves here".into());
        }
        for id in std::mem::take(&mut state.timers).into_keys() {
            self.wayland.send(id, 0, &[]);
        }
        for timer in timers(off, lock, saver) {
            self.start(&mut state, timer);
        }
        Ok(Value::Null)
    }

    fn start(&self, state: &mut State, timer: Timer) {
        let args = [New, Number(timer.seconds * 1000), Number(state.seat)];
        let id = self.wayland.send(state.notifier, 1, &args);
        state.timers.insert(id, timer);
    }

    fn handle(self: &Arc<Self>, object: u32, opcode: u16, args: &[u8]) {
        let mut state = self.state.lock().unwrap();
        if (object, opcode) == (REGISTRY, 0) {
            let (name, interface) = (number(args, 0), read_text(args, 4));
            match interface.as_str() {
                "ext_idle_notifier_v1" => state.notifier = self.wayland.bind(name, &interface, 1),
                "wl_seat" if state.seat == 0 => state.seat = self.wayland.bind(name, &interface, 1),
                _ => {}
            }
            return;
        }
        let Some(timer) = state.timers.get(&object).copied() else { return };
        let idle = Arc::clone(self);
        if opcode == 0 {
            let signs = state.signs;
            std::thread::spawn(move || idle.act(object, timer, signs));
            return;
        }
        state.signs += 1;
        let (off, saves) = (std::mem::take(&mut state.off), std::mem::take(&mut state.saves));
        if off || saves {
            std::thread::spawn(move || {
                if off {
                    idle.room.power(true);
                    idle.room.paint(false);
                }
                if saves {
                    idle.room.save(false);
                }
            });
        }
    }

    fn act(&self, id: u32, timer: Timer, signs: u64) {
        if timer.battery && !self.room.on_battery() {
            return;
        }
        if self.room.is_watching() {
            let mut state = self.state.lock().unwrap();
            // Asks again after the same time.
            if state.timers.remove(&id).is_some() {
                self.wayland.send(id, 0, &[]);
                self.start(&mut state, timer);
            }
            return;
        }
        let is_quiet = |state: &State| state.signs == signs;
        match timer.step {
            Step::Lock if is_quiet(&self.state.lock().unwrap()) => self.room.lock(),
            Step::Lock => {}
            Step::Saver => {
                let mut state = self.state.lock().unwrap();
                if is_quiet(&state) && !state.off {
                    state.saves = true;
                    drop(state);
                    self.room.save(true);
                }
            }
            Step::Off => {
                if self.state.lock().unwrap().off {
                    return;
                }
                self.room.paint(true);
                std::thread::sleep(PAINT);
                let mut state = self.state.lock().unwrap();
                if !is_quiet(&state) {
                    drop(state);
                    return self.room.paint(false);
                }
                state.off = true;
                self.room.power(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_follows_the_displays_and_a_battery_is_faster() {
        let times: Vec<_> = timers(10, Some(5), 0).iter().map(|timer| (timer.seconds, timer.step, timer.battery)).collect();
        assert_eq!(
            times,
            [(600, Step::Off, false), (900, Step::Lock, false), (300, Step::Off, true), (600, Step::Lock, true)]
        );
        assert!(timers(2, None, 0).iter().all(|timer| timer.step == Step::Off));
        assert!(timers(0, Some(5), 0).is_empty());
        assert_eq!(timers(0, None, 3), [Timer { seconds: 180, step: Step::Saver, battery: false }]);
    }
}
