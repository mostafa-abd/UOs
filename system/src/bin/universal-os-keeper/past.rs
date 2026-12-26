//! Earlier versions of everybody's files. Once an hour btrfs keeps a read-only picture of the home
//! folders. That takes a moment, and only what changes afterwards needs room:
//!
//! /home/.versions/<seconds since 1970>/<user>/…
//!
//! Whoever may read a file may read its earlier versions, and nobody can change them. The bridge
//! shows them (system/src/past.rs). The folder is part of the home folders, so an update and
//! going back to an older system leave it alone.

use crate::people::Person;
use crate::run::{run, Answer};
use crate::{account, safe, update};
use serde_json::{json, Value};
use std::ffi::CString;
use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FOLDER: &str = "/home/.versions";
const SETTINGS: &str = "settings.json";
const DAY: u64 = 24 * 60 * 60;
/// So many days keep their last version.
const DAYS: usize = 30;
const GB: u64 = 1_000_000_000;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// Only the installer of this system makes the home folders a subvolume of their own.
fn is_possible() -> bool {
    update::mount_fact("/home", "FSROOT").is_ok_and(|root| root == "/@home")
}

fn is_on() -> bool {
    let text = fs::read_to_string(Path::new(FOLDER).join(SETTINGS)).unwrap_or_default();
    serde_json::from_str::<Value>(&text).map_or(true, |settings| settings["on"] != false)
}

/// When the versions were kept, the oldest first.
fn times() -> Vec<u64> {
    let mut all: Vec<u64> =
        fs::read_dir(FOLDER).into_iter().flatten().flatten().filter_map(|entry| entry.file_name().to_str()?.parse().ok()).collect();
    all.sort_unstable();
    all
}

fn place(time: u64) -> PathBuf {
    Path::new(FOLDER).join(time.to_string())
}

/// Every version of the last day stays, then the last one of each of thirty days. The days with a
/// version are counted, not their age: a clock that is wrong once, or a computer that was off for
/// some weeks, must not take all of them away.
fn too_many(times: &[u64], now: u64) -> Vec<u64> {
    let mut days = Vec::new();
    let mut gone = Vec::new();
    for &time in times.iter().rev().filter(|&&time| time + DAY < now) {
        if days.last() == Some(&(time / DAY)) || days.len() == DAYS {
            gone.push(time);
        } else {
            days.push(time / DAY);
        }
    }
    gone
}

/// Free bytes for people, and the size of the disk.
fn room() -> (u64, u64) {
    let path = CString::new("/home").unwrap();
    let mut about = unsafe { std::mem::zeroed::<libc::statvfs>() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut about) } != 0 {
        return (0, 0);
    }
    (about.f_bavail * about.f_frsize, about.f_blocks * about.f_frsize)
}

/// So much has to stay free. New files are worth more than old versions of them.
fn least(size: u64) -> u64 {
    (size / 10).min(10 * GB)
}

/// Shows all home folders in /run/homes without what is mounted in them, or takes that view away.
/// The rights are the same there. While a backup still reads it, it stays.
pub fn show_homes(on: bool) -> Answer<()> {
    run("systemctl", &[if on { "start" } else { "stop" }, "run-homes.mount"], 30).map(drop)
}

fn forget(time: u64) -> Answer<()> {
    run("btrfs", &["subvolume", "delete", &place(time).to_string_lossy()], 300).map(drop)
}

/// The oldest ones go until there is enough room. Those of today only when it is really tight.
fn make_room() {
    let (mut free, size) = room();
    for time in times() {
        let enough = if time + DAY < now() { least(size) } else { least(size) / 4 };
        if free >= enough || forget(time).is_err() {
            continue;
        }
        // The room is there a while after the deletion.
        let _ = run("btrfs", &["subvolume", "sync", "/home"], 300);
        free = room().0;
    }
}

/// Keeps a version of now, and thins out the others.
pub fn keep() -> Answer<()> {
    if !is_possible() {
        return Err("This system was not installed by Universal OS, so earlier versions cannot be kept".into());
    }
    if !Path::new(FOLDER).exists() {
        DirBuilder::new().mode(0o755).create(FOLDER).map_err(|error| error.to_string())?;
    }
    make_room();
    let (free, size) = room();
    if free < least(size) / 4 {
        return Err("There is not enough space on the disk".into());
    }
    let new = place(now());
    if !new.exists() {
        run("btrfs", &["subvolume", "snapshot", "-r", "/home", &new.to_string_lossy()], 120)?;
    }
    for time in too_many(&times(), now()) {
        if let Err(reason) = forget(time) {
            eprintln!("An earlier version was not deleted: {reason}");
        }
    }
    Ok(())
}

/// The work of the service, once an hour.
pub fn run_keep() -> bool {
    if !is_possible() || !is_on() {
        return true;
    }
    keep().map_err(|reason| eprintln!("No version of the files was kept: {reason}")).is_ok()
}

pub fn state() -> Value {
    json!({ "possible": is_possible(), "on": is_on(), "times": times() })
}

pub fn set(on: bool) -> Answer<()> {
    if !Path::new(FOLDER).exists() {
        DirBuilder::new().mode(0o755).create(FOLDER).map_err(|error| error.to_string())?;
    }
    safe::write(&Path::new(FOLDER).join(SETTINGS), json!({ "on": on }).to_string().as_bytes(), 0o644).map_err(|error| error.to_string())
}

/// Deletes all of them. A program that wants to harm somebody would do that first, so it needs the
/// password.
pub fn forget_all(asker: &Person, password: &str) -> Answer<()> {
    account::verify(asker, password)?;
    forget_all_now()
}

pub fn forget_all_now() -> Answer<()> {
    times().into_iter().try_for_each(forget)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_of_hours_and_a_month_of_days_stay() {
        let now = 1000 * DAY + 12 * 3600;
        // One version each hour for forty days.
        let all: Vec<u64> = (0..40 * 24).rev().map(|hour| now - hour * 3600).collect();
        let gone = too_many(&all, now);
        let left: Vec<u64> = all.iter().copied().filter(|time| !gone.contains(time)).collect();
        assert_eq!(left.iter().filter(|&&time| time + DAY >= now).count(), 25);
        let days: Vec<u64> = left.iter().filter(|&&time| time + DAY < now).map(|time| time / DAY).collect();
        assert_eq!((days.first(), days.last()), (Some(&970), Some(&999)));
        assert!(days.windows(2).all(|pair| pair[0] + 1 == pair[1]), "{days:?}");
        // The same again changes nothing, and an hour later only little.
        assert!(too_many(&left, now).is_empty());
        assert!(too_many(&left, now + 3600).len() <= 2);
        assert!(too_many(&[], now).is_empty());
    }

    #[test]
    fn the_last_version_of_a_day_stays() {
        let day = 100 * DAY;
        assert_eq!(too_many(&[day + 1, day + 2, day + 3], day + 5 * DAY), [day + 2, day + 1]);
    }

    #[test]
    fn a_clock_that_is_wrong_once_takes_no_day_away() {
        let now = 1000 * DAY + 12 * 3600;
        let all: Vec<u64> = (0..20).rev().map(|day| now - day * DAY).collect();
        for later in [60 * DAY, 4000 * DAY] {
            assert!(too_many(&all, now + later).is_empty());
        }
    }

    #[test]
    fn enough_room_is_a_tenth_but_not_more_than_needed() {
        assert_eq!((least(50 * GB), least(2000 * GB)), (5 * GB, 10 * GB));
    }
}
