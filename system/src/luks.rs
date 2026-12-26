//! What opens the encrypted disk: the password, and the recovery key in a slot of its own. A mark
//! in the header of the disk says which slot belongs to the key, and since when.
//!
//! Something new always opens the disk before something old stops doing it. So the power can go at
//! any time, and the disk still opens with something that the user knows. What such an end leaves
//! behind goes with the next change.
//!
//! Secrets go through stdin, or through a file in memory that has no name. They are never arguments.

use crate::recovery_key::Key;
use crate::run::{run_with, Answer};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd};

/// How hard one guess of the password is, in KB of memory. Enough to hurt a graphics card, and a
/// computer with 1 GB can still open the disk. GRUB never opens it, because /boot is not encrypted.
pub const GUESS_MEMORY: &str = "262144";
const FOR_PASSWORD: [&str; 6] = if cfg!(test) {
    ["--pbkdf", "argon2id", "--pbkdf-memory", "32", "--pbkdf-force-iterations", "4"]
} else {
    ["--pbkdf", "argon2id", "--pbkdf-memory", GUESS_MEMORY, "--iter-time", "2000"]
};
/// Nobody can guess 128 random bits, however fast one guess is. A slow one would only make every
/// start wait longer, because the disk tries its slots one after the other.
const FOR_KEY: [&str; 4] = ["--pbkdf", "pbkdf2", "--pbkdf-force-iterations", "1000"];
const MARK: &str = "universal-os-recovery";
/// Marks the password of a person who is not the first one here.
const PERSON: &str = "universal-os-person";
/// Is there while somebody gets a password, and names the slots without a mark from before. After a
/// power cut, a new one without a mark is the password of nobody.
const BEGUN: &str = "universal-os-begun";

/// A file in memory that only this program and the ones it starts can read.
fn unnamed_file(text: &str) -> Answer<fs::File> {
    let number = unsafe { libc::memfd_create(c"key".as_ptr(), 0) };
    if number < 0 {
        return Err("There is not enough memory for it".into());
    }
    let mut file = unsafe { fs::File::from_raw_fd(number) };
    file.write_all(text.as_bytes()).map_err(|error| error.to_string())?;
    Ok(file)
}

fn cryptsetup(args: &[&str], input: Option<&str>) -> Answer<String> {
    #[cfg(test)]
    tests::power()?;
    run_with("cryptsetup", args, input, 120)
}

/// The slots and marks in the header, as JSON.
struct Header(Value);

impl Header {
    fn read(disk: &str) -> Answer<Self> {
        let text = cryptsetup(&["luksDump", "--dump-json-metadata", disk], None)?;
        serde_json::from_str(&text).map(Header).map_err(|_| "The encryption of the disk could not be recognized".into())
    }

    fn slots(&self) -> Vec<String> {
        self.0["keyslots"].as_object().into_iter().flatten().map(|(slot, _)| slot.clone()).collect()
    }

    /// The slots that a mark names, ours or that of another program.
    fn marked(&self, only_ours: bool) -> Vec<String> {
        let marks = self.0["tokens"].as_object().into_iter().flatten().map(|(_, mark)| mark);
        let marks = marks.filter(|mark| !only_ours || mark["type"] == MARK);
        marks.flat_map(|mark| mark["keyslots"].as_array().into_iter().flatten())
            .filter_map(|slot| slot.as_str().map(str::to_owned))
            .collect()
    }

    /// The number and the day of each mark of ours. One whose slot is gone does not count.
    fn marks(&self, with_slot: bool) -> Vec<(String, String)> {
        let marks = self.0["tokens"].as_object().into_iter().flatten().filter(|(_, mark)| mark["type"] == MARK);
        marks.filter(|(_, mark)| !with_slot || mark["keyslots"].as_array().is_some_and(|slots| !slots.is_empty()))
            .map(|(number, mark)| (number.clone(), mark["made"].as_str().unwrap_or_default().to_owned()))
            .collect()
    }

    /// The number of each mark of this person, and the slots that it names.
    fn person(&self, user: &str) -> Vec<(String, Vec<String>)> {
        let marks = self.0["tokens"].as_object().into_iter().flatten();
        marks.filter(|(_, mark)| mark["type"] == PERSON && mark["user"] == user)
            .map(|(number, mark)| {
                let slots = mark["keyslots"].as_array().into_iter().flatten().filter_map(|slot| slot.as_str().map(str::to_owned));
                (number.clone(), slots.collect())
            })
            .collect()
    }

