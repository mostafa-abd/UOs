//! The password of the user: checking it, slowing down guesses, and changing it for the desktop
//! and for the encrypted disk together. The recovery key takes its place when it is forgotten.
//! Both only go through stdin of other programs, or through a file in memory that has no name.

use crate::people::{Person, FIRST};
use crate::pin::{self, Pins};
use crate::{luks, secrets, sessions};
use crate::recovery_key::{looks_like_one, Key};
use crate::run::{run, run_with, Answer};
use crate::Facts;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The program of PAM that compares a password. It is asked directly, as root.
const CHECKER: &str = "/usr/sbin/unix_chkpwd";
/// Left by usr/lib/universal-os/unlock when the disk was opened with the recovery key.
const STARTED_WITH_KEY: &str = "/run/universal-os/started-with-key";
const SHORTEST: usize = 8;
/// After this long without another one, wrong guesses are forgotten.
const REMEMBERED: Duration = Duration::from_secs(600);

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
    fn is_new(&self, now: Instant) -> bool {
        self.last.is_none_or(|last| now.saturating_duration_since(last) >= REMEMBERED)
    }

    fn wait(&self, now: Instant) -> u64 {
        let Some(last) = self.last else { return 0 };
        let passed = now.saturating_duration_since(last).as_secs_f64();
        (wait_after(self.failures) as f64 - passed).max(0.0).ceil() as u64
    }

    fn count(&mut self, right: bool, now: Instant) {
        *self = if right { Self::default() } else { Self { failures: self.failures + 1, last: Some(now) } };
    }
}

/// What somebody tries to open.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Gate {
    /// The account with this name, by its password, its PIN or the recovery key.
    Account(String),
    /// More time for this person, which each parent can give.
    MoreTime(String),
    /// Keys of saved passwords.
    Stores,
}

/// What an answer was worth.
#[derive(Clone, Copy, PartialEq)]
enum Worth {
    Wrong,
    /// It opens, but whoever tries can have chosen it, so it takes no wrong answer away.
    Own,
    Right,
}

impl From<bool> for Worth {
    fn from(is_right: bool) -> Self {
        if is_right { Self::Right } else { Self::Wrong }
    }
}

/// Wrong guesses count for the one who tries and for what they try. So nobody takes away the wait of
/// somebody else, with a right answer to another question, and nobody makes others wait.
type Gates = BTreeMap<(u32, Gate), Arc<Mutex<Guesses>>>;
static GATES: Mutex<Gates> = Mutex::new(BTreeMap::new());

fn guesses_of(asker: u32, gate: Gate) -> Arc<Mutex<Guesses>> {
    let mut gates = GATES.lock().unwrap();
    // One that is in use is locked, or somebody else has it in their hands.
    let now = Instant::now();
    gates.retain(|_, one| Arc::strong_count(one) > 1 || one.try_lock().is_ok_and(|one| !one.is_new(now)));
    gates.entry((asker, gate)).or_default().clone()
}

/// The guesses are only known in memory, so the keeper stays while they count.
pub fn is_guessing() -> bool {
    let now = Instant::now();
    GATES.lock().unwrap().values().any(|one| one.try_lock().map_or(true, |one| !one.is_new(now)))
}

/// How long this person waits before they can try their own password again.
pub fn wait(person: &Person) -> u64 {
    guesses_of(person.uid, Gate::Account(person.user.clone())).lock().unwrap().wait(Instant::now())
}

