//! The keys of the password store of each person (see system/src/secrets). The store itself is a
//! closed file in their home folder. Its key is opened by the password of the account, which only
//! the keeper sees, so nobody is asked twice.
//!
//! A key is closed with the password. It also lies here as it is, in a file for root alone, where
//! no password is typed that could open it: on an encrypted disk, which has asked already, and on a
//! computer that starts without a question. The home folder gets the same box, because a backup only
//! has the home folder. There the box is all that is needed, together with the password of then.

use crate::people::{Person, GUEST};
use crate::run::Answer;
use crate::sealed::{hex, random, unhex, unwrap, wrap};
use crate::{account, household, safe};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FILE: &str = "/var/lib/universal-os/secrets.json";
/// In memory: the keys that a password has opened since the start.
const OPENED: &str = "/run/universal-os/secrets.json";
/// One store, and some more of backups that were brought back.
const MOST: usize = 16;
const WHAT: &str = "secrets";
/// Ours have fewer. A box that takes long would only make others wait.
const MOST_ROUNDS: u64 = 1_000_000;

static CHANGES: Mutex<()> = Mutex::new(());

/// Boxes, as they are written, with the key inside of them if the password was the right one.
type Opened = HashMap<String, Option<[u8; 32]>>;

pub struct Keys {
    file: PathBuf,
    opened: PathBuf,
}

fn read(path: &Path) -> Value {
    fs::read(path).ok().and_then(|text| serde_json::from_slice(&text).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

fn write(path: &Path, value: &Value) -> Answer<()> {
    safe::write(path, value.to_string().as_bytes(), 0o600).map_err(|error| error.to_string())
}

fn key_of(text: &Value) -> Option<[u8; 32]> {
    unhex(text.as_str()?)?.try_into().ok()
}

fn is_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|letter| letter.is_ascii_hexdigit())
}

/// A sign for the password of now, without saying anything about it: root's list of passwords changes
/// with each new one.
fn sign(user: &str) -> String {
    let all = fs::read_to_string("/etc/shadow").unwrap_or_default();
    let line = all.lines().filter_map(|line| line.strip_prefix(user)?.strip_prefix(':')?.split(':').next()).next().unwrap_or_default();
    hex(&ring::digest::digest(&ring::digest::SHA256, line.as_bytes()).as_ref()[..8])
}

/// A box from a home folder. Everything in it can be wrong, so only what is known is taken over.
fn adopt(copy: &Value) -> Option<Value> {
    let mut entry = Map::new();
    if let Some(key) = key_of(&copy["open"]) {
        entry.insert("open".into(), hex(&key).into());
    }
    let sealed = &copy["sealed"];
    let (salt, rounds, text) = (sealed["salt"].as_str().unwrap_or_default(), sealed["rounds"].as_u64().unwrap_or(0), sealed["box"].as_str().unwrap_or_default());
    if (1..=MOST_ROUNDS).contains(&rounds) && [salt, text].iter().all(|part| part.len() < 500 && unhex(part).is_some_and(|part| !part.is_empty())) {
        entry.insert("sealed".into(), json!({ "salt": salt, "rounds": rounds, "box": text }));
    }
    (!entry.is_empty()).then(|| entry.into())
}

impl Keys {
    pub fn here() -> Self {
        Self { file: FILE.into(), opened: OPENED.into() }
    }

    fn known(&self, all: &Value, user: &str, id: &str) -> Option<[u8; 32]> {
        key_of(&read(&self.opened)[user][id]).or_else(|| key_of(&all[user][id]["open"]))
    }

    fn remember(&self, user: &str, id: &str, key: &[u8; 32]) -> Answer<()> {
        let mut opened = read(&self.opened);
        if key_of(&opened[user][id]).as_ref() == Some(key) {
            return Ok(());
        }
        opened[user][id] = hex(key).into();
        write(&self.opened, &opened)
    }

