//! The store for passwords and keys of apps, as Linux programs know it (org.freedesktop.secrets,
//! see service.rs). Brave keeps the key of its passwords and sign-ins here. The store is one closed
//! file in the home folder. The keeper has its key and gives it out once the person is there, so
//! nothing asks a second time. See docs/architecture.md, "Saved passwords".

pub mod aes;
pub mod brave;
pub mod service;
pub mod sqlite;

use crate::files::{home, why};
use crate::owner;
use crate::people::GUEST;
use crate::run::Answer;
use crate::safe;
use crate::sealed::{hex, random, seal, unhex, unseal};
use crate::socket::ask;
use serde_json::{json, Value};
use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CLOSED: &str = "Saved passwords are closed";
const DAMAGED: &str = "The file with the saved passwords is damaged. It was not changed";
const WHAT: &str = "store";
/// More than this no app has a reason for.
const MOST: usize = 5000;
const LARGEST: usize = 1 << 20;
/// How Chromium and everything made of it names the key of its passwords.
const OF_BROWSER: &str = "chrome_libsecret_os_crypt_password_v2";

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: u64,
    pub label: String,
    /// What an app finds it by.
    pub attributes: Vec<(String, String)>,
    pub secret: Vec<u8>,
    pub kind: String,
    pub made: u64,
    pub changed: u64,
    /// Only Brave gets it, whoever else asks.
    pub is_brave: bool,
}

impl Item {
    fn save(&self) -> Value {
        json!({
            "id": self.id, "label": self.label, "attributes": self.attributes, "secret": hex(&self.secret), "kind": self.kind,
            "made": self.made, "changed": self.changed, "brave": self.is_brave,
        })
    }

    fn load(value: &Value) -> Option<Self> {
        let text = |name: &str| Some(value[name].as_str()?.to_owned());
        let pairs = value["attributes"].as_array()?.iter().map(|pair| Some((pair[0].as_str()?.to_owned(), pair[1].as_str()?.to_owned())));
        Some(Self {
            id: value["id"].as_u64()?, label: text("label")?, attributes: pairs.collect::<Option<_>>()?, secret: unhex(value["secret"].as_str()?)?,
            kind: text("kind")?, made: value["made"].as_u64()?, changed: value["changed"].as_u64()?, is_brave: value["brave"] == true,
        })
    }

    fn has(&self, wanted: &[(String, String)]) -> bool {
        wanted.iter().all(|pair| self.attributes.contains(pair))
    }

    fn of_browser(&self) -> bool {
        self.attributes.iter().any(|(name, value)| name == "xdg:schema" && value == OF_BROWSER)
    }
}

