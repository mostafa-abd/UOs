//! Web apps. Each one has a profile of its own in Brave, so its sign-in and everything it saves
//! belong to it alone, and leave with it. It is still one Brave that runs, not many.

use crate::apps;
use crate::engine::{self, cache, data};
use crate::files::home;
use crate::run::Answer;
use crate::traces::{erase, replace, size};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// Held while profiles are deleted, and while Brave starts.
static ONE: Mutex<()> = Mutex::new(());

/// "web-whatsapp" lives in the folder "app-web-whatsapp" of Brave.
pub fn profile(id: &str) -> Answer<String> {
    let good = |letter: u8| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-';
    if !id.starts_with("web-") || id.len() > 80 || !id.bytes().all(good) {
        return Err("This is not a web app".into());
    }
    Ok(format!("app-{id}"))
}

fn folders(profile: &str) -> [PathBuf; 2] {
    [data().join(profile), cache().join(profile)]
}

/// Notes about profiles that leave as soon as Brave is closed, because it writes in them.
fn leaving() -> PathBuf {
    home().join(".config/universal-os/leaving")
}

/// Brave keeps a list of its profiles, and would make a missing one again.
fn without(list: &str, profile: &str) -> Option<String> {
    let mut all: Value = serde_json::from_str(list).ok()?;
    // Some lists beside the main one name each profile too.
    for list in all.as_object_mut()?.values_mut().filter_map(Value::as_object_mut) {
        list.remove(profile);
    }
    let profiles = all.get_mut("profile")?.as_object_mut()?;
    if let Some(known) = profiles.get_mut("info_cache").and_then(Value::as_object_mut) {
        known.remove(profile);
    }
    for key in ["profiles_order", "last_active_profiles"] {
        if let Some(names) = profiles.get_mut(key).and_then(Value::as_array_mut) {
            names.retain(|name| name != profile);
        }
    }
    if profiles.get("last_used").is_some_and(|last| last == profile) {
        profiles.insert("last_used".into(), "Default".into());
    }
    Some(all.to_string())
}

fn delete(profile: &str) -> Answer<()> {
    for folder in folders(profile) {
        erase(&folder)?;
    }
    let list = data().join("Local State");
    if let Some(left) = fs::read_to_string(&list).ok().and_then(|text| without(&text, profile)) {
        replace(&list, &left).map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Deletes the profiles of removed web apps, unless Brave is open.
pub fn clear() -> Answer<()> {
    let _one = ONE.lock().unwrap();
    for note in fs::read_dir(leaving()).into_iter().flatten().flatten() {
        if engine::runs() {
            return Ok(());
        }
        let name = note.file_name();
        // Only names that were made here.
        if let Some(profile) = name.to_str().and_then(|name| profile(name.strip_prefix("app-")?).ok()) {
            delete(&profile)?;
        }
        let _ = fs::remove_file(note.path());
    }
    Ok(())
}

pub fn weigh(id: &str) -> Answer<Value> {
    let profile = profile(id)?;
    Ok(json!({ "app": 0, "data": folders(&profile).iter().map(|folder| size(folder)).sum::<u64>(), "parts": 0 }))
}

/// `later` says that Brave is open, and that the data goes when it closes.
pub fn remove(id: &str) -> Answer<Value> {
    let profile = profile(id)?;
    let before = apps::room();
    if !folders(&profile).iter().any(|folder| folder.exists()) {
        return Ok(json!({ "freed": 0 }));
    }
    let note = leaving().join(&profile);
    fs::create_dir_all(leaving()).and_then(|()| fs::write(&note, "")).map_err(|error| error.to_string())?;
    clear()?;
    if !note.exists() {
        return Ok(json!({ "freed": apps::room().saturating_sub(before) }));
    }
    std::thread::spawn(move || {
        while note.exists() {
            std::thread::sleep(Duration::from_secs(4));
            let _ = clear();
        }
    });
    Ok(json!({ "freed": 0, "later": true }))
}

/// Opens a web app with its own profile, which is made the first time.
pub fn open(url: &str, id: &str, name: &str) -> Answer<Value> {
    let profile = profile(id)?;
    let _ = clear();
    if leaving().join(&profile).exists() {
        return Err("First quit Brave. It is still using the old data of this app".into());
    }
    let _one = ONE.lock().unwrap();
    engine::begin_app(&profile, name).map_err(|error| error.to_string())?;
    apps::open_alone(url, &profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_apps_have_a_profile_of_their_own() {
        assert_eq!(profile("web-whatsapp").unwrap(), "app-web-whatsapp");
        for id in ["", "Default", "web-../Default", "web-a/b", "web-A", "win-npp", "web-a b"] {
            assert!(profile(id).is_err(), "{id}");
        }
    }

    #[test]
    fn brave_forgets_a_profile_and_keeps_the_rest() {
        let list = json!({ "browser": { "x": 1 }, "groups": { "app-web-x": [], "Default": [] }, "profile": {
            "info_cache": { "Default": { "name": "a" }, "app-web-x": {} },
            "profiles_order": ["Default", "app-web-x"], "last_active_profiles": ["app-web-x"], "last_used": "app-web-x",
        }});
        let left: Value = serde_json::from_str(&without(&list.to_string(), "app-web-x").unwrap()).unwrap();
        assert_eq!(left, json!({ "browser": { "x": 1 }, "groups": { "Default": [] }, "profile": {
            "info_cache": { "Default": { "name": "a" } },
            "profiles_order": ["Default"], "last_active_profiles": [], "last_used": "Default",
        }}));
        assert!(without("", "app-web-x").is_none() && without("[]", "app-web-x").is_none());
    }
}
