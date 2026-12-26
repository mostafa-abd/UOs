//! The password of the user: checking it, slowing down guesses, and changing it for the desktop
//! and for the encrypted disk together. The recovery key takes its place when it is forgotten.
//! Both only go through stdin of other programs, or through a file in memory that has no name.

use crate::people::Person;
use crate::pin::{self, Pins};
use crate::{luks, secrets, sessions};
use crate::recovery_key::{looks_like_one, Key};
use crate::run::{run, run_with, Answer};
use crate::Facts;
use serde_json::{json, Value};
use std::fs;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The program of PAM that compares a password. It is asked directly, as root.
const CHECKER: &str = "/usr/sbin/unix_chkpwd";
/// Left by usr/lib/universal-os/unlock when the disk was opened with the recovery key.
const STARTED_WITH_KEY: &str = "/run/universal-os/started-with-key";
const SHORTEST: usize = 8;

/* ---------- Guesses ---------- */

/// Seconds to wait after this many wrong passwords or recovery keys in a row.
fn wait_after(failures: u32) -> u64 {
    match failures {
        0..=2 => 0,
        3 => 5,
        4 => 15,
        5 => 30,
        _ => 60,
    }
}

#[derive(Default)]
struct Guesses {
    failures: u32,
    last: Option<Instant>,
}

impl Guesses {
    fn wait(&self, now: Instant) -> u64 {
        let Some(last) = self.last else { return 0 };
        let passed = now.saturating_duration_since(last).as_secs_f64();
        (wait_after(self.failures) as f64 - passed).max(0.0).ceil() as u64
    }

    fn count(&mut self, right: bool, now: Instant) {
        *self = if right { Self::default() } else { Self { failures: self.failures + 1, last: Some(now) } };
    }
}

static GUESSES: Mutex<Guesses> = Mutex::new(Guesses { failures: 0, last: None });

/// The guesses are only known in memory, so the keeper stays while they count.
pub fn is_guessing() -> bool {
    let guesses = GUESSES.lock().unwrap();
    guesses.last.is_some_and(|last| last.elapsed() < Duration::from_secs(600))
}

pub fn wait() -> u64 {
    GUESSES.lock().unwrap().wait(Instant::now())
}

/// Held during the whole check, so many guesses at the same time wait for each other.
pub fn guess(what: &str, is_right: impl FnOnce() -> bool) -> Answer<()> {
    let mut guesses = GUESSES.lock().unwrap();
    let wait = guesses.wait(Instant::now());
    if wait > 0 {
        return Err(format!("Wait {wait} seconds before you try again"));
    }
    let right = is_right();
    guesses.count(right, Instant::now());
    if right {
        return Ok(());
    }
    eprintln!("A wrong {what} was tried ({} in a row)", guesses.failures);
    Err(format!("The {what} is not correct"))
}

fn is_password(user: &str, password: &str) -> bool {
    // A zero ends the password for the program, so there can be none inside of it.
    let possible = !password.is_empty() && password.len() <= 128 && !password.contains('\0');
    let is_right = possible && run_with(CHECKER, &[user, "nonull"], Some(&format!("{password}\0")), 20).is_ok();
    if is_right {
        secrets::seen(user, password);
    }
    is_right
}

pub fn verify(user: &str, password: &str) -> Answer<()> {
    guess("password", || is_password(user, password))
}

/// The place of the first person in this list who has the password. All together are one guess.
pub fn verify_one_of(users: &[&str], password: &str) -> Answer<usize> {
    let mut found = None;
    guess("password", || {
        found = users.iter().position(|user| is_password(user, password));
        found.is_some()
    })?;
    Ok(found.unwrap_or_default())
}

/// For the locked screen, and before saved passwords are shown: a PIN opens nothing else, and not the first time after a start. Others
/// who may open the disk could restart the computer again and again, and guess a little each time.
pub fn verify_or_pin(person: &Person, password: &str) -> Answer<()> {
    let (pins, user) = (Pins::here(), &person.user);
    let (waits, was_used) = (wait() > 0, sessions::was_used(person.uid));
    guess("password", || was_used && pins.opens(user, password) || is_password(user, password)).map_err(|reason| {
        if waits || !pins.is_set(user) {
            reason
        } else if !was_used && pin::looks_like_one(password) {
            "The PIN can be used after the password was typed once".into()
        } else if pins.is_tired(user) {
            "The PIN is no longer accepted. Type your password".into()
        } else {
            reason
        }
    })?;
    pins.forgive(user);
    Ok(())
}

/* ---------- A new password ---------- */

pub fn check_new(old: &str, new: &str) -> Answer<()> {
    if new.len() < SHORTEST {
        return Err(format!("The new password needs at least {SHORTEST} characters"));
    }
    // The question at the start of the computer knows no other letters.
    if new.len() > 128 || !new.bytes().all(|letter| (b' '..=b'~').contains(&letter)) {
        return Err("The new password can contain English letters, numbers and symbols, up to 128".into());
    }
    if looks_like_one(new) {
        return Err("The new password looks like a recovery key. Choose another one".into());
    }
    if new == old {
        return Err("The new password is the same as the old one".into());
    }
    Ok(())
}

