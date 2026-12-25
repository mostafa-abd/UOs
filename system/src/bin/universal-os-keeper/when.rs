//! When an update may start by itself, and what is shown while it runs. Whoever presses "Update
//! Now" decides alone: then only a battery that is nearly empty stops it.

use crate::run::{run, Answer};
use crate::update::{self, now, UNIT};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

const DAY: u64 = 24 * 3600;
/// Nobody can turn off updates for ever by pressing "Pause" once, also not with a wrong clock.
const LONGEST: u64 = 35 * DAY;
/// An answer to "Update Now" counts for so long. The service starts right after it.
const FRESH: u64 = 15 * 60;
/// Below this, an update waits for the charger: when it comes by itself, and when it was asked for.
const LOW: u8 = 40;
const EMPTY: u8 = 15;
/// In memory, because it changes a hundred times.
const PROGRESS: &str = "/run/universal-os-update.progress";

/// Until when updates do not start by themselves. A clock that was wrong cannot make this longer.
pub fn waits(state: &Value, now: u64) -> Option<u64> {
    state["wait"].as_u64().filter(|&until| until > now && until - now <= LONGEST)
}

#[derive(Debug, PartialEq)]
pub enum Plan {
    /// Install everything.
    Go,
    /// Only look what there is, and tell the user.
    Look,
    /// Do nothing, for this reason.
    Hold(&'static str),
}

/// `battery` is None while the computer is connected, or has none.
fn plan(state: &Value, now: u64, battery: Option<u8>, metered: bool) -> Plan {
    let asked = state["asked"].as_u64().is_some_and(|time| time <= now && now - time < FRESH);
    let is_below = |least: u8| battery.is_some_and(|percent| percent < least);
    if asked {
        return if is_below(EMPTY) { Plan::Hold("battery") } else { Plan::Go };
    }
    if waits(state, now).is_some() {
        // "Tonight" and "Later" are said about an update that is known already.
        return Plan::Hold("wait");
    }
    if metered && state["metered"] != true {
        return Plan::Hold("metered");
    }
    if state["automatic"] == false && !was_put_off(state) {
        return Plan::Look;
    }
    if is_below(LOW) { Plan::Hold("battery") } else { Plan::Go }
}

/// The user chose "Tonight" for this one, and the night has come.
fn was_put_off(state: &Value) -> bool {
    state["why"] == "night"
}

pub fn plan_now(state: &Value) -> Plan {
    plan(state, now(), on_battery(), is_metered())
}

/// The charge in percent, if the computer runs from it now.
fn battery(folder: &Path) -> Option<u8> {
    let read = |file: std::path::PathBuf| fs::read_to_string(file).unwrap_or_default().trim().to_owned();
    let all: Vec<_> = fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path()).collect();
    let battery = all.iter().find(|item| read(item.join("type")) == "Battery" && read(item.join("scope")) != "Device")?;
    if read(battery.join("status")) != "Discharging" {
        return None;
    }
    read(battery.join("capacity")).parse().ok()
}

/// The charge in percent, if the computer does not get power from outside.
pub fn on_battery() -> Option<u8> {
    battery(Path::new("/sys/class/power_supply"))
}

fn is_metered() -> bool {
    let text = run("nmcli", &["--terse", "--get-values", "GENERAL.METERED", "device", "show"], 10).unwrap_or_default();
    text.lines().any(|line| line.trim().starts_with("yes"))
}

/* ---------- What the user chooses ---------- */

/// The next two o'clock in the night, here.
fn night() -> Answer<u64> {
    let read = |text: &str| run("date", &["--date", text, "+%s"], 5).and_then(|time| time.trim().parse::<u64>().map_err(|error| error.to_string()));
    let today = read("today 02:00")?;
    if today > now() + 600 { Ok(today) } else { read("tomorrow 02:00") }
}

/// "night", "later" for a day, a number of days, or "" for no waiting at all.
/// Everybody can say "not now". Only who manages the computer can stop updates for days.
pub fn wait_until(choice: &str, is_admin: bool) -> Answer<Value> {
    let (until, why) = match choice {
        "" => (None, None),
        "night" => (Some(night()?), Some("night")),
        "later" => (Some(now() + DAY), Some("later")),
        _ if !is_admin => return Err("Only somebody who manages this computer can do that".into()),
        days => {
            let days: u64 = days.parse().ok().filter(|days| (1..=28).contains(days)).ok_or("Unknown request")?;
            (Some(now() + days * DAY), Some("pause"))
        }
    };
    update::note(json!({ "wait": until, "why": why }));
    if let (Some(until), Some("night")) = (until, why) {
        again_at(&format!("--on-calendar=@{}", until + 60));
    }
    Ok(json!(until))
}

