//! Parts that most people never need: printing, older scanners, shared folders and others. They
//! come from Debian when somebody turns them on, and nothing of them runs before that. What may
//! come is the fixed list here. The work is done by a service of its own, so that it goes on when
//! the desktop ends.

use crate::choices::{self, write_whole};
use crate::firewall;
use crate::printers;
use crate::run::{run, words_of, Answer};
use serde_json::{json, Value};
use std::ffi::CString;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

const STATE: &str = "/var/lib/universal-os/extras.json";
const UNIT: &str = "universal-os-extras.service";
/// While this file is there, no package starts a service by itself.
const NO_START: &str = "/usr/sbin/policy-rc.d";
const NO_START_TEXT: &str = "#!/bin/sh\n# Written by universal-os-warden while it adds a part.\nexit 101\n";
const LISTS: &str = "/var/lib/apt/lists";
const HOUR: u64 = 3600;
const SCANNER: &str = "scanner";

struct Extra {
    word: &'static str,
    packages: &'static [&'static str],
    /// What is started while it is on. A socket costs nothing until somebody comes.
    units: &'static [&'static str],
    /// What the packages would start all the time, or what is not needed here.
    never: &'static [&'static str],
    /// So many megabytes to download, and on the disk after that.
    size: (u64, u64),
    /// Whether others in the network reach this computer by it.
    opens: bool,
    /// Whether it is on as soon as it is there.
    begins: bool,
}

const EXTRAS: [Extra; 8] = [
    Extra {
        word: "printing",
        packages: &["cups", "cups-client", "cups-filters", "ipp-usb", "avahi-daemon", "libnss-mdns"],
        units: &["cups.socket", "cups.path", "avahi-daemon.socket"],
        never: &["cups.service", "cups-browsed.service", "avahi-daemon.service"],
        size: (26, 92), opens: false, begins: true,
    },
    Extra {
        word: "old-printers",
        packages: &[
            "printer-driver-gutenprint", "printer-driver-hpcups", "printer-driver-brlaser", "printer-driver-splix", "printer-driver-escpr",
            "printer-driver-foo2zjs", "foomatic-db-compressed-ppds",
        ],
        units: &[], never: &[], size: (40, 120), opens: false, begins: true,
    },
    Extra {
        word: "old-scanners", packages: &["sane-utils", "sane-airscan", "ipp-usb"], units: &["avahi-daemon.socket"],
        never: &["saned.socket", "avahi-daemon.service"], size: (26, 109), opens: false, begins: true,
    },
    Extra {
        // Windows finds this computer by wsdd2, and Mac by avahi.
        word: "folders", packages: &["samba", "wsdd2", "avahi-daemon"], units: &["smbd.service", "wsdd2.service", "avahi-daemon.service"],
        never: &["nmbd.service", "winbind.service", "samba-ad-dc.service"], size: (10, 40), opens: true, begins: false,
    },
    Extra {
        word: "ssh", packages: &["openssh-server"], units: &["ssh.socket"], never: &["ssh.service"], size: (1, 5), opens: true, begins: false,
    },
    Extra { word: "screen", packages: &["wayvnc"], units: &[], never: &[], size: (1, 2), opens: true, begins: false },
    Extra {
        word: "mobile", packages: &["modemmanager", "usb-modeswitch", "mobile-broadband-provider-info"], units: &["ModemManager.service"], never: &[],
        size: (3, 12), opens: false, begins: true,
    },
    Extra {
        // The larger part is the list of what is bad, which comes from its makers after that.
        word: SCANNER, packages: &["clamav", "clamav-freshclam"], units: &[], never: &["clamav-freshclam.service"], size: (120, 160), opens: false, begins: true,
    },
];

fn find(word: &str) -> Answer<&'static Extra> {
    EXTRAS.iter().find(|extra| extra.word == word).ok_or_else(|| "Unknown request".into())
}

pub fn opens(word: &str) -> bool {
    find(word).is_ok_and(|extra| extra.opens)
}

/* ---------- What is known ---------- */

fn is_installed(package: &str) -> bool {
    let info = Path::new("/var/lib/dpkg/info");
    info.join(format!("{package}.list")).exists() || info.join(format!("{package}:amd64.list")).exists()
}

fn is_there(extra: &Extra) -> bool {
    extra.packages.iter().all(|package| is_installed(package))
}

fn is_running() -> bool {
    let state = run("systemctl", &["show", "--property=ActiveState", "--value", UNIT], 10).unwrap_or_default();
    ["activating", "active", "deactivating"].contains(&state.trim())
}