    /// What the password opens. It takes a while, and needs no turn: a box that has changed until then
    /// is simply opened again.
    fn open_all(&self, user: &str, password: &str) -> Opened {
        let all = read(&self.file);
        let boxes = all[user].as_object().into_iter().flatten().filter(|(id, _)| self.known(&all, user, id).is_none());
        boxes.map(|(_, entry)| (entry["sealed"].to_string(), unwrap(&entry["sealed"], WHAT, password))).collect()
    }

    /// The right password of this person was typed, or is new. It opens the keys that it can open, and
    /// closes those that are open already.
    fn seen(&self, user: &str, password: &str, sign: &str, stays_open: bool, opened: &Opened) -> Answer<()> {
        let mut all = read(&self.file);
        let before = all.clone();
        let ids: Vec<String> = all[user].as_object().into_iter().flatten().map(|(id, _)| id.clone()).collect();
        for id in ids {
            let known = self.known(&all, user, &id);
            let entry = &mut all[user][&id];
            let fits = entry["for"] == sign && entry["sealed"].is_object();
            let open = || opened.get(&entry["sealed"].to_string()).copied().unwrap_or_else(|| unwrap(&entry["sealed"], WHAT, password));
            let Some(key) = known.or_else(open) else { continue };
            self.remember(user, &id, &key)?;
            if known.is_some() && !fits {
                entry["sealed"] = wrap(&key, WHAT, password)?;
            }
            entry["for"] = sign.into();
            if stays_open {
                entry["open"] = hex(&key).into();
            } else if let Some(entry) = entry.as_object_mut() {
                entry.remove("open");
            }
        }
        if all == before { Ok(()) } else { write(&self.file, &all) }
    }

    /// What the desktop of a person may know: the key, if it is open, and the box for the home folder.
    fn view(&self, all: &Value, user: &str, id: &str) -> Value {
        let entry = &all[user][id];
        // Until a password was typed there is no box. Then the copy is the key itself.
        let copy = if entry["sealed"].is_object() { json!({ "sealed": entry["sealed"] }) } else { json!({ "open": entry["open"] }) };
        json!({ "id": id, "key": self.known(all, user, id).map(|key| hex(&key)), "copy": copy })
    }

    /// `id` is the store in the home folder, and `copy` the box beside it. Without a store there is a new key.
    fn give(&self, user: &str, id: Option<&str>, copy: &Value, stays_open: bool) -> Answer<Value> {
        let mut all = read(&self.file);
        let count = all[user].as_object().map_or(0, Map::len);
        let is_new = id.is_none();
        let id = match id {
            Some(id) if !is_id(id) => return Err("Unknown request".into()),
            Some(id) => id.to_owned(),
            None => hex(&random::<8>()?),
        };
        if !all[user][&id].is_object() {
            if count >= MOST {
                return Err("There are too many stores of passwords".into());
            }
            all[user][&id] = if is_new { json!({ "open": hex(&random::<32>()?) }) } else { adopt(copy).ok_or("The key of this store is damaged")? };
            write(&self.file, &all)?;
        }
        if let Some(key) = self.known(&all, user, &id) {
            self.remember(user, &id, &key)?;
            if stays_open && !all[user][&id]["open"].is_string() {
                all[user][&id]["open"] = hex(&key).into();
                write(&self.file, &all)?;
            }
        }
        Ok(self.view(&all, user, &id))
    }

    /// For a store of another computer, or from before somebody else gave a new password.
    fn open_with(&self, user: &str, id: &str, password: &str) -> Answer<Value> {
        let mut all = read(&self.file);
        let entry = &mut all[user][id];
        let key = unwrap(&entry["sealed"], WHAT, password).ok_or("This password does not open them")?;
        self.remember(user, id, &key)?;
        // Closed with the password of now when that one is typed the next time.
        entry["open"] = hex(&key).into();
        entry["for"] = Value::Null;
        write(&self.file, &all)?;
        Ok(self.view(&all, user, id))
    }

