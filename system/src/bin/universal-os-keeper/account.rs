//! The password of the user: checking it, slowing down guesses, and changing it for the desktop
//! and for the encrypted disk together. The password only goes through stdin of other programs, or
//! through a file in memory that has no name.

use crate::run::{run_with, Answer};
use crate::Facts;
use std::fs;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// While this file is there, the desktop is locked. Only root can make or remove it.
const LOCKED: &str = "/run/universal-os/locked";
/// The program of PAM that compares a password. It is asked directly, as root.
const CHECKER: &str = "/usr/sbin/unix_chkpwd";
/// The same as in the installer: see plan.rs there.
const GUESS_MEMORY: &str = "262144";
const SHORTEST: usize = 8;

/* ---------- Guesses ---------- */

/// Seconds to wait after this many wrong passwords in a row.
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
pub fn verify(user: &str, password: &str) -> Answer<()> {
    let mut guesses = GUESSES.lock().unwrap();
    let wait = guesses.wait(Instant::now());
    if wait > 0 {
        return Err(format!("Wait {wait} seconds before you try again"));
    }
    // A zero ends the password for the program, so there can be none inside of it.
    let possible = !password.is_empty() && password.len() <= 128 && !password.contains('\0');
    let right = possible && run_with(CHECKER, &[user, "nonull"], Some(&format!("{password}\0")), 20).is_ok();
    guesses.count(right, Instant::now());
    if right {
        return Ok(());
    }
    eprintln!("A wrong password was tried ({} in a row)", guesses.failures);
    Err("The password is not right".into())
}

/* ---------- Lock ---------- */

pub fn is_locked() -> bool {
    fs::exists(LOCKED).unwrap_or(true)
}

pub fn lock() -> Answer<()> {
    let folder = LOCKED.rsplit_once('/').unwrap().0;
    fs::create_dir_all(folder).and_then(|()| fs::write(LOCKED, "")).map_err(|error| error.to_string())
}

pub fn unlock(facts: &Facts, password: &str) -> Answer<()> {
    verify(&facts.user, password)?;
    match fs::remove_file(LOCKED) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
        _ => Ok(()),
    }
}

/* ---------- A new password ---------- */

fn check_new(old: &str, new: &str) -> Answer<()> {
    if new.len() < SHORTEST {
        return Err(format!("The new password needs at least {SHORTEST} letters"));
    }
    // The question at the start of the computer knows no other letters.
    if new.len() > 128 || !new.bytes().all(|letter| (b' '..=b'~').contains(&letter)) {
        return Err("The new password can have English letters, numbers and signs, up to 128".into());
    }
    if new == old {
        return Err("The new password is the same as the old one".into());
    }
    Ok(())
}

/// A file in memory that only this program and the ones it starts can read.
fn unnamed_file(text: &str) -> Answer<fs::File> {
    let number = unsafe { libc::memfd_create(c"key".as_ptr(), 0) };
    if number < 0 {
        return Err("There is no memory for the new password".into());
    }
    let mut file = unsafe { fs::File::from_raw_fd(number) };
    file.write_all(text.as_bytes()).map_err(|error| error.to_string())?;
    Ok(file)
}

fn cryptsetup(action: &str, disk: &str, new_key: Option<&str>) -> Vec<String> {
    let mut args = vec![action, "--batch-mode", "--key-file=-"];
    match action {
        "luksAddKey" => args.extend(["--pbkdf", "argon2id", "--pbkdf-memory", GUESS_MEMORY, "--iter-time", "2000"]),
        "open" => args.push("--test-passphrase"),
        _ => {}
    }
    args.push(disk);
    args.extend(new_key);
    args.into_iter().map(str::to_owned).collect()
}

fn with_disk(action: &str, disk: &str, key: &str, new_key: Option<&str>) -> Answer<()> {
    let args = cryptsetup(action, disk, new_key);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run_with("cryptsetup", &args, Some(key), 120).map(drop)
}

/// The disk gets the new password first and loses the old one last. Whatever goes wrong between,
/// at least one of them opens it. The older versions in the start menu get it at the end.
pub fn change(facts: &Facts, old: &str, new: &str) -> Answer<()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap();
    verify(&facts.user, old)?;
    check_new(old, new)?;
    // It keeps a version of the system just now, and that would hold the old password.
    if crate::update::is_running() {
        return Err("An update is running. Change the password when it is done".into());
    }
    let disk = facts.luks.as_ref().map(|uuid| format!("/dev/disk/by-uuid/{uuid}"));
    if let Some(disk) = &disk {
        let key = unnamed_file(new)?;
        let path = format!("/dev/fd/{}", key.as_raw_fd());
        with_disk("luksAddKey", disk, old, Some(&path))
            .and_then(|()| with_disk("open", disk, new, None))
            .map_err(|reason| format!("The password of the disk was not changed ({reason}). Nothing is different"))?;
    }
    if let Err(reason) = run_with("chpasswd", &[], Some(&format!("{}:{new}\n", facts.user)), 60) {
        if let Some(disk) = &disk {
            let _ = with_disk("luksRemoveKey", disk, new, None);
        }
        return Err(format!("The password was not changed ({reason})"));
    }
    if let Some(disk) = &disk {
        with_disk("luksRemoveKey", disk, old, None)
            .map_err(|reason| format!("The password is new, but the old one still opens the disk too ({reason})"))?;
    }
    eprintln!("The password was changed");
    crate::update::carry_password(&facts.user).map_err(|reason| {
        format!("The password is new, but older versions in the start menu may still take the old one ({reason})")
    })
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
    fn keys_are_never_arguments() {
        let add = cryptsetup("luksAddKey", "/dev/x", Some("/dev/fd/7"));
        assert!(add.contains(&"--key-file=-".to_owned()));
        assert!(add.ends_with(&["/dev/x".into(), "/dev/fd/7".into()]));
        assert!(cryptsetup("open", "/dev/x", None).contains(&"--test-passphrase".to_owned()));
        assert_eq!(cryptsetup("luksRemoveKey", "/dev/x", None), ["luksRemoveKey", "--batch-mode", "--key-file=-", "/dev/x"]);
    }
}