/// The usual timer looks every six hours. This is one more look, and it is lost with a restart,
/// after which the usual one comes soon.
fn again_at(when: &str) {
    let name = "--unit=universal-os-update-again";
    let _ = run("systemctl", &["stop", "universal-os-update-again.timer"], 10);
    if let Err(reason) = run("systemd-run", &["--quiet", "--collect", name, when, "systemctl", "start", "--no-block", UNIT], 20) {
        eprintln!("The update is not tried again before the usual time: {reason}");
    }
}

/// A computer that is seldom connected should not miss the moment.
pub fn try_again_soon() {
    again_at("--on-active=45min");
}

/* ---------- Progress ---------- */

/// While the system is being installed, the installer reads the progress from the output.
pub static ALOUD: AtomicBool = AtomicBool::new(false);

/// "download 45", for the page.
pub fn tell_progress(step: &str, percent: u8) {
    if ALOUD.load(Ordering::Relaxed) {
        println!("{step} {percent}");
    }
    let _ = fs::write(PROGRESS, format!("{step} {percent}"));
}

pub fn progress(step: &Value) -> Option<u8> {
    let text = fs::read_to_string(PROGRESS).ok()?;
    let (name, percent) = text.split_once(' ')?;
    if step == name { percent.parse().ok() } else { None }
}

pub fn forget_progress() {
    let _ = fs::remove_file(PROGRESS);
}

/// "pmstatus:libc6:45.4545:Installing libc6", and the same with "dlstatus" for downloads.
fn percent_of(line: &str) -> Option<u8> {
    let mut parts = line.strip_prefix("pmstatus:").or_else(|| line.strip_prefix("dlstatus:"))?.split(':').skip(1);
    // The names of packages of another architecture have a colon of their own.
    parts.find_map(|part| part.parse::<f32>().ok()).map(|percent| percent.clamp(0.0, 100.0) as u8)
}

/// Runs apt with these arguments, and tells how far it is.
pub fn watch_apt(args: &[&str], step: &str, seconds: u64) -> Answer<()> {
    watch_apt_with(args, step, seconds, &|_| ())
}

/// `tell` hears each new percent too.
pub fn watch_apt_with(args: &[&str], step: &str, seconds: u64, tell: &dyn Fn(u8)) -> Answer<()> {
    let limit = seconds.to_string();
    let mut child = Command::new("timeout")
        .args(["--kill-after=60", &limit])
        .args(args)
        .args(["-o", "APT::Status-Fd=1", "-o", "Dpkg::Use-Pty=0"])
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("apt did not start: {error}"))?;
    let errors = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    });
    let (mut last, mut said) = (None, String::new());
    tell_progress(step, 0);
    if let Some(output) = child.stdout.take() {
        for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line);
            match percent_of(&line) {
                Some(percent) if last != Some(percent) => {
                    last = Some(percent);
                    tell_progress(step, percent);
                    tell(percent);
                }
                Some(_) => {}
                None if !line.trim().is_empty() => said = line.trim().to_owned(),
                None => {}
            }
        }
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    if status.success() {
        return Ok(());
    }
    if status.code() == Some(124) {
        return Err("It took too long".into());
    }
    let errors = errors.and_then(|thread| thread.join().ok()).unwrap_or_default();
    Err(errors.lines().rev().map(str::trim).find(|line| !line.is_empty()).map_or(said, str::to_owned))
}

/* ---------- What waits ---------- */

/// What apt would bring: { "count", "bytes" to download, "version" of Universal OS if it is new }.
pub fn found(simulation: &str, addresses: &str) -> Value {
    let ours = simulation.lines().find_map(|line| line.strip_prefix("Inst universal-os ")?.split_once('(')?.1.split(' ').next());
    json!({ "count": update::count(simulation), "bytes": bytes(addresses), "version": ours })
}

