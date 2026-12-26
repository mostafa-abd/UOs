//! A PIN: a short number that opens the locked screen and shows saved passwords in place of the
//! password. It opens nothing else, not the disk and no change of the system, and it needs the
//! password once after each start. A number is quickly guessed, so after a few wrong ones only the
//! password works, until it was right once.

use crate::pin_rule::problem;
pub use crate::pin_rule::looks_like_one;
use crate::run::Answer;
use ring::pbkdf2::{derive, verify, PBKDF2_HMAC_SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::num::NonZeroU32;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FILE: &str = "/var/lib/universal-os/pin.json";
/// In memory, so it is gone after a restart. Then the disk has asked for its password.
const TRIES: &str = "/run/universal-os/pin-tries.json";
const MOST_TRIES: u64 = 5;
/// Several people can type at the same time. Held only while the files are read and written.
static FILES: Mutex<()> = Mutex::new(());
/// Only root can read the file, and root needs no PIN. This keeps the number itself unknown.
const ROUNDS: u32 = 200_000;

pub struct Pins {
    file: PathBuf,
    tries: PathBuf,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let pairs = text.as_bytes().chunks(2).map(|pair| std::str::from_utf8(pair).ok().and_then(|pair| u8::from_str_radix(pair, 16).ok()));
    pairs.collect()
}

fn read(path: &Path) -> Value {
    fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

/// Whole or not at all, and only for root.
fn write(path: &Path, value: &Value) -> Answer<()> {
    let new = path.with_extension("new");
    let save = || -> std::io::Result<()> {
        fs::create_dir_all(path.parent().unwrap_or(Path::new("/")))?;
        let _ = fs::remove_file(&new);
        let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
        file.write_all(value.to_string().as_bytes())?;
        file.sync_all()?;
        fs::rename(&new, path)
    };
    save().map_err(|error| error.to_string())
}

impl Pins {
    pub fn here() -> Self {
        Self { file: FILE.into(), tries: TRIES.into() }
    }

    pub fn is_set(&self, user: &str) -> bool {
        read(&self.file)[user].is_object()
    }

    /// Whoever calls this has checked the password.
    pub fn set(&self, user: &str, pin: &str) -> Answer<()> {
        if let Some(problem) = problem(pin) {
            return Err(problem);
        }
        let (mut salt, mut hash) = ([0; 16], [0; 32]);
        SystemRandom::new().fill(&mut salt).map_err(|_| "Random numbers are not available at the moment")?;
        derive(PBKDF2_HMAC_SHA256, NonZeroU32::new(ROUNDS).unwrap(), &salt, pin.as_bytes(), &mut hash);
        let one = FILES.lock().unwrap();
        let mut all = read(&self.file);
        all[user] = json!({ "salt": hex(&salt), "rounds": ROUNDS, "hash": hex(&hash) });
        write(&self.file, &all)?;
        drop(one);
        self.forgive(user);
        Ok(())
    }

    pub fn remove(&self, user: &str) -> Answer<()> {
        let _one = FILES.lock().unwrap();
        let mut all = read(&self.file);
        if all.as_object_mut().and_then(|all| all.remove(user)).is_none() {
            return Ok(());
        }
        write(&self.file, &all)
    }

    /// Whether too many wrong ones were tried. Then it counts for nothing.
    pub fn is_tired(&self, user: &str) -> bool {
        self.is_set(user) && read(&self.tries)[user].as_u64().unwrap_or(0) >= MOST_TRIES
    }

    pub fn opens(&self, user: &str, typed: &str) -> bool {
        if !looks_like_one(typed) || self.is_tired(user) {
            return false;
        }
        let known = &read(&self.file)[user];
        let part = |name: &str| known[name].as_str().and_then(from_hex);
        let rounds = known["rounds"].as_u64().and_then(|rounds| u32::try_from(rounds).ok()).and_then(NonZeroU32::new);
        let (Some(salt), Some(hash), Some(rounds)) = (part("salt"), part("hash"), rounds) else { return false };
        // It counts before it is compared, so nothing that happens in between gives a free try.
        self.count(user) && verify(PBKDF2_HMAC_SHA256, rounds, &salt, typed.as_bytes(), &hash).is_ok()
    }

    /// One more try, or no when there were too many already.
    fn count(&self, user: &str) -> bool {
        let _one = FILES.lock().unwrap();
        let mut tries = read(&self.tries);
        let before = tries[user].as_u64().unwrap_or(0);
        tries[user] = (before + 1).into();
        before < MOST_TRIES && write(&self.tries, &tries).is_ok()
    }

    /// The right person was here.
    pub fn forgive(&self, user: &str) {
        let _one = FILES.lock().unwrap();
        let mut tries = read(&self.tries);
        if tries.as_object_mut().and_then(|tries| tries.remove(user)).is_some() {
            let _ = write(&self.tries, &tries);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn pins(name: &str) -> Pins {
        let folder = std::env::temp_dir().join(format!("uos-pin-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        Pins { file: folder.join("lib/pin.json"), tries: folder.join("run/tries.json") }
    }

    #[test]
    fn only_the_right_number_opens() {
        let pins = pins("right");
        assert!(!pins.is_set("mona") && !pins.opens("mona", "2580"));
        pins.set("mona", "2580").unwrap();
        assert!(pins.is_set("mona") && !pins.is_set("adel"));
        assert!(pins.opens("mona", "2580"));
        for wrong in ["2581", "25800", "258", "", "password", "２５８０", "2580\0"] {
            pins.forgive("mona");
            assert!(!pins.opens("mona", wrong), "{wrong:?}");
        }
        assert!(!pins.opens("adel", "2580"));
        let text = fs::read_to_string(&pins.file).unwrap();
        assert!(!text.contains("2580"), "the number is not in the file");
        assert_eq!(fs::metadata(&pins.file).unwrap().permissions().mode() & 0o777, 0o600);
        pins.remove("mona").unwrap();
        pins.remove("mona").unwrap();
        assert!(!pins.is_set("mona") && !pins.opens("mona", "2580"));
    }

    #[test]
    fn after_five_wrong_ones_only_the_password_counts() {
        let pins = pins("tired");
        pins.set("mona", "2580").unwrap();
        for number in 0..5 {
            assert!(!pins.is_tired("mona"));
            assert!(!pins.opens("mona", &format!("97{number}1")));
        }
        assert!(pins.is_tired("mona") && !pins.opens("mona", "2580"));
        // The keeper ends when nobody asks. The next one knows it too.
        let again = Pins { file: pins.file.clone(), tries: pins.tries.clone() };
        assert!(!again.opens("mona", "2580"));
        again.forgive("mona");
        assert!(again.opens("mona", "2580"));
    }

    #[test]
    fn when_tries_cannot_be_counted_nothing_opens() {
        let pins = pins("blind");
        pins.set("mona", "2580").unwrap();
        // A file where the folder should be.
        fs::write(pins.tries.parent().unwrap(), "").unwrap();
        assert!(!pins.opens("mona", "2580"));
    }

    #[test]
    fn what_everybody_tries_first_is_refused() {
        let pins = pins("simple");
        for pin in ["1234", "0000", "987654", "1212", "123123", "12", "1234567890123", "12a4", ""] {
            assert!(pins.set("mona", pin).is_err(), "{pin:?}");
        }
        for pin in ["2580", "1235", "904417"] {
            pins.set("mona", pin).unwrap();
        }
    }

    #[test]
    fn a_damaged_file_opens_nothing() {
        let pins = pins("damaged");
        pins.set("mona", "2580").unwrap();
        for text in ["", "{", "[]", r#"{"mona":{}}"#, r#"{"mona":{"salt":"zz","rounds":0,"hash":""}}"#, r#"{"mona":{"salt":"00","rounds":1,"hash":"é"}}"#] {
            fs::write(&pins.file, text).unwrap();
            assert!(!pins.opens("mona", "2580"), "{text}");
        }
    }

    #[test]
    fn people_who_type_at_the_same_time_do_not_disturb_each_other() {
        let pins = pins("race");
        for user in ["mona", "child", "guest-2"] {
            pins.set(user, "2580").unwrap();
        }
        for _ in 0..4 {
            assert!(!pins.opens("mona", "1111"));
        }
        std::thread::scope(|scope| {
            for user in ["child", "guest-2"] {
                let pins = &pins;
                scope.spawn(move || {
                    for _ in 0..200 {
                        write_try(pins, user);
                        pins.forgive(user);
                        assert_eq!(read(&pins.tries)["mona"], 4);
                    }
                });
            }
        });
        assert!(pins.opens("child", "2580") && !pins.is_tired("mona"));
    }

    /// As `opens` does it, without the slow comparing.
    fn write_try(pins: &Pins, user: &str) {
        assert!(pins.count(user), "a right PIN was refused");
    }
}
