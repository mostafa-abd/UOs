//! Alarms and timers of Clock also ring while the computer sleeps: the clock on its board wakes it
//! a moment before. The page says when the next one rings. Only the keeper may set that clock, and
//! only at the moment when the computer goes to sleep, so that nothing turns it on after it was
//! turned off. A system that is not installed has no keeper, and Clock says so.

use crate::owner::{is_installed, KEEPER};
use crate::run::Answer;
use crate::socket::ask;
use serde_json::{json, Value};
use std::fs;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Waking takes a while, and the sound has to be there too.
const EARLY: u64 = 12;
/// In seconds since 1970, or 0.
static NEXT: Mutex<u64> = Mutex::new(0);
static IS_SET: AtomicBool = AtomicBool::new(false);
static AWAKE: Mutex<Option<Child>> = Mutex::new(None);

fn can_wake() -> bool {
    is_installed() && fs::exists("/sys/class/rtc/rtc0/wakealarm").unwrap_or(false)
}

/// When the next alarm rings. Says whether this computer can wake for it.
pub fn set(at: u64) -> Answer<Value> {
    *NEXT.lock().unwrap() = at;
    forget();
    Ok(json!({ "wakes": can_wake() }))
}

/// How long the computer may sleep, or nothing when no alarm waits.
fn rest(next: u64, now: u64) -> Option<u64> {
    (next > now).then(|| (next - now).saturating_sub(EARLY).max(5))
}

/// The computer sleeps in a moment.
pub fn before_sleep() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let Some(seconds) = rest(*NEXT.lock().unwrap(), now).filter(|_| can_wake()) else { return };
    match ask(KEEPER, &json!({ "ask": "wake", "seconds": seconds }), |_| ()) {
        Ok(_) => IS_SET.store(true, Ordering::Relaxed),
        Err(reason) => eprintln!("No alarm wakes this computer: {reason}"),
    }
}

/// Takes the time back that was set before the computer slept, if there is one.
pub fn forget() {
    if IS_SET.swap(false, Ordering::Relaxed) {
        let _ = ask(KEEPER, &json!({ "ask": "wake", "seconds": 0 }), |_| ());
    }
}

/// While something rings the computer stays awake, also with a closed lid. Not longer than ten
/// minutes, whatever happens to the page.
pub fn ring(on: bool) {
    let mut awake = AWAKE.lock().unwrap();
    if let Some(mut child) = awake.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    if on {
        let command = ["--what=sleep:handle-lid-switch", "--mode=block", "--who=Clock", "--why=An alarm rings", "sleep", "600"];
        *awake = Command::new("systemd-inhibit").args(command).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_computer_wakes_a_moment_before() {
        assert_eq!(rest(0, 1000), None);
        assert_eq!(rest(1000, 1000), None);
        assert_eq!(rest(1600, 1000), Some(588));
        assert_eq!(rest(1010, 1000), Some(5));
    }
}