/// Lines like "'http://…/a.deb' a_1_amd64.deb 1234 SHA256:…".
fn bytes(addresses: &str) -> u64 {
    let size = |line: &str| line.strip_prefix('\'')?.split_once("' ")?.1.split(' ').nth(1)?.parse::<u64>().ok();
    addresses.lines().filter_map(size).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_waits_for_the_right_moment() {
        let none = json!({});
        assert_eq!(plan(&none, 1000, None, false), Plan::Go);
        assert_eq!(plan(&none, 1000, Some(80), false), Plan::Go);
        assert_eq!(plan(&none, 1000, Some(39), false), Plan::Hold("battery"));
        assert_eq!(plan(&none, 1000, None, true), Plan::Hold("metered"));
        assert_eq!(plan(&json!({ "metered": true }), 1000, None, true), Plan::Go);
        // Whoever asks gets it, also in a pause.
        let asked = json!({ "asked": 990, "wait": 5000, "automatic": false });
        assert_eq!(plan(&asked, 1000, Some(20), true), Plan::Go);
        assert_eq!(plan(&asked, 1000, Some(9), true), Plan::Hold("battery"));
        assert_eq!(plan(&asked, 990 + FRESH, None, false), Plan::Hold("wait"));
        assert_eq!(plan(&json!({ "wait": 5000, "why": "back" }), 1000, None, false), Plan::Hold("wait"));
        assert_eq!(plan(&json!({ "automatic": false }), 1000, None, false), Plan::Look);
        // "Tonight", when the night has come.
        let night = json!({ "automatic": false, "wait": 900, "why": "night" });
        assert_eq!(plan(&night, 1000, None, false), Plan::Go);
        assert_eq!(plan(&night, 800, None, false), Plan::Hold("wait"));
    }

    #[test]
    fn a_pause_ends() {
        let state = json!({ "wait": 1000 + LONGEST });
        assert_eq!(waits(&state, 1000), Some(1000 + LONGEST));
        assert_eq!(waits(&state, 1000 + LONGEST), None);
        // The clock was in the future when the wait began.
        assert_eq!(waits(&state, 999), None);
        assert_eq!(waits(&json!({ "wait": null }), 1), None);
        for (choice, is_admin) in [("29", true), ("0", true), ("x", true), ("7", false)] {
            assert!(wait_until(choice, is_admin).is_err(), "{choice}");
        }
    }

    #[test]
    fn progress_is_read_from_apt() {
        assert_eq!(percent_of("pmstatus:libc6:45.4545:Installing libc6 (amd64)"), Some(45));
        assert_eq!(percent_of("pmstatus:libc6:i386:99.9:Configuring"), Some(99));
        assert_eq!(percent_of("dlstatus:3:12.5:Retrieving file 3 of 9"), Some(12));
        assert_eq!(percent_of("Setting up libc6 (2.41) ..."), None);
        assert_eq!(percent_of("pmerror:libc6:nothing"), None);
        assert!(watch_apt(&["sh", "-c", "echo pmstatus:a:50:x; echo gone; echo one >&2; echo 'two ' >&2; exit 3"], "test", 5).is_err_and(|reason| reason == "two"));
        assert!(watch_apt(&["true"], "test", 5).is_ok());
    }

    #[test]
    fn what_waits_is_counted() {
        let simulation = "Inst libc6 [1] (2 Debian:13/stable [amd64])\nInst universal-os [0.1.0] (0.2.0 Universal OS:stable [amd64])\nConf libc6 (2 x)\n";
        let addresses = "'http://a/libc6_2_amd64.deb' libc6_2_amd64.deb 1000 SHA256:x\n'http://a/b%3a.deb' b 24 MD5Sum:y\nother\n";
        assert_eq!(found(simulation, addresses), json!({ "count": 2, "bytes": 1024, "version": "0.2.0" }));
        assert_eq!(found("", ""), json!({ "count": 0, "bytes": 0, "version": null }));
    }

    #[test]
    fn only_an_own_battery_counts() {
        let base = std::env::temp_dir().join(format!("uos-power-{}", std::process::id()));
        let put = |name: &str, files: &[(&str, &str)]| {
            fs::create_dir_all(base.join(name)).unwrap();
            files.iter().for_each(|(file, text)| fs::write(base.join(name).join(file), text).unwrap());
        };
        assert_eq!(battery(&base), None);
        put("mouse", &[("type", "Battery\n"), ("scope", "Device\n"), ("status", "Discharging\n"), ("capacity", "3\n")]);
        assert_eq!(battery(&base), None);
        put("BAT0", &[("type", "Battery\n"), ("status", "Discharging\n"), ("capacity", "61\n")]);
        assert_eq!(battery(&base), Some(61));
        put("BAT0", &[("status", "Charging\n")]);
        assert_eq!(battery(&base), None);
        fs::remove_dir_all(base).unwrap();
    }
}