    pub fn forget(&self, user: &str) -> Answer<()> {
        for path in [&self.file, &self.opened] {
            let mut all = read(path);
            if all.as_object_mut().and_then(|all| all.remove(user)).is_some() {
                write(path, &all)?;
            }
        }
        Ok(())
    }
}

pub fn forget(user: &str) -> Answer<()> {
    let _one = CHANGES.lock().unwrap();
    Keys::here().forget(user)
}

fn stays_open() -> bool {
    crate::is_encrypted() || !household::asks_at_start()
}

/// It must never keep somebody out, so a mistake is only written down.
pub fn seen(user: &str, password: &str) {
    let opened = Keys::here().open_all(user, password);
    let _one = CHANGES.lock().unwrap();
    if let Err(reason) = Keys::here().seen(user, password, &sign(user), stays_open(), &opened) {
        eprintln!("The key for saved passwords was not closed anew: {reason}");
    }
}

pub fn give(person: &Person, request: &Value) -> Answer<Value> {
    if person.uid == GUEST {
        return Err("A guest has no password".into());
    }
    let _one = CHANGES.lock().unwrap();
    Keys::here().give(&person.user, request["id"].as_str(), &request["copy"], stays_open())
}

pub fn open_with(person: &Person, request: &Value) -> Answer<Value> {
    let id = request["id"].as_str().filter(|id| is_id(id)).ok_or("Unknown request")?;
    let mut opened = Err("This password does not open them".into());
    account::guess_store(person.uid, || {
        // Only inside of the guess. A password that was right does it in the same order (see `seen`), and
        // in the other one both could wait for each other forever.
        let _one = CHANGES.lock().unwrap();
        opened = Keys::here().open_with(&person.user, id, request["password"].as_str().unwrap_or_default());
        opened.is_ok()
    })?;
    opened
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(name: &str) -> Keys {
        let folder = std::env::temp_dir().join(format!("uos-secrets-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        for part in ["lib", "run"] {
            fs::create_dir_all(folder.join(part)).unwrap();
        }
        Keys { file: folder.join("lib/secrets.json"), opened: folder.join("run/secrets.json") }
    }

    #[test]
    fn a_right_password_and_an_old_store_do_not_wait_for_each_other() {
        let person = Person { user: "order-t".into(), name: "T".into(), uid: 2003, gid: 2003, home: "/home/order-t".into() };
        let (tell, told) = std::sync::mpsc::channel();
        for old in [true, false] {
            let (tell, person) = (tell.clone(), person.clone());
            std::thread::spawn(move || {
                for _ in 0..200 {
                    if old {
                        let _ = open_with(&person, &json!({ "id": "0123456789abcdef", "password": "x" }));
                    } else {
                        let _ = account::guess_store(person.uid, || { drop(CHANGES.lock().unwrap()); true });
                    }
                }
                tell.send(()).unwrap();
            });
        }
        for _ in 0..2 {
            told.recv_timeout(std::time::Duration::from_secs(20)).expect("one waits for the other");
        }
    }

    fn restart(keys: &Keys) {
        let _ = fs::remove_file(&keys.opened);
    }

    #[test]
    fn on_an_encrypted_disk_the_key_is_always_there() {
        let keys = keys("disk");
        let first = keys.give("mona", None, &Value::Null, true).unwrap();
        let (id, key) = (first["id"].as_str().unwrap(), &first["key"]);
        assert!(key_of(key).is_some());
        assert_eq!(first["copy"]["open"], *key, "no password was typed yet");
        restart(&keys);
        assert_eq!(keys.give("mona", Some(id), &first["copy"], true).unwrap()["key"], *key);
        // Once a password was typed, the copy in the home folder is a closed box.
        keys.seen("mona", "one two three", "a", true, &keys.open_all("mona", "one two three")).unwrap();
        let second = keys.give("mona", Some(id), &first["copy"], true).unwrap();
        assert!(second["copy"]["open"].is_null() && second["copy"]["sealed"].is_object());
        assert!(!second["copy"].to_string().contains(key.as_str().unwrap()));
        restart(&keys);
        assert_eq!(keys.give("mona", Some(id), &Value::Null, true).unwrap()["key"], *key);
        // A store whose key is nowhere stays closed, and gets no other key.
        assert!(keys.give("mona", Some("0123456789abcdef"), &Value::Null, true).is_err());
        assert!(keys.give("mona", Some("../../etc"), &Value::Null, true).is_err());
    }

    #[test]
    fn without_encryption_only_the_password_opens_it() {
        let keys = keys("plain");
        let first = keys.give("mona", None, &Value::Null, false).unwrap();
        let (id, key) = (first["id"].as_str().unwrap(), &first["key"]);
        keys.seen("mona", "one two three", "a", false, &keys.open_all("mona", "one two three")).unwrap();
        assert!(!fs::read_to_string(&keys.file).unwrap().contains(key.as_str().unwrap()));
        restart(&keys);
        assert!(keys.give("mona", Some(id), &Value::Null, false).unwrap()["key"].is_null());
        keys.seen("mona", "one two three", "a", false, &keys.open_all("mona", "one two three")).unwrap();
        assert_eq!(keys.give("mona", Some(id), &Value::Null, false).unwrap()["key"], *key);
        // A new password: the old one was typed just before it.
        keys.seen("mona", "four five six", "b", false, &keys.open_all("mona", "four five six")).unwrap();
        restart(&keys);
        keys.seen("mona", "one two three", "b", false, &keys.open_all("mona", "one two three")).unwrap();
        assert!(keys.give("mona", Some(id), &Value::Null, false).unwrap()["key"].is_null());
        keys.seen("mona", "four five six", "b", false, &keys.open_all("mona", "four five six")).unwrap();
        assert_eq!(keys.give("mona", Some(id), &Value::Null, false).unwrap()["key"], *key);
    }

    #[test]
    fn a_backup_opens_on_another_computer_with_the_password_of_then() {
        let (old, new) = (keys("old"), keys("new"));
        let first = old.give("mona", None, &Value::Null, true).unwrap();
        old.seen("mona", "the old one", "a", true, &old.open_all("mona", "the old one")).unwrap();
        let id = first["id"].as_str().unwrap();
        let copy = old.give("mona", Some(id), &Value::Null, true).unwrap()["copy"].take();

        let there = new.give("sami", Some(id), &copy, true).unwrap();
        assert!(there["key"].is_null() && there["copy"]["sealed"].is_object());
        new.seen("sami", "another one", "x", true, &new.open_all("sami", "another one")).unwrap();
        assert!(new.give("sami", Some(id), &copy, true).unwrap()["key"].is_null());
        assert!(new.open_with("sami", id, "another one").is_err());
        assert_eq!(new.open_with("sami", id, "the old one").unwrap()["key"], first["key"]);
        // From now on the password of this computer closes it.
        new.seen("sami", "another one", "x", false, &new.open_all("sami", "another one")).unwrap();
        restart(&new);
        assert!(new.give("sami", Some(id), &copy, false).unwrap()["key"].is_null());
        new.seen("sami", "another one", "x", false, &new.open_all("sami", "another one")).unwrap();
        assert_eq!(new.give("sami", Some(id), &copy, false).unwrap()["key"], first["key"]);
        new.forget("sami").unwrap();
        assert!(!fs::read_to_string(&new.file).unwrap().contains(id));
    }

    #[test]
    fn a_box_from_a_home_folder_is_checked() {
        assert!(adopt(&json!({})).is_none() && adopt(&json!({ "open": "00", "sealed": 5 })).is_none());
        assert!(adopt(&json!({ "sealed": { "salt": "aa", "rounds": u64::MAX, "box": "bb" } })).is_none());
        let good = adopt(&json!({ "sealed": { "salt": "aa", "rounds": 5, "box": "bb", "more": 1 }, "for": "x" })).unwrap();
        assert_eq!(good, json!({ "sealed": { "salt": "aa", "rounds": 5, "box": "bb" } }));
    }
}