fn read_state() -> Value {
    fs::read_to_string(STATE).ok().and_then(|text| serde_json::from_str(&text).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn note(changes: Value) {
    let mut state = read_state();
    for (key, value) in changes.as_object().into_iter().flatten() {
        state[key] = value.clone();
    }
    if let Err(error) = write_whole(STATE, &state.to_string()) {
        eprintln!("The state of the parts was not saved: {error}");
    }
}

/// Others can only find a shared printer while these two run all the time.
fn for_shared_printers(choices: &Value) -> &'static [&'static str] {
    if printers::are_shared(choices) { &["cups.service", "avahi-daemon.service"] } else { &[] }
}

pub fn is_on(choices: &Value, word: &str) -> bool {
    choices["on"].as_array().into_iter().flatten().any(|on| on == word)
}

pub fn state() -> Value {
    let (state, choices, running) = (read_state(), choices::read(), is_running());
    let parts: Vec<Value> = EXTRAS.iter().map(|extra| {
        let there = is_there(extra);
        json!({ "id": extra.word, "there": there, "on": there && is_on(&choices, extra.word), "download": extra.size.0, "disk": extra.size.1 })
    }).collect();
    let work = if running { json!({ "what": state["job"]["what"], "do": state["job"]["do"], "step": state["step"], "percent": state["percent"] }) } else { Value::Null };
    json!({ "parts": parts, "work": work, "error": if running { Value::Null } else { state["error"].clone() } })
}

/* ---------- On and off ---------- */

/// The bus starts avahi by this name, also when it does not run all the time.
fn let_avahi_wake() {
    let (unit, name) = ("/usr/lib/systemd/system/avahi-daemon.service", "/etc/systemd/system/dbus-org.freedesktop.Avahi.service");
    if Path::new(unit).exists() && !Path::new(name).exists() {
        let _ = symlink(unit, name);
    }
}

pub fn turn(word: &str, on: bool) -> Answer<()> {
    let extra = find(word)?;
    if !is_there(extra) {
        return Err("This part is not installed yet".into());
    }
    let choices = choices::read();
    let shared = if word == "printing" && !on { &[] } else { for_shared_printers(&choices) };
    let others = EXTRAS.iter().filter(|other| other.word != word && is_on(&choices, other.word)).flat_map(|other| other.units);
    let others: Vec<&str> = others.chain(shared).copied().collect();
    for unit in extra.never.iter().filter(|unit| !others.contains(unit)) {
        let _ = run("systemctl", &["disable", "--now", unit], 60);
    }
    let_avahi_wake();
    let _ = run("systemctl", &["daemon-reload"], 60);
    let what = if on { "enable" } else { "disable" };
    for unit in extra.units {
        if on || !others.contains(unit) {
            run("systemctl", &[what, "--now", unit], 60)?;
        }
    }
    if word == "printing" {
        for unit in shared {
            run("systemctl", &["enable", "--now", unit], 60)?;
        }
    }
    let mut all: Vec<&str> = choices["on"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|other| *other != word).collect();
    if on {
        all.push(word);
    }
    choices::keep("on", if all.is_empty() { Value::Null } else { all.into() })?;
    firewall::settle()
}

/// What has to be started by itself while these parts are on.
fn wanted(choices: &Value, is_there: impl Fn(&Extra) -> bool) -> Vec<&'static str> {
    let on = EXTRAS.iter().filter(|extra| is_on(choices, extra.word) && is_there(extra)).flat_map(|extra| extra.units);
    let shared = if is_on(choices, "printing") { for_shared_printers(choices) } else { &[] };
    let mut units: Vec<&str> = on.chain(shared).copied().collect();
    units.sort_unstable();
    units.dedup();
    units
}

/// Those that are turned off, by the answer of "systemctl is-enabled" with one line for each. One
/// that somebody has masked stays as it is.
fn turned_off<'a>(units: &[&'a str], answer: &str) -> Vec<&'a str> {
    units.iter().zip(answer.lines()).filter(|(_, state)| *state == "disabled").map(|(unit, _)| *unit).collect()
}

/// At each start. The choices go along to an older version of the system, but there a part can still
/// be as it was before it was turned on.
pub fn go_on(choices: &Value) {
    let units = wanted(choices, is_there);
    if units.is_empty() {
        return;
    }
    let off = turned_off(&units, &words_of("systemctl", &[&["is-enabled"], &units[..]].concat(), 20));
    if off.is_empty() {
        return;
    }
    let_avahi_wake();
    // This is itself a part of the start, so it does not wait for the others.
    if let Err(reason) = run("systemctl", &[&["enable", "--now", "--no-block"], &off[..]].concat(), 60) {
        eprintln!("A part that is on was not started: {reason}");
    }
}

