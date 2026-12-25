//! The password of the user, for the few things that a program should not be able to do alone.
//! The live system has none, so nothing is asked there.

use crate::run::{run_with, Answer};
use serde_json::Value;
use std::fs;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const INSTALLED: &str = "/etc/universal-os/installed.json";
const LOCKED: &str = "/run/universal-os/locked";
/// The program of PAM that compares a password. It is asked directly, as root.
const CHECKER: &str = "/usr/sbin/unix_chkpwd";

/// Wrong ones in a row, and when the last one was.
static WRONG: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));

pub fn user() -> Option<String> {
    let facts: Value = serde_json::from_str(&fs::read_to_string(INSTALLED).ok()?).ok()?;
    facts["user"].as_str().filter(|user| !user.is_empty()).map(str::to_owned)
}

pub fn is_needed() -> bool {
    fs::exists(INSTALLED).unwrap_or(true)
}

pub fn is_locked() -> bool {
    fs::exists(LOCKED).unwrap_or(true)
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

pub fn check(password: &str) -> Answer<()> {
    if !is_needed() {
        return Ok(());
    }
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
    let user = user().ok_or("The password cannot be checked")?;
    let possible = password.len() <= 128 && !password.contains('\0');
    let input = format!("{password}\0");
    if possible && run_with(CHECKER, &[&user, "nonull"], Some(&input), 20).is_ok() {
        *wrong = (0, None);
        return Ok(());
    }
    *wrong = (wrong.0 + 1, Some(Instant::now()));
    Err("The password is not right".into())
}
