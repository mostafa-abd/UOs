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
    Sleep,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Timer {
    seconds: u32,
    step: Step,
}

/// What happens after how many seconds, once on power and once on the battery. 0 is never.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Times {
    pub off: u64,
    /// Counts from the moment the displays turn off.
    pub lock: Option<u64>,
    pub sleep: u64,
    /// Comes before the displays turn off, or not at all.
    pub saver: u64,
}

impl Times {
    fn of(&self, step: Step) -> Option<u32> {
        let seconds = match step {
            Step::Off => self.off,
            Step::Lock => self.lock.filter(|_| self.off > 0).map_or(0, |lock| self.off + lock),
            Step::Sleep => self.sleep,
            Step::Saver => self.saver,
        };
        (seconds > 0).then_some(seconds as u32)
    }
}

fn timers(times: [Times; 2]) -> Vec<Timer> {
    let mut timers = Vec::new();
    for times in times {
        for step in [Step::Saver, Step::Off, Step::Lock, Step::Sleep] {
            let timer = times.of(step).map(|seconds| Timer { seconds, step });
            timers.extend(timer.filter(|timer| !timers.contains(timer)));
        }
    }
    timers
}

/// Whether it is time now. The plug can go in or out while nobody is here, so a timer that was
/// meant for one also counts for the other when that one's time is over too.
fn is_due(timer: Timer, times: [Times; 2], battery: bool) -> bool {
    times[usize::from(battery)].of(timer.step).is_some_and(|seconds| timer.seconds >= seconds)
}

/// What the timers need from the rest of the bridge.
pub trait Room: Send + Sync {
    /// Somebody else can have their desktop on the displays, while this one is locked behind it.
    fn is_shown(&self) -> bool;
    fn on_battery(&self) -> bool;
    /// An app plays something on the whole screen, and does not tell the compositor.
    fn is_watching(&self) -> bool;
    /// Something plays, also without a window in front.
    fn is_playing(&self) -> bool;
    /// Black on or off.
    fn paint(&self, black: bool);
    /// The screen saver on or off.
    fn save(&self, on: bool);
    fn power(&self, on: bool);
    fn lock(&self);
    fn sleep(&self);
}

#[derive(Default)]
struct State {
    notifier: u32,
    seat: u32,
    timers: BTreeMap<u32, Timer>,
    times: [Times; 2],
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

    /// In seconds, on power and on the battery.
    pub fn set(&self, times: [Times; 2]) -> Answer<Value> {
        if times.iter().any(|times| [times.off, times.lock.unwrap_or(0), times.sleep, times.saver].iter().any(|seconds| *seconds > MOST_MINUTES * 60)) {
            return Err("Unknown request".into());
        }
        let mut state = self.state.lock().unwrap();
        if state.notifier == 0 || state.seat == 0 {
            return Err("The displays cannot turn off automatically here".into());
        }
        for id in std::mem::take(&mut state.timers).into_keys() {
            self.wayland.send(id, 0, &[]);
        }
        state.times = times;
        for timer in timers(times) {
            self.start(&mut state, timer);
        }
        Ok(Value::Null)
    }

    /// The displays are dark or show the screen saver, because nobody is here.
    pub fn is_resting(&self) -> bool {
        let state = self.state.lock().unwrap();
        state.off || state.saves
    }

    /// Something wants to be seen, such as an alarm. Later the displays turn off as usual.
    pub fn wake(&self) {
        let mut state = self.state.lock().unwrap();
        state.signs += 1;
        for (id, timer) in std::mem::take(&mut state.timers) {
            self.wayland.send(id, 0, &[]);
            self.start(&mut state, timer);
        }
        let (was_off, was_saved) = (std::mem::take(&mut state.off), std::mem::take(&mut state.saves));
        drop(state);
        if was_off {
            self.room.power(true);
            self.room.paint(false);
        }
        if was_saved {
            self.room.save(false);
        }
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
        let times = self.state.lock().unwrap().times;
        if !is_due(timer, times, self.room.on_battery()) {
            return;
        }
        // The displays belong to another desktop then. The compositor would be told no, and would not
        // draw again when its own turn comes.
        let is_behind = matches!(timer.step, Step::Off | Step::Saver) && !self.room.is_shown();
        if is_behind || self.room.is_watching() || timer.step == Step::Sleep && self.room.is_playing() {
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
            Step::Sleep if is_quiet(&self.state.lock().unwrap()) => self.room.sleep(),
            Step::Lock | Step::Sleep => {}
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

    const POWER: Times = Times { off: 600, lock: Some(300), sleep: 0, saver: 0 };
    const BATTERY: Times = Times { off: 300, lock: Some(300), sleep: 1800, saver: 0 };

    #[test]
    fn the_lock_follows_the_displays() {
        let times: Vec<_> = timers([POWER, BATTERY]).iter().map(|timer| (timer.seconds, timer.step)).collect();
        assert_eq!(times, [(600, Step::Off), (900, Step::Lock), (300, Step::Off), (600, Step::Lock), (1800, Step::Sleep)]);
        assert_eq!(timers([POWER, POWER]).len(), 2);
        assert!(timers([Times { off: 0, lock: Some(300), sleep: 0, saver: 0 }; 2]).is_empty());
        let saver = Times { saver: 180, ..Times::default() };
        assert_eq!(timers([saver; 2]), [Timer { seconds: 180, step: Step::Saver }]);
    }

    #[test]
    fn the_plug_decides_when_it_is_time() {
        let timer = |seconds, step| Timer { seconds, step };
        assert!(is_due(timer(300, Step::Off), [POWER, BATTERY], true));
        assert!(!is_due(timer(300, Step::Off), [POWER, BATTERY], false));
        // Pulled out after seven minutes: the timer for power still turns the displays off.
        assert!(is_due(timer(600, Step::Off), [POWER, BATTERY], true));
        assert!(!is_due(timer(1800, Step::Sleep), [POWER, BATTERY], false));
    }
}
