//! The password of the person who asks, for the few things that a program should not be able to do alone.
//! The live system has none, so nothing is asked there.

use crate::people::{self, Person, FIRST};
use crate::run::{run_with, Answer};
use std::fs;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const INSTALLED: &str = "/etc/universal-os/installed.json";
/// The program of PAM that compares a password. It is asked directly, as root.
const CHECKER: &str = "/usr/sbin/unix_chkpwd";

/// Wrong ones in a row, and when the last one was.
static WRONG: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));

pub const NOT_YOURS: &str = "Only someone who manages this computer can do that";

fn is_admin(person: &Person) -> bool {
    people::manages(person, &fs::read_to_string("/etc/group").unwrap_or_default())
}

/// Whether this person may change the computer for everybody. In the live system there is only one.
pub fn manages(uid: u32) -> bool {
    uid == FIRST || people::by_number(uid).is_some_and(|person| is_admin(&person))
}

pub fn is_needed() -> bool {
    fs::exists(INSTALLED).unwrap_or(true)
}

pub fn is_locked(uid: u32) -> bool {
    fs::exists(people::locked_file(uid)).unwrap_or(true)
}

/// Guesses are only counted in memory, so the program stays while they count.
pub fn is_guessing() -> bool {
    WRONG.lock().unwrap().1.is_some_and(|last| last.elapsed() < Duration::from_secs(300))
}

/// Seconds to wait after so many wrong ones.
fn wait_after(wrong: u32) -> u64 {
    match wrong {
        0..=2 => 0,
        3..=5 => 10,
        _ => 60,
    }
}

pub fn check(uid: u32, password: &str) -> Answer<()> {
    if !is_needed() {
        return Ok(());
    }
    let person = people::by_number(uid).filter(is_admin).ok_or(NOT_YOURS)?;
    // The page asks for it when it reads this word.
    if password.is_empty() {
        return Err("password".into());
    }
    let mut wrong = WRONG.lock().unwrap();
    let passed = wrong.1.map_or(u64::MAX, |last| last.elapsed().as_secs());
    let wait = wait_after(wrong.0).saturating_sub(passed);
    if wait > 0 {
        return Err(format!("Wait {wait} seconds before you try again"));
    }
    let possible = password.len() <= 128 && !password.contains('\0');
    let input = format!("{password}\0");
    if possible && run_with(CHECKER, &[&person.user, "nonull"], Some(&input), 20).is_ok() {
        *wrong = (0, None);
        return Ok(());
    }
    *wrong = (wrong.0 + 1, Some(Instant::now()));
    Err("The password is not correct".into())
}