fn disk_of(facts: &Facts) -> Option<String> {
    facts.luks.as_ref().map(|uuid| format!("/dev/disk/by-uuid/{uuid}"))
}

/// Sets the new password for the user, for the disk and for older versions in the start menu.
/// `secret` opens the disk now.
fn set(facts: &Facts, secret: &str, new: &str) -> Answer<()> {
    // It keeps a version of the system just now, and that would hold the old password.
    if crate::update::is_running() {
        return Err("An update is running. Change the password when it is finished".into());
    }
    let for_user = || {
        run_with("chpasswd", &[], Some(&format!("{}:{new}\n", facts.user)), 60)
            .map(drop)
            .map_err(|reason| format!("The password was not changed ({reason})"))
    };
    match disk_of(facts) {
        Some(disk) => luks::change_password(&disk, secret, new, for_user)?,
        None => for_user()?,
    }
    secrets::seen(&facts.user, new);
    let _ = fs::remove_file(STARTED_WITH_KEY);
    eprintln!("The password was changed");
    crate::update::carry_password(&facts.user).map_err(|reason| {
        format!("The password was changed, but older versions in the start menu may still accept the old one ({reason})")
    })
}

pub fn change(facts: &Facts, old: &str, new: &str) -> Answer<()> {
    verify(&facts.user, old)?;
    check_new(old, new)?;
    set(facts, old, new)
}

/* ---------- The recovery key ---------- */

/// What the shell shows: whether there is a key, since when, and whether it opened the disk today.
pub fn recovery(facts: &Facts) -> Value {
    let day = disk_of(facts).and_then(|disk| {
        luks::recovery_day(&disk).unwrap_or_else(|reason| {
            eprintln!("It is not known whether there is a recovery key: {reason}");
            None
        })
    });
    json!({ "made": day, "used": fs::exists(STARTED_WITH_KEY).unwrap_or(false) })
}

const NO_KEY: &str = "The disk is not encrypted, so there is no recovery key";

/// Makes this the recovery key. The shell has shown it before, and the one from before works until
/// here, so nobody is left with a key that was never written down.
pub fn use_key(facts: &Facts, key: &str, password: &str) -> Answer<()> {
    let disk = disk_of(facts).ok_or(NO_KEY)?;
    let key = Key::read(key)?;
    verify(&facts.user, password)?;
    let day = run("date", &["+%F"], 5)?;
    luks::set_recovery_key(&disk, password, &key, day.trim())?;
    eprintln!("There is a new recovery key");
    Ok(())
}

/// For somebody who forgot the password: a new one with the recovery key. It also unlocks the
/// screen, because the same key opens the whole disk.
pub fn recover(facts: &Facts, key: &str, new: &str) -> Answer<()> {
    let disk = disk_of(facts).ok_or(NO_KEY)?;
    // A key with a typing mistake is no guess: everybody can see that it opens nothing.
    let key = Key::read(key)?;
    guess("recovery key", || luks::opens_with_key(&disk, &key).unwrap_or(false))?;
    check_new("", new)?;
    set(facts, key.passphrase(), new)?;
    sessions::open(crate::people::FIRST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_get_slower() {
        let start = Instant::now();
        let mut guesses = Guesses::default();
        let mut waits = Vec::new();
        for _ in 0..8 {
            guesses.count(false, start);
            waits.push(guesses.wait(start));
        }
        assert_eq!(waits, [0, 0, 5, 15, 30, 60, 60, 60]);
        assert_eq!(guesses.wait(start + Duration::from_secs(59)), 1);
        assert_eq!(guesses.wait(start + Duration::from_secs(60)), 0);
        guesses.count(true, start);
        assert_eq!((guesses.failures, guesses.wait(start)), (0, 0));
    }

    #[test]
    fn a_new_password_can_be_typed_at_the_start() {
        assert!(check_new("old password", "new password 1").is_ok());
        for bad in ["", "short", "old password", "كلمة سر جديدة", "with\nnew line"] {
            assert!(check_new("old password", bad).is_err());
        }
    }

    #[test]
    fn a_recovery_key_is_no_password() {
        let key = Key::new().ok().unwrap();
        for text in [key.shown(), key.passphrase().to_owned()] {
            assert!(check_new("old password", &text).is_err());
        }
    }

    #[test]
    fn without_encryption_there_is_no_key() {
        let facts = Facts { user: "mona".into(), name: "Mona".into(), luks: None, efi: Value::Null };
        let key = Key::new().ok().unwrap().shown();
        assert_eq!(use_key(&facts, &key, "password"), Err(NO_KEY.into()));
        assert_eq!(recover(&facts, &key, "new password"), Err(NO_KEY.into()));
        assert_eq!(recovery(&facts)["made"], Value::Null);
    }

    #[test]
    fn a_typing_mistake_in_a_key_is_no_guess() {
        let facts = Facts { user: "mona".into(), name: "Mona".into(), luks: Some("none".into()), efi: Value::Null };
        for text in ["", "password", "BCDEF-BCDEF"] {
            assert!(recover(&facts, text, "new password").unwrap_err().contains("8 groups"));
            assert!(use_key(&facts, text, "password").unwrap_err().contains("8 groups"));
        }
    }
}