    /// The number of each mark of a change that was cut off, and the slots without a mark from before.
    fn begun(&self) -> Vec<(String, Vec<String>)> {
        let marks = self.0["tokens"].as_object().into_iter().flatten().filter(|(_, mark)| mark["type"] == BEGUN);
        marks.map(|(number, mark)| {
            let before = mark["before"].as_array().into_iter().flatten().filter_map(|slot| slot.as_str().map(str::to_owned));
            (number.clone(), before.collect())
        })
        .collect()
    }

    /// Slots without a mark belong to passwords of the first account.
    fn passwords(&self) -> Vec<String> {
        let marked = self.marked(false);
        self.slots().into_iter().filter(|slot| !marked.contains(slot)).collect()
    }
}

/// Says whether this opens the disk, or one slot of it.
fn opens(disk: &str, secret: &str, slot: &str) -> Answer<()> {
    cryptsetup(&["open", "--test-passphrase", "--key-slot", slot, "--key-file=-", disk], Some(secret)).map(drop)
}

/// Gives the disk one more thing that opens it, and returns its slot after trying it.
fn add(disk: &str, secret: &str, new: &str, cost: &[&str]) -> Answer<String> {
    let before = Header::read(disk)?.slots();
    let file = unnamed_file(new)?;
    let path = format!("/dev/fd/{}", file.as_raw_fd());
    let args = [&["luksAddKey", "--batch-mode", "--key-file=-"], cost, &[disk, &path]].concat();
    cryptsetup(&args, Some(secret))?;
    let slot = Header::read(disk)?.slots().into_iter().find(|slot| !before.contains(slot)).ok_or("The disk did not accept the change")?;
    if let Err(reason) = opens(disk, new, &slot) {
        let _ = remove(disk, secret, &slot);
        return Err(reason);
    }
    Ok(slot)
}

/// Empties a slot. cryptsetup does it only when `secret` opens another one.
fn remove(disk: &str, secret: &str, slot: &str) -> Answer<()> {
    if Header::read(disk)?.slots().len() < 2 {
        return Err("Without this key, the disk could no longer be opened".into());
    }
    cryptsetup(&["luksKillSlot", "--key-file=-", disk, slot], Some(secret)).map(drop)
}

/// Makes `new` the only password of the disk. `secret` is what opens it now: the password from
/// before or the recovery key. `for_user` sets the password of the user in between.
pub fn change_password(disk: &str, secret: &str, new: &str, for_user: impl FnOnce() -> Answer<()>) -> Answer<()> {
    let slot = clean(disk).and_then(|()| add(disk, secret, new, &FOR_PASSWORD))
        .map_err(|reason| format!("The password of the disk was not changed ({reason}). Everything is as before"))?;
    if let Err(reason) = for_user() {
        let _ = remove(disk, secret, &slot);
        return Err(reason);
    }
    let others = || -> Answer<()> {
        for other in Header::read(disk)?.passwords().iter().filter(|other| **other != slot) {
            remove(disk, new, other)?;
        }
        Ok(())
    };
    others().map_err(|reason| format!("The password was changed, but the old one still opens the disk as well ({reason})"))
}

/* ---------- Other people ---------- */

/// Whether a password of this person opens the disk.
pub fn has_person(disk: &str, user: &str) -> bool {
    Header::read(disk).is_ok_and(|header| header.person(user).iter().any(|(_, slots)| !slots.is_empty()))
}

/// Lets `new` open the disk for this person, in the place of what they had before. `secret` is
/// something that opens it now.
pub fn set_person(disk: &str, secret: &str, user: &str, new: &str) -> Answer<()> {
    clean(disk)?;
    let header = Header::read(disk)?;
    let before = header.person(user);
    let begun = json!({ "type": BEGUN, "keyslots": [], "before": header.passwords() });
    cryptsetup(&["token", "import", disk], Some(&begun.to_string()))?;
    let slot = add(disk, secret, new, &FOR_PASSWORD).inspect_err(|_| drop(clean(disk)))?;
    let mark = json!({ "type": PERSON, "keyslots": [slot], "user": user });
    if let Err(reason) = cryptsetup(&["token", "import", disk], Some(&mark.to_string())) {
        let _ = clean(disk);
        return Err(reason);
    }
    clean(disk)?;
    take_away(disk, before)
}

/// Finishes what a power cut has left of `set_person`.
fn clean(disk: &str) -> Answer<()> {
    for (number, before) in Header::read(disk)?.begun() {
        let (known, new): (Vec<String>, Vec<String>) = Header::read(disk)?.passwords().into_iter().partition(|slot| before.contains(slot));
        // Without one from before, nobody can say which one is the password of the first account.
        for slot in new.iter().filter(|_| !known.is_empty()) {
            cryptsetup(&["luksKillSlot", "--batch-mode", disk, slot], None)?;
        }
        cryptsetup(&["token", "remove", "--token-id", &number, disk], None)?;
    }
    Ok(())
}