/// Held during the whole check, so many guesses at the same time wait for each other.
fn guess<W: Into<Worth>>(asker: u32, gate: Gate, what: &str, look: impl FnOnce() -> W) -> Answer<()> {
    let known = guesses_of(asker, gate);
    let mut guesses = known.lock().unwrap();
    let now = Instant::now();
    if guesses.is_new(now) {
        *guesses = Guesses::default();
    }
    let wait = guesses.wait(now);
    if wait > 0 {
        return Err(format!("Wait {wait} seconds before you try again"));
    }
    let worth = look().into();
    if worth != Worth::Own {
        guesses.count(worth == Worth::Right, Instant::now());
    }
    if worth != Worth::Wrong {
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

/// The own password of somebody.
pub fn verify(person: &Person, password: &str) -> Answer<()> {
    verify_other(person.uid, &person.user, password)
}

/// The password of `user`, which somebody else can have typed: the number `asker` is the one of the
/// desktop that it was typed in.
pub fn verify_other(asker: u32, user: &str, password: &str) -> Answer<()> {
    guess(asker, Gate::Account(user.into()), "password", || is_password(user, password))
}

/// For keys of saved passwords, see secrets.rs. Everybody can make some with a password of their choice.
pub fn guess_store(asker: u32, is_right: impl FnOnce() -> bool) -> Answer<()> {
    guess(asker, Gate::Stores, "password", || if is_right() { Worth::Own } else { Worth::Wrong })
}

/// The place of the first person in this list who has the password. All together are one guess. The
/// first is the one who wants more time, and knows their own password.
pub fn verify_one_of(asker: u32, users: &[&str], password: &str) -> Answer<usize> {
    let mut found = None;
    let gate = Gate::MoreTime(users.first().copied().unwrap_or_default().into());
    guess(asker, gate, "password", || {
        found = users.iter().position(|user| is_password(user, password));
        match found {
            None => Worth::Wrong,
            Some(0) => Worth::Own,
            Some(_) => Worth::Right,
        }
    })?;
    Ok(found.unwrap_or_default())
}

/// A PIN lets somebody in, and says nothing about the password. If it took the wait away, whoever has
/// seen the PIN could try passwords without an end.
fn worth(is_pin: bool, is_password: impl FnOnce() -> bool) -> Worth {
    match is_pin {
        true => Worth::Own,
        false if is_password() => Worth::Right,
        false => Worth::Wrong,
    }
}

/// For the locked screen, and before saved passwords are shown: a PIN opens nothing else, and not the first time after a start. Others
/// who may open the disk could restart the computer again and again, and guess a little each time.
pub fn verify_or_pin(asker: u32, person: &Person, password: &str) -> Answer<()> {
    let (pins, user, gate) = (Pins::here(), &person.user, Gate::Account(person.user.clone()));
    let waits = guesses_of(asker, gate.clone()).lock().unwrap().wait(Instant::now()) > 0;
    let was_used = sessions::was_used(person.uid);
    let look = || worth(was_used && pins.opens(user, password), || is_password(user, password));
    guess(asker, gate, "password", look).map_err(|reason| {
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

/// An update keeps a version of the system just now, and that would hold the old password.
pub fn no_update() -> Answer<()> {
    if crate::update::is_running() { Err("An update is running. Change the password when it is finished".into()) } else { Ok(()) }
}

fn disk_of(facts: &Facts) -> Option<String> {
    facts.luks.as_ref().map(|uuid| format!("/dev/disk/by-uuid/{uuid}"))
}

/// Sets the new password for the user, for the disk and for older versions in the start menu.
/// `secret` opens the disk now.
fn set(facts: &Facts, secret: &str, new: &str) -> Answer<()> {
    no_update()?;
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
    verify_other(FIRST, &facts.user, old)?;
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
    verify_other(FIRST, &facts.user, password)?;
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
    guess(FIRST, Gate::Account(facts.user.clone()), "recovery key", || luks::opens_with_key(&disk, &key).unwrap_or(false))?;
    check_new("", new)?;
    set(facts, key.passphrase(), new)?;
    sessions::open(FIRST)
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

    fn wrong(asker: u32, gate: &Gate, times: u32) -> Answer<()> {
        (0..times).map(|_| guess(asker, gate.clone(), "password", || false)).last().unwrap()
    }

    #[test]
    fn nobody_takes_away_or_makes_the_wait_of_somebody_else() {
        // The numbers belong to this test alone, because all tests share the guesses.
        let (child, mona) = (2001, 2000);
        let account = |user: &str| Gate::Account(user.into());
        assert!(wrong(child, &account("mona-t"), 4).unwrap_err().starts_with("Wait "));
        // The own password, more time, or keys that somebody made for this: the wait is still there.
        for gate in [account("child-t"), Gate::MoreTime("child-t".into()), Gate::Stores] {
            assert_eq!(guess(child, gate, "password", || true), Ok(()));
            assert!(guess(child, account("mona-t"), "password", || -> bool { panic!("it is not even looked at") }).is_err());
        }
        // And mona opens her own desktop at once.
        assert_eq!(guess(mona, account("mona-t"), "password", || true), Ok(()));
        assert!(guess(child, account("mona-t"), "password", || true).is_err());
        assert!(is_guessing());
    }

    #[test]
    fn a_right_answer_ends_the_own_wait_but_not_for_stores() {
        let gate = Gate::Account("right-t".into());
        let _ = wrong(2002, &gate, 2);
        guess(2002, gate.clone(), "password", || true).unwrap();
        assert!(wrong(2002, &gate, 3).unwrap_err().contains("not correct"), "it begins anew");
        assert!(guess(2002, gate, "password", || true).is_err());

        for _ in 0..3 {
            let _ = guess_store(2002, || true);
            assert!(guess_store(2002, || false).unwrap_err().contains("not correct"));
        }
        assert!(guess_store(2002, || true).unwrap_err().starts_with("Wait "));

        // A child cannot try passwords of parents, with the own one in between.
        let more = || Gate::MoreTime("child-w".into());
        for _ in 0..3 {
            assert!(guess(2004, more(), "password", || Worth::Wrong).unwrap_err().contains("not correct"));
            let _ = guess(2004, more(), "password", || Worth::Own);
        }
        assert!(guess(2004, more(), "password", || Worth::Right).unwrap_err().starts_with("Wait "));
    }

    #[test]
    fn guesses_are_forgotten_after_a_while() {
        let start = Instant::now();
        let mut guesses = Guesses::default();
        assert!(guesses.is_new(start));
        guesses.count(false, start);
        assert!(!guesses.is_new(start + REMEMBERED - Duration::from_secs(1)) && guesses.is_new(start + REMEMBERED));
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

    #[test]
    fn a_pin_does_not_take_the_wait_for_the_password_away() {
        let (gate, mut asked) = (Gate::Account("pin-t".into()), 0);
        for _ in 0..20 {
            for _ in 0..2 {
                let _ = guess(2010, gate.clone(), "password", || worth(false, || { asked += 1; false }));
            }
            let _ = guess(2010, gate.clone(), "password", || worth(true, || unreachable!()));
        }
        assert!(asked < 10, "{asked} passwords were compared without any wait");
        assert!(worth(false, || true) == Worth::Right && worth(true, || false) == Worth::Own);
    }
}