/* ---------- Adding and removing ---------- */

fn begin(what: &str, word: &str) -> Answer<()> {
    find(word)?;
    if is_running() {
        return Err("Another part is currently being added. Try again when this is finished".into());
    }
    note(json!({ "job": { "do": what, "what": word }, "step": "look", "percent": 0, "error": null }));
    run("systemctl", &["start", "--no-block", UNIT], 20).map(drop)
}

pub fn add(word: &str) -> Answer<()> {
    // Adding the scanner again gets the newest lists.
    if is_there(find(word)?) && word != SCANNER {
        return turn(word, true);
    }
    begin("add", word)
}

pub fn remove(word: &str) -> Answer<()> {
    if is_there(find(word)?) {
        turn(word, false)?;
        if word == "printing" {
            choices::keep(printers::SHARED, Value::Null)?;
        }
    }
    begin("remove", word)
}

/// Reads "dlstatus:3:41.5:Retrieving file" and "pmstatus:cups:12.0:Preparing cups".
fn progress(line: &str) -> Option<(&'static str, u64)> {
    let mut parts = line.splitn(4, ':');
    let step = match parts.next()? {
        "dlstatus" => "download",
        "pmstatus" => "install",
        _ => return None,
    };
    let percent: f64 = parts.nth(1)?.parse().ok()?;
    Some((step, percent.clamp(0.0, 100.0) as u64))
}

fn apt(args: &[&str]) -> Answer<()> {
    let mut child = Command::new("apt-get")
        .args([
            "--yes", "-o", "APT::Status-Fd=1", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold", "-o", "DPkg::Lock::Timeout=300",
            "-o", "APT::Get::List-Cleanup=0",
        ])
        .args(args)
        .env("DEBIAN_FRONTEND", "noninteractive")
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("apt did not start: {error}"))?;
    let errors = child.stderr.take().map(|errors| std::thread::spawn(move || BufReader::new(errors).lines().map_while(Result::ok).filter(|line| line.starts_with("E:")).last()));
    let mut told = ("", 0);
    for line in child.stdout.take().into_iter().flat_map(|output| BufReader::new(output).lines().map_while(Result::ok)) {
        if let Some((step, percent)) = progress(&line) {
            if step != told.0 || percent >= told.1 + 3 {
                note(json!({ "step": step, "percent": percent }));
                told = (step, percent);
            }
        }
    }
    let is_good = child.wait().is_ok_and(|status| status.success());
    let reason = errors.and_then(|errors| errors.join().ok().flatten()).unwrap_or_default();
    if is_good { Ok(()) } else { Err(reason.trim_start_matches("E:").trim().to_owned()) }
}

/// The lists of Debian change every few hours, and an old list names packages that are gone.
fn has_fresh_lists() -> bool {
    let entries = fs::read_dir(LISTS).into_iter().flatten().flatten();
    let lists = entries.filter(|entry| entry.file_name().to_string_lossy().ends_with("_Packages"));
    let ages: Vec<Duration> = lists.filter_map(|entry| SystemTime::now().duration_since(entry.metadata().ok()?.modified().ok()?).ok()).collect();
    // The time of a list is the one of the server, so the folder counts too.
    let looked = fs::metadata(LISTS).and_then(|about| about.modified()).ok().and_then(|time| SystemTime::now().duration_since(time).ok());
    !ages.is_empty() && looked.is_some_and(|age| age < Duration::from_secs(12 * HOUR))
}

fn free() -> u64 {
    let path = CString::new("/var").unwrap_or_default();
    let mut about = unsafe { std::mem::zeroed::<libc::statvfs>() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut about) } == 0 { (about.f_bavail * about.f_frsize) >> 20 } else { 0 }
}

/// The updates and the drivers change the same system, so one waits for the other.
fn alone() -> Option<fs::File> {
    let file = fs::File::create("/run/universal-os-changes.lock").ok()?;
    unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&file), libc::LOCK_EX) };
    Some(file)
}

