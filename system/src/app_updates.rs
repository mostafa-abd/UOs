//! New versions of apps, once a day, without anyone asking for them. Apps keep running meanwhile:
//! Flatpak puts the new version beside the old one, and the next start uses it.

use crate::files::home;
use crate::run::{run, Answer};
use crate::{apps, device, owner};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DAY: u64 = 24 * 60 * 60;
/// The start of the computer has enough to do.
const FIRST_LOOK: Duration = Duration::from_secs(5 * 60);
const EACH_LOOK: Duration = Duration::from_secs(20 * 60);
/// After a failure, which is often the network or the server.
const REST: Duration = Duration::from_secs(3 * 60 * 60);
const LEAST_ROOM: u64 = 1_500_000_000;

/// The page says what the user chose. Nothing is loaded before that.
static WANTED: AtomicBool = AtomicBool::new(false);
static PROBLEM: Mutex<Option<String>> = Mutex::new(None);

fn note() -> PathBuf {
    home().join(".local/state/universal-os/apps-updated")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|time| time.as_secs()).unwrap_or_default()
}

fn last() -> Option<u64> {
    fs::read_to_string(note()).ok()?.trim().parse().ok()
}

/// Also remembers an update that the user started, so the day begins anew.
pub fn remember() {
    *PROBLEM.lock().unwrap() = None;
    let note = note();
    let _ = note.parent().map(fs::create_dir_all);
    let _ = fs::write(note, now().to_string());
}

/// A time in the future comes from a clock that was wrong.
fn is_due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|last| last > now || now - last >= DAY)
}

pub fn set(wanted: bool) -> Answer<Value> {
    WANTED.store(wanted, Ordering::Relaxed);
    Ok(Value::Null)
}

pub fn state() -> Value {
    json!({ "last": last(), "problem": *PROBLEM.lock().unwrap() })
}

/// The number at the end of what busctl writes: "u 70".
fn network_says(property: &str) -> Option<u32> {
    let name = "org.freedesktop.NetworkManager";
    let text = run("busctl", &["get-property", name, "/org/freedesktop/NetworkManager", name, property], 5).ok()?;
    text.split_whitespace().last()?.parse().ok()
}

/// 70 is a connection to the internet. Metered is 1 for "yes" and 3 for "probably", as with a phone.
fn good_network(state: Option<u32>, metered: Option<u32>) -> bool {
    state == Some(70) && !matches!(metered, Some(1 | 3))
}

/// Whether the internet costs something by its use. None when there is none.
pub fn network() -> Option<bool> {
    let is_there = network_says("State") == Some(70);
    is_there.then(|| matches!(network_says("Metered"), Some(1 | 3)))
}

fn enough_power(battery: &Value) -> bool {
    battery["state"] != "Discharging" || battery["charge"].as_u64().is_some_and(|charge| charge >= 40)
}

fn good_moment() -> bool {
    good_network(network_says("State"), network_says("Metered"))
        && enough_power(&device::battery())
        && apps::room() >= LEAST_ROOM
}

/// Whoever works at the computer comes first, for the processor and for the disk.
fn update() -> Answer<()> {
    let _work = apps::Work::begin("update")?;
    let args = ["-n", "19", "ionice", "-c", "3", "flatpak", "update", "--user", "--assumeyes", "--noninteractive"];
    run("nice", &args, 3 * 60 * 60).map(drop)
}

/// Runs for as long as the desktop does. A live system keeps its files in the memory, so it is left alone.
pub fn keep_new(tell: impl Fn(Value)) {
    if !owner::is_installed() {
        return;
    }
    let mut failed: Option<Instant> = None;
    sleep(FIRST_LOOK);
    loop {
        let rested = failed.is_none_or(|time| time.elapsed() >= REST);
        let has_apps = || apps::list().is_ok_and(|list| list.as_array().is_some_and(|list| !list.is_empty()));
        if WANTED.load(Ordering::Relaxed) && rested && is_due(last(), now()) && has_apps() && good_moment() {
            failed = match update() {
                Ok(()) => {
                    remember();
                    None
                }
                Err(reason) => {
                    eprintln!("The apps were not updated: {reason}");
                    *PROBLEM.lock().unwrap() = Some(apps::plain_reason(&reason));
                    Some(Instant::now())
                }
            };
            tell(state());
        }
        sleep(EACH_LOOK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn once_a_day_is_enough() {
        assert!(is_due(None, 5));
        assert!(!is_due(Some(1_000), 1_000 + DAY - 1));
        assert!(is_due(Some(1_000), 1_000 + DAY));
        assert!(is_due(Some(9_000), 1_000), "the clock was wrong");
    }

    #[test]
    fn a_connection_that_costs_money_is_left_alone() {
        assert!(good_network(Some(70), Some(4)));
        assert!(good_network(Some(70), Some(0)));
        assert!(!good_network(Some(70), Some(1)));
        assert!(!good_network(Some(70), Some(3)));
        assert!(!good_network(Some(50), Some(4)));
        assert!(!good_network(None, None));
    }

    #[test]
    fn a_nearly_empty_battery_is_spared() {
        assert!(enough_power(&Value::Null));
        assert!(enough_power(&json!({ "charge": 10, "state": "Charging" })));
        assert!(enough_power(&json!({ "charge": 80, "state": "Discharging" })));
        assert!(!enough_power(&json!({ "charge": 39, "state": "Discharging" })));
        assert!(!enough_power(&json!({ "charge": null, "state": "Discharging" })));
    }
}