/// The password of this person does not open the disk any more.
pub fn remove_person(disk: &str, user: &str) -> Answer<()> {
    clean(disk)?;
    take_away(disk, Header::read(disk)?.person(user))
}

fn take_away(disk: &str, marks: Vec<(String, Vec<String>)>) -> Answer<()> {
    for (number, slots) in marks {
        for slot in slots {
            if Header::read(disk)?.passwords().is_empty() {
                return Err("Without this key, the disk could no longer be opened".into());
            }
            cryptsetup(&["luksKillSlot", "--batch-mode", disk, &slot], None)?;
        }
        cryptsetup(&["token", "remove", "--token-id", &number, disk], None)?;
    }
    Ok(())
}

/* ---------- The recovery key ---------- */

/// The day when the recovery key was made, if there is one.
pub fn recovery_day(disk: &str) -> Answer<Option<String>> {
    Ok(Header::read(disk)?.marks(true).into_iter().map(|(_, day)| day).max())
}

/// Tries only the slots of the key, so that a password is never taken for one.
pub fn opens_with_key(disk: &str, key: &Key) -> Answer<bool> {
    let slots = Header::read(disk)?.marked(true);
    Ok(slots.iter().any(|slot| opens(disk, key.passphrase(), slot).is_ok()))
}

/// Makes this the only recovery key. The one from before stops working last.
pub fn set_recovery_key(disk: &str, password: &str, key: &Key, day: &str) -> Answer<()> {
    let same = "The recovery key was not changed";
    clean(disk).map_err(|reason| format!("{same} ({reason})"))?;
    let before = Header::read(disk)?;
    let slot = add(disk, password, key.passphrase(), &FOR_KEY).map_err(|reason| format!("{same} ({reason})"))?;
    let mark = json!({ "type": MARK, "keyslots": [slot], "made": day });
    if let Err(reason) = cryptsetup(&["token", "import", disk], Some(&mark.to_string())) {
        let _ = remove(disk, password, &slot);
        return Err(format!("{same} ({reason})"));
    }
    let clean = || -> Answer<()> {
        for old in before.marked(true) {
            remove(disk, password, &old)?;
        }
        for (number, _) in before.marks(false) {
            cryptsetup(&["token", "remove", "--token-id", &number, disk], None)?;
        }
        Ok(())
    };
    clean().map_err(|reason| format!("The new recovery key works, but the old one may still work as well ({reason})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::path::PathBuf;

    thread_local! {
        /// After this many steps the power is gone, and no program starts any more.
        static STEPS: Cell<u32> = const { Cell::new(u32::MAX) };
    }

    pub fn power() -> Answer<()> {
        let left = STEPS.get();
        STEPS.set(left.saturating_sub(if left == u32::MAX { 0 } else { 1 }));
        if left == 0 { Err("The power is gone".into()) } else { Ok(()) }
    }

    const OLD: &str = "correct horse";
    const NEW: &str = "battery: staple \\ 1";

    /// A small encrypted disk in a file, with guesses that cost almost nothing.
    struct Sample(PathBuf);

    impl Sample {
        /// Nothing where cryptsetup is missing. The test then proves nothing, and says so.
        fn new(name: &str) -> Option<Self> {
            if run_with("cryptsetup", &["--version"], None, 10).is_err() {
                assert!(std::env::var_os("CI").is_none(), "cryptsetup is not installed");
                eprintln!("SKIPPED: cryptsetup is not installed");
                return None;
            }
            // In memory, because cryptsetup waits for a real disk after every step.
            let folder = Some(PathBuf::from("/dev/shm")).filter(|folder| folder.is_dir()).unwrap_or_else(std::env::temp_dir);
            let path = folder.join(format!("uos-luks-{name}-{}", std::process::id()));
            fs::File::create(&path).unwrap().set_len(20 << 20).unwrap();
            let sample = Sample(path);
            let start = ["luksFormat", "--batch-mode", "--type", "luks2", "--key-file=-"];
            cryptsetup(&[&start, &FOR_PASSWORD[..], &[sample.path()]].concat(), Some(OLD)).unwrap();
            Some(sample)
        }

        fn copy(&self, name: &str) -> Self {
            let path = self.0.with_extension(name);
            fs::copy(&self.0, &path).unwrap();
            Sample(path)
        }

        fn path(&self) -> &str {
            self.0.to_str().unwrap()
        }

        fn takes(&self, secret: &str) -> bool {
            cryptsetup(&["open", "--test-passphrase", "--key-file=-", self.path()], Some(secret)).is_ok()
        }
    }

    impl Drop for Sample {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn key() -> Key {
        Key::new().ok().unwrap()
    }

    fn header() -> Header {
        Header(json!({
            "keyslots": { "0": {}, "1": {}, "3": {}, "4": {} },
            "tokens": {
                "0": { "type": MARK, "keyslots": ["1"], "made": "2026-12-23" },
                "1": { "type": "systemd-tpm2", "keyslots": ["3"] },
                "2": { "type": MARK, "keyslots": [], "made": "2026-01-01" },
            },
        }))
    }

    #[test]
    fn slots_are_told_apart() {
        assert_eq!(header().passwords(), ["0", "4"]);
        assert_eq!(header().marked(true), ["1"]);
        assert_eq!(header().marks(true), [("0".into(), "2026-12-23".into())]);
        assert_eq!(header().marks(false).len(), 2);
        assert!(Header(json!({})).slots().is_empty());
    }

    #[test]
    fn the_key_opens_the_disk_until_there_is_a_new_one() {
        let Some(disk) = Sample::new("key") else { return };
        let (first, second) = (key(), key());
        assert_eq!(recovery_day(disk.path()), Ok(None));
        assert_eq!(opens_with_key(disk.path(), &first), Ok(false));
        set_recovery_key(disk.path(), OLD, &first, "2026-12-23").unwrap();
        assert!(disk.takes(first.passphrase()) && disk.takes(OLD));
        assert_eq!(recovery_day(disk.path()), Ok(Some("2026-12-23".into())));
        assert_eq!(opens_with_key(disk.path(), &first), Ok(true));

        assert!(set_recovery_key(disk.path(), "not the password", &second, "2027-01-01").is_err());
        assert_eq!(opens_with_key(disk.path(), &first), Ok(true));
        set_recovery_key(disk.path(), OLD, &second, "2027-01-01").unwrap();
        assert!(!disk.takes(first.passphrase()) && disk.takes(second.passphrase()) && disk.takes(OLD));
        let header = Header::read(disk.path()).unwrap();
        assert_eq!((header.slots().len(), header.marks(false).len()), (2, 1));
        assert_eq!(recovery_day(disk.path()), Ok(Some("2027-01-01".into())));
    }

    #[test]
    fn a_new_password_needs_the_old_one_or_the_key() {
        let Some(disk) = Sample::new("password") else { return };
        let key = key();
        set_recovery_key(disk.path(), OLD, &key, "2026-12-23").unwrap();
        change_password(disk.path(), OLD, NEW, || {
            assert!(disk.takes(OLD) && disk.takes(NEW), "both open it while the user changes");
            Ok(())
        })
        .unwrap();
        assert!(!disk.takes(OLD) && disk.takes(NEW) && disk.takes(key.passphrase()));

        // The password is forgotten.
        change_password(disk.path(), key.passphrase(), OLD, || Ok(())).unwrap();
        assert!(disk.takes(OLD) && !disk.takes(NEW));
        assert_eq!(opens_with_key(disk.path(), &key), Ok(true), "the key goes on working");

        let failed = change_password(disk.path(), key.passphrase(), NEW, || Err("no".into()));
        assert_eq!(failed, Err("no".into()));
        assert!(disk.takes(OLD) && !disk.takes(NEW));
        assert!(change_password(disk.path(), "wrong", NEW, || panic!("the user must not change")).is_err());
        assert_eq!(Header::read(disk.path()).unwrap().slots().len(), 2);
    }

    #[test]
    fn others_open_the_disk_with_passwords_of_their_own() {
        let Some(disk) = Sample::new("people") else { return };
        let (lina, omar) = ("password of lina", "password of omar");
        assert!(set_person(disk.path(), "wrong", "lina", lina).is_err());
        assert!(!has_person(disk.path(), "lina"));
        set_person(disk.path(), OLD, "lina", lina).unwrap();
        set_person(disk.path(), lina, "omar", omar).unwrap();
        assert!([OLD, lina, omar].iter().all(|secret| disk.takes(secret)));
        // The first account changes its password, and the others keep theirs.
        change_password(disk.path(), OLD, NEW, || Ok(())).unwrap();
        assert!(!disk.takes(OLD) && [NEW, lina, omar].iter().all(|secret| disk.takes(secret)));
        set_person(disk.path(), lina, "lina", "another one 1").unwrap();
        assert!(!disk.takes(lina) && disk.takes("another one 1"));
        remove_person(disk.path(), "lina").unwrap();
        remove_person(disk.path(), "nobody").unwrap();
        assert!(!has_person(disk.path(), "lina") && has_person(disk.path(), "omar"));
        assert!(!disk.takes("another one 1") && disk.takes(NEW) && disk.takes(omar));
        assert_eq!(Header::read(disk.path()).unwrap().slots().len(), 2);
    }

    #[test]
    fn a_password_is_not_taken_for_the_key() {
        let Some(disk) = Sample::new("mix") else { return };
        let (real, other) = (key(), key());
        set_recovery_key(disk.path(), OLD, &real, "2026-12-23").unwrap();
        // This one opens the disk, but has no mark: a slot of a change that was cut off.
        add(disk.path(), OLD, other.passphrase(), &FOR_KEY).unwrap();
        assert!(disk.takes(other.passphrase()));
        assert_eq!(opens_with_key(disk.path(), &other), Ok(false));
        change_password(disk.path(), OLD, NEW, || Ok(())).unwrap();
        assert!(!disk.takes(other.passphrase()), "what was left goes with the next change");
        assert_eq!(opens_with_key(disk.path(), &real), Ok(true));
    }

    #[test]
    fn the_last_slot_stays() {
        let Some(disk) = Sample::new("last") else { return };
        assert!(remove(disk.path(), OLD, "0").is_err());
        assert!(disk.takes(OLD));
    }

    /// Whoever is removed does not open the disk any more, also when the power went while they got
    /// their password.
    #[test]
    fn a_password_of_somebody_never_stays_without_its_mark() {
        let Some(sample) = Sample::new("begun") else { return };
        set_person(sample.path(), OLD, "lina", "password of lina").unwrap();
        for (steps, next) in (0..).flat_map(|steps| [(steps, "remove"), (steps, "password")]) {
            let disk = sample.copy(&format!("{next}-{steps}"));
            STEPS.set(steps);
            let result = set_person(disk.path(), OLD, "lina", "another one 1");
            STEPS.set(u32::MAX);
            assert!(disk.takes(OLD), "step {steps}");
            assert!(disk.takes("password of lina") || disk.takes("another one 1"), "step {steps}");
            if next == "password" {
                // The first account changes its password before anything else happens.
                change_password(disk.path(), OLD, NEW, || Ok(())).unwrap();
            }
            remove_person(disk.path(), "lina").unwrap();
            assert!(!disk.takes("password of lina") && !disk.takes("another one 1"), "step {steps}, {next}");
            assert!(disk.takes(if next == "password" { NEW } else { OLD }), "step {steps}, {next}");
            let header = Header::read(disk.path()).unwrap();
            assert_eq!((header.slots().len(), header.begun().len()), (1, 0), "step {steps}, {next}");
            if result.is_ok() && next == "password" {
                assert!(steps >= 10, "every step was cut off once");
                break;
            }
        }
    }

    /// Stops each change after every number of steps, and looks at what is left on the disk.
    #[test]
    fn the_power_can_go_at_any_time() {
        let Some(sample) = Sample::new("power") else { return };
        let (first, second) = (key(), key());
        set_recovery_key(sample.path(), OLD, &first, "2026-12-23").unwrap();
        for kind in ["password", "key"] {
            for steps in 0.. {
                let disk = sample.copy(&format!("{kind}-{steps}"));
                let user = Cell::new(OLD);
                let for_user = || power().map(|()| user.set(NEW));
                STEPS.set(steps);
                let result = if kind == "password" {
                    change_password(disk.path(), first.passphrase(), NEW, for_user)
                } else {
                    set_recovery_key(disk.path(), OLD, &second, "2027-01-01")
                };
                STEPS.set(u32::MAX);
                assert!(disk.takes(user.get()), "the password of the user opens the disk, change {kind}, step {steps}");
                let keys = [&first, &second].map(|key| opens_with_key(disk.path(), key).unwrap());
                assert!(keys[0] || (kind == "key" && keys[1]), "a key opens the disk, change {kind}, step {steps}");
                if result.is_ok() {
                    assert!(steps >= 7, "every step was cut off once");
                    break;
                }
                // The next change goes through and leaves nothing behind.
                change_password(disk.path(), user.get(), "another one 1", || Ok(())).unwrap();
                set_recovery_key(disk.path(), "another one 1", &second, "2027-01-02").unwrap();
                assert_eq!(Header::read(disk.path()).unwrap().slots().len(), 2, "change {kind}, step {steps}");
                assert!(!disk.takes(OLD) && !disk.takes(NEW) && !disk.takes(first.passphrase()));
            }
        }
    }
}