fn fetch(extra: &Extra) -> Answer<()> {
    if free() < extra.size.0 + extra.size.1 + 200 {
        return Err("There is not enough free space".into());
    }
    let install = [&["--no-install-recommends", "install", "--"], extra.packages].concat();
    let offline = |reason: String| {
        let is_offline = ["resolv", "connect", "Unable to locate", "no installation candidate", "fetch"].iter().any(|word| reason.contains(word));
        if is_offline { "It could not be downloaded. Is there an internet connection?".to_owned() } else { format!("It could not be added ({reason})") }
    };
    if !has_fresh_lists() {
        let _ = apt(&["update"]);
    }
    let _ = run("dpkg", &["--configure", "-a"], HOUR);
    if apt(&install).is_err() {
        // The server has newer packages than the list says.
        let _ = apt(&["update"]);
        apt(&install).map_err(offline)?;
    }
    let _ = run("apt-get", &["clean"], 60);
    if extra.word == SCANNER {
        note(json!({ "step": "lists", "percent": 0 }));
        run("freshclam", &["--quiet"], HOUR).map_err(|_| "The lists of malicious files could not be downloaded. Is there an internet connection?")?;
    }
    Ok(())
}

/// Takes away the packages, and those that came only because of them.
fn take_away(extra: &Extra) -> Answer<()> {
    let others: Vec<&str> = EXTRAS.iter().filter(|other| other.word != extra.word && is_there(other)).flat_map(|other| other.packages).copied().collect();
    let names: Vec<&str> = extra.packages.iter().filter(|name| !others.contains(name) && is_installed(name)).copied().collect();
    let before = left_over()?;
    if !names.is_empty() {
        apt(&[&["remove", "--"], &names[..]].concat())?;
    }
    let mut after = left_over()?;
    after.retain(|name| !before.contains(name));
    if after.is_empty() {
        return Ok(());
    }
    apt(&[&["remove", "--"], &after.iter().map(String::as_str).collect::<Vec<_>>()[..]].concat())
}

/// Packages that nothing needs any more.
fn left_over() -> Answer<Vec<String>> {
    let text = run("apt-get", &["--simulate", "autoremove"], 120)?;
    Ok(text.lines().filter_map(|line| line.strip_prefix("Remv ")?.split(' ').next().map(str::to_owned)).collect())
}

/// Also after a power cut in the middle of the work, when nobody else would take it away.
pub fn let_services_start() {
    if fs::read_to_string(NO_START).is_ok_and(|text| text == NO_START_TEXT) {
        let _ = fs::remove_file(NO_START);
    }
}

/// Runs as the service. What went wrong is written down for the page.
pub fn work() -> bool {
    let job = read_state()["job"].clone();
    let Ok(extra) = find(job["what"].as_str().unwrap_or_default()) else { return false };
    let _alone = alone();
    // From here on, turning off the computer waits until this is done.
    unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    if !Path::new(NO_START).exists() {
        let _ = fs::write(NO_START, NO_START_TEXT).and_then(|()| fs::set_permissions(NO_START, fs::Permissions::from_mode(0o755)));
    }
    let result = if job["do"] == "remove" { take_away(extra) } else { fetch(extra) };
    let_services_start();
    let result = result.and_then(|()| match job["do"] == "remove" {
        true => Ok(()),
        false => turn(extra.word, extra.begins),
    });
    note(json!({ "step": null, "percent": null, "error": result.as_ref().err() }));
    result.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_read() {
        assert_eq!(progress("dlstatus:3:41.5123:Retrieving file 3 of 9"), Some(("download", 41)));
        assert_eq!(progress("pmstatus:libc6:amd64:12.5:x"), None);
        assert_eq!(progress("pmstatus:cups:12.5:Preparing cups (amd64)"), Some(("install", 12)));
        assert_eq!(progress("Reading package lists..."), None);
    }

    #[test]
    fn a_part_that_is_on_has_its_services() {
        let choices = json!({ "on": ["printing", "ssh", "folders", "x"], "printers": true });
        let units = wanted(&choices, |extra| extra.word != "folders");
        assert_eq!(units, ["avahi-daemon.service", "avahi-daemon.socket", "cups.path", "cups.service", "cups.socket", "ssh.socket"]);
        assert_eq!(turned_off(&units, "enabled\ndisabled\nmasked\nstatic\nenabled\ndisabled\n"), ["avahi-daemon.socket", "ssh.socket"]);
        assert!(turned_off(&units, "").is_empty() && wanted(&json!({}), |_| true).is_empty());
        assert_eq!(wanted(&json!({ "on": ["ssh"], "printers": true }), |_| true), ["ssh.socket"]);
    }

    #[test]
    fn only_known_parts() {
        assert!(find("ssh").is_ok() && find("ssh;reboot").is_err() && find("").is_err());
        assert!(opens("folders") && !opens("printing"));
        // Whatever lets others in begins only when the user turns it on.
        assert!(EXTRAS.iter().all(|extra| !extra.opens || !extra.begins));
    }
}