pub struct Store {
    folder: PathBuf,
    id: String,
    key: [u8; 32],
    pub items: Vec<Item>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn folder() -> PathBuf {
    home().join(".local/share/universal-os/secrets")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// Without a password, in a live system or for a guest, nobody could open a box. All of it is gone
/// afterwards anyway.
fn has_password() -> bool {
    owner::is_installed() && unsafe { libc::getuid() } != GUEST
}

/// { id, key, copy }, as the keeper answers it.
fn key_without_password(id: Option<&str>, copy: &Value) -> Answer<Value> {
    let key = match id {
        Some(_) => copy["open"].clone(),
        None => hex(&random::<32>()?).into(),
    };
    let id = match id {
        Some(id) => id.to_owned(),
        None => hex(&random::<8>()?),
    };
    Ok(json!({ "id": id, "key": key, "copy": { "open": key } }))
}

impl Store {
    /// `keys` answers with { id, key, copy } for the number of a store and the box beside it.
    fn open(folder: PathBuf, keys: impl FnOnce(Option<&str>, &Value) -> Answer<Value>) -> Answer<Self> {
        DirBuilder::new().recursive(true).mode(0o700).create(&folder).map_err(why)?;
        let (file, box_file) = (folder.join("items.json"), folder.join("key.json"));
        let there = match fs::read(&file) {
            Ok(text) => Some(serde_json::from_slice::<Value>(&text).ok().filter(|value| value["store"].is_string()).ok_or(DAMAGED)?),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(why(error)),
        };
        let copy = fs::read(&box_file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or(Value::Null);
        let id = there.as_ref().and_then(|there| there["store"].as_str());
        // A box without a store belongs to nothing.
        let answer = keys(id, if id.is_some() { &copy } else { &Value::Null })?;
        if answer["copy"].is_object() && answer["copy"] != copy {
            safe::write(&box_file, answer["copy"].to_string().as_bytes(), 0o600).map_err(why)?;
        }
        let key: [u8; 32] = answer["key"].as_str().and_then(unhex).and_then(|key| key.try_into().ok()).ok_or(CLOSED)?;
        let mut store = Self { folder, id: answer["id"].as_str().ok_or(DAMAGED)?.to_owned(), key, items: Vec::new() };
        match there {
            // At once, so that this key and this file belong together from the first moment.
            None => store.save()?,
            Some(there) => {
                let plain = unseal(&key, WHAT, there["box"].as_str().unwrap_or_default()).ok_or(DAMAGED)?;
                let list: Vec<Value> = serde_json::from_slice(&plain).map_err(|_| DAMAGED)?;
                store.items = list.iter().map(Item::load).collect::<Option<_>>().ok_or(DAMAGED)?;
            }
        }
        Ok(store)
    }

    fn save(&self) -> Answer<()> {
        let list: Value = self.items.iter().map(Item::save).collect();
        let file = json!({ "store": self.id, "box": seal(&self.key, WHAT, list.to_string().as_bytes())? });
        safe::write(&self.folder.join("items.json"), file.to_string().as_bytes(), 0o600).map_err(why)
    }

    /// What an app may see. The key of Brave is for Brave.
    pub fn find(&self, wanted: &[(String, String)], for_brave: bool) -> Vec<u64> {
        self.items.iter().filter(|item| (for_brave || !item.is_brave) && item.has(wanted)).map(|item| item.id).collect()
    }

    pub fn item(&self, id: u64, for_brave: bool) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id && (for_brave || !item.is_brave))
    }

    /// Nothing is changed when it cannot be written down.
    fn change<T>(&mut self, work: impl FnOnce(&mut Vec<Item>) -> Answer<T>) -> Answer<T> {
        let before = self.items.clone();
        let done = work(&mut self.items).and_then(|done| self.save().map(|()| done));
        if done.is_err() {
            self.items = before;
        }
        done
    }

    /// With `replace` a new secret takes the place of the one with the same attributes.
    pub fn add(&mut self, mut new: Item, replace: bool, from_brave: bool) -> Answer<u64> {
        if new.secret.len() > LARGEST || self.items.len() >= MOST {
            return Err("There is not enough space for this".into());
        }
        new.attributes.sort();
        new.is_brave = from_brave && new.of_browser();
        self.change(|items| {
            let same = |item: &&mut Item| replace && item.is_brave == new.is_brave && item.attributes == new.attributes;
            if let Some(old) = items.iter_mut().find(same) {
                *old = Item { id: old.id, made: old.made, changed: now(), ..new };
                return Ok(old.id);
            }
            let id = items.iter().map(|item| item.id).max().unwrap_or(0) + 1;
            items.push(Item { id, made: now(), changed: now(), ..new });
            Ok(id)
        })
    }

    pub fn update(&mut self, id: u64, work: impl FnOnce(&mut Item)) -> Answer<()> {
        self.change(|items| {
            let item = items.iter_mut().find(|item| item.id == id).ok_or("This no longer exists")?;
            work(item);
            item.changed = now();
            Ok(())
        })
    }

    pub fn remove(&mut self, id: u64) -> Answer<()> {
        self.change(|items| {
            items.retain(|item| item.id != id);
            Ok(())
        })
    }
}

/// A store in a folder for tests, in the place of the real one.
#[cfg(test)]
fn use_for_test(name: &str) {
    let folder = std::env::temp_dir().join(format!("uos-store-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    *STORE.lock().unwrap() = Some(Store::open(folder, key_without_password).unwrap());
}

fn ask_keeper(id: Option<&str>, copy: &Value) -> Answer<Value> {
    ask(owner::KEEPER, &json!({ "ask": "secret-key", "id": id, "copy": copy }), |_| ())
}

/// Opens the store when it is needed for the first time, and works with it.
pub fn with<T>(work: impl FnOnce(&mut Store) -> Answer<T>) -> Answer<T> {
    let mut store = STORE.lock().unwrap();
    if store.is_none() {
        *store = Some(Store::open(folder(), if has_password() { ask_keeper } else { key_without_password })?);
    }
    work(store.as_mut().expect("it was opened just now"))
}

/// For a store that was brought back from another computer: the password that it had there.
pub fn open_with(password: &str) -> Answer<()> {
    let text = fs::read(folder().join("items.json")).map_err(why)?;
    let file: Value = serde_json::from_slice(&text).map_err(|_| DAMAGED)?;
    ask(owner::KEEPER, &json!({ "ask": "secret-key-old", "id": file["store"], "password": password }), |_| ())?;
    with(|_| Ok(()))
}

/// Nobody knows the password of then. The closed files stay, under another name.
pub fn begin_anew() -> Answer<()> {
    let mut store = STORE.lock().unwrap();
    if store.is_some() {
        return Err("Saved passwords are already open".into());
    }
    let folder = folder();
    for name in ["items.json", "key.json"] {
        let (old, aside) = (folder.join(name), folder.join(format!("{}-{name}", now())));
        if old.exists() {
            fs::rename(old, aside).map_err(why)?;
        }
    }
    *store = None;
    drop(store);
    with(|_| Ok(()))
}

/// The keys that Brave has kept here.
pub fn browser_keys() -> Answer<Vec<Vec<u8>>> {
    with(|store| Ok(store.items.iter().filter(|item| item.is_brave).map(|item| item.secret.clone()).collect()))
}

/// When the desktop starts and after each unlocking: passwords from before there was a store get
/// its key. When nothing is old, nobody is asked for a key.
pub fn move_old() {
    if !brave::needs_keys() {
        return;
    }
    match browser_keys() {
        Ok(keys) => brave::renew_all(&keys),
        Err(reason) => eprintln!("The saved passwords of Brave stay as they were: {reason}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("uos-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn item(name: &str, schema: &str) -> Item {
        let attributes = vec![("xdg:schema".into(), schema.into()), ("application".into(), name.into())];
        Item { id: 0, label: name.into(), attributes, secret: format!("secret of {name}").into(), kind: "text/plain".into(), made: 0, changed: 0, is_brave: false }
    }

    #[test]
    fn what_apps_keep_is_there_after_a_restart_and_closed_on_the_disk() {
        let folder = place("keeps");
        let mut store = Store::open(folder.clone(), key_without_password).unwrap();
        let first = store.add(item("mail", "org.example"), true, false).unwrap();
        let second = store.add(item("chat", "org.example"), true, false).unwrap();
        assert_eq!(store.add(Item { secret: b"new".into(), ..item("mail", "org.example") }, true, false).unwrap(), first);
        assert_ne!(store.add(item("mail", "org.example"), false, false).unwrap(), first);
        let text = fs::read_to_string(folder.join("items.json")).unwrap();
        assert!(!text.contains("mail") && !text.contains(&hex(b"secret of chat")));

        let mut again = Store::open(folder.clone(), key_without_password).unwrap();
        assert_eq!(again.items, store.items);
        assert_eq!(again.item(first, false).unwrap().secret, b"new");
        assert_eq!(again.find(&[("application".into(), "chat".into())], false), [second]);
        assert_eq!(again.find(&[], false).len(), 3);
        again.remove(second).unwrap();
        assert!(again.find(&[("application".into(), "chat".into())], false).is_empty());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_brave_gets_the_key_of_brave() {
        let folder = place("brave");
        let mut store = Store::open(folder.clone(), key_without_password).unwrap();
        let key = store.add(item("chromium", OF_BROWSER), true, true).unwrap();
        assert!(store.find(&[], false).is_empty() && store.item(key, false).is_none());
        assert_eq!(store.find(&[], true), [key]);
        // Another program cannot put its own key into that place.
        assert_ne!(store.add(item("chromium", OF_BROWSER), true, false).unwrap(), key);
        assert_eq!(store.item(key, true).unwrap().secret, b"secret of chromium");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_closed_or_damaged_store_is_never_written_anew() {
        let folder = place("closed");
        Store::open(folder.clone(), key_without_password).unwrap().add(item("mail", "org.example"), true, false).unwrap();
        let text = fs::read(folder.join("items.json")).unwrap();
        let closed = |id: Option<&str>, _: &Value| Ok(json!({ "id": id, "key": null, "copy": { "sealed": { "box": "aa" } } }));
        assert_eq!(Store::open(folder.clone(), closed).err().unwrap(), CLOSED);
        let other = |id: Option<&str>, _: &Value| Ok(json!({ "id": id, "key": "00".repeat(32), "copy": null }));
        assert_eq!(Store::open(folder.clone(), other).err().unwrap(), DAMAGED);
        assert_eq!(fs::read(folder.join("items.json")).unwrap(), text);
        fs::write(folder.join("items.json"), "half").unwrap();
        assert_eq!(Store::open(folder.clone(), key_without_password).err().unwrap(), DAMAGED);
        assert_eq!(fs::read(folder.join("items.json")).unwrap(), b"half");
        fs::remove_dir_all(folder).unwrap();
    }
}
