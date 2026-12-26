//! The answers of the user, checked before anything happens.

use crate::people::{good_name, good_user};
use crate::recovery_key::{looks_like_one, Key};
use crate::run::Answer;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Erases the disk.
    Whole,
    /// Uses only space that belongs to no partition.
    Beside,
    /// Goes into the partition of Windows, which stays, smaller, until somebody says that it can go.
    Replace,
}

/// Holds the password and the recovery key, so it has no `Debug` that could bring it into a log.
#[derive(Clone)]
pub struct Request {
    pub disk: String,
    pub size: u64,
    pub state: String,
    pub removable: bool,
    pub mode: Mode,
    /// The number of the partition of Windows, only in `Mode::Replace`.
    pub windows: u32,
    /// What moves to the new system, see moving.rs.
    pub moving: Value,
    pub name: String,
    pub user: String,
    pub password: String,
    pub encrypt: bool,
    /// Always there with encryption, and never without it.
    pub key: Option<Key>,
    pub zone: String,
    pub layouts: Vec<String>,
    pub host: String,
    pub language: String,
    pub region: String,
    /// What makes the computer easier to use, from `HELPS`.
    pub helps: Vec<String>,
    /// Whether updates and drivers are loaded before the first start.
    pub updates: bool,
}

/// Layouts that can write the letters of a password, and those that cannot.
const LATIN: [&str; 8] = ["us", "gb", "fr", "de", "es", "tr", "it", "pt"];
const OTHER: [&str; 3] = ["ara", "eg", "ru"];
const LAYOUT_LIST: &str = "/usr/share/X11/xkb/rules/base.lst";
/// The same names as in shell/src/data/first-start.js.
const HELPS: [&str; 8] = ["large-text", "contrast", "large-pointer", "reader", "keyboard", "sticky", "still", "mono"];
pub const SHORTEST_PASSWORD: usize = 8;

/// The question at the start of the computer knows only the letters of English keyboards.
fn good_password(password: &str) -> Answer<()> {
    if password.len() < SHORTEST_PASSWORD {
        return Err(format!("The password must have at least {SHORTEST_PASSWORD} characters"));
    }
    if password.len() > 128 || !password.bytes().all(|letter| (b' '..=b'~').contains(&letter)) {
        return Err("The password may contain only English letters, numbers and symbols, and at most 128 characters".into());
    }
    if looks_like_one(password) {
        return Err("The password resembles a recovery key. Choose a different one".into());
    }
    Ok(())
}

fn good_host(host: &str) -> Answer<()> {
    let good = (1..=63).contains(&host.len())
        && !host.starts_with('-')
        && !host.ends_with('-')
        && host.bytes().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-');
    if good { Ok(()) } else { Err("The computer name may contain only lowercase English letters, numbers and dashes".into()) }
}

/// Such as "ar" or "pt-br". The shell stays in English when it has no file for it.
fn good_language(language: &str) -> bool {
    (2..=8).contains(&language.len()) && language.bytes().all(|letter| letter.is_ascii_lowercase() || letter == b'-')
}

fn good_zone(zone: &str) -> bool {
    zone.len() < 64
        && zone.split('/').all(|part| {
            part.starts_with(|letter: char| letter.is_ascii_uppercase())
                && part.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"_+-".contains(&letter))
        })
}

/// Settings knows all other layouts of the system, such as "cz" or "us(dvorak)". They work too, but
/// behind "us". A line of the list is "  cz  Czech", or "  dvorak  us: English (Dvorak)".
fn is_listed(id: &str, list: &str) -> bool {
    let (name, variant) = id.strip_suffix(')').and_then(|id| id.split_once('(')).unwrap_or((id, ""));
    let mut part = "";
    list.lines().any(|line| {
        if let Some(name) = line.strip_prefix("! ") {
            part = name.trim();
            return false;
        }
        let Some((first, text)) = line.trim().split_once(char::is_whitespace) else { return false };
        match part {
            "layout" => variant.is_empty() && first == name,
            "variant" => !variant.is_empty() && first == variant && text.trim().split_once(':').is_some_and(|(layout, _)| layout == name),
            _ => false,
        }
    })
}

/// Puts a layout with English letters first, because the password is typed with the first one.
fn order_layouts(layouts: &[String]) -> Answer<Vec<String>> {
    let list = std::fs::read_to_string(LAYOUT_LIST).unwrap_or_default();
    let known = |name: &String| LATIN.contains(&name.as_str()) || OTHER.contains(&name.as_str()) || is_listed(name, &list);
    if layouts.is_empty() || layouts.len() > 4 || !layouts.iter().all(known) {
        return Err("Unknown keyboard layout".into());
    }
    let mut ordered: Vec<String> = Vec::new();
    let latin = layouts.iter().filter(|name| LATIN.contains(&name.as_str()));
    let other = layouts.iter().filter(|name| !LATIN.contains(&name.as_str()));
    for name in latin.chain(other) {
        if !ordered.contains(name) {
            ordered.push(name.clone());
        }
    }
    if !LATIN.contains(&ordered[0].as_str()) {
        ordered.insert(0, "us".into());
        ordered.truncate(4);
    }
    Ok(ordered)
}

impl Request {
    /// `taken` are the names of users and groups that the system has already.
    pub fn read(value: &Value, taken: &[String]) -> Answer<Self> {
        let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
        let flag = |key: &str| value[key].as_bool();
        // Nobody erases a disk by leaving something out.
        if flag("confirmed") != Some(true) {
            return Err("The change of the disk was not confirmed".into());
        }
        let mode = match value["mode"].as_str() {
            Some("whole") => Mode::Whole,
            Some("beside") => Mode::Beside,
            Some("replace") => Mode::Replace,
            _ => return Err("Unknown type of installation".into()),
        };
        let encrypt = flag("encrypt").ok_or("The choice about disk encryption is missing")?;
        let layouts: Vec<String> =
            value["layouts"].as_array().into_iter().flatten().filter_map(|name| name.as_str().map(str::to_owned)).collect();
        let request = Request {
            disk: text("disk"),
            size: value["size"].as_u64().unwrap_or(0),
            state: text("state"),
            removable: flag("removable").unwrap_or(false),
            mode,
            windows: value["windows"].as_u64().and_then(|number| number.try_into().ok()).unwrap_or(0),
            moving: value["moving"].clone(),
            name: text("name").trim().to_owned(),
            user: text("user"),
            password: text("password"),
            encrypt,
            key: if encrypt { Some(Key::read(&text("key"))?) } else { None },
            zone: text("zone"),
            layouts: order_layouts(&layouts)?,
            host: text("host"),
            language: text("language"),
            region: text("region"),
            helps: value["helps"].as_array().into_iter().flatten().filter_map(|name| name.as_str().map(str::to_owned)).collect(),
            updates: flag("updates").unwrap_or(false),
        };
        if request.disk.is_empty() || request.size == 0 || request.state.is_empty() {
            return Err("No disk was chosen".into());
        }
        if request.mode == Mode::Replace && request.windows == 0 {
            return Err("The partition of Windows was not chosen".into());
        }
        good_name(&request.name)?;
        good_user(&request.user, taken)?;
        good_password(&request.password)?;
        good_host(&request.host)?;
        if !good_zone(&request.zone) {
            return Err("Unknown time zone".into());
        }
        if !good_language(&request.language) {
            return Err("Unknown language".into());
        }
        if request.region.len() != 2 || !request.region.bytes().all(|letter| letter.is_ascii_uppercase()) {
            return Err("Unknown region".into());
        }
        if !request.helps.iter().all(|help| HELPS.contains(&help.as_str())) {
            return Err("Unknown setting".into());
        }
        Ok(request)
    }
}

/// The names in files such as /etc/passwd and /etc/group.
pub fn names_in(text: &str) -> Vec<String> {
    text.lines().filter_map(|line| line.split(':').next()).filter(|name| !name.is_empty()).map(str::to_owned).collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    pub fn sample() -> Value {
        json!({
            "ask": "start", "disk": "id:ata-sample", "size": 500_000_000_000u64, "state": "abc", "mode": "whole",
            "confirmed": true, "name": "Mona Adel", "user": "mona", "password": "correct horse", "encrypt": true,
            "key": Key::new().ok().unwrap().shown(), "zone": "Africa/Cairo", "layouts": ["ara", "us"], "language": "ar", "region": "EG", "helps": ["large-text"], "host": "universal-os",
        })
    }

    fn with(key: &str, value: Value) -> Answer<Request> {
        let mut request = sample();
        request[key] = value;
        Request::read(&request, &["root".into(), "audio".into()])
    }

    #[test]
    fn a_whole_request_is_read() {
        let request = with("ask", "start".into()).ok().unwrap();
        assert_eq!((request.user.as_str(), request.mode, request.encrypt), ("mona", Mode::Whole, true));
        assert_eq!(request.layouts, ["us", "ara"], "the password is typed with the first layout");
        assert!(!request.removable);
    }

    #[test]
    fn nothing_starts_without_a_confirmation() {
        for value in [json!(false), Value::Null, json!("true"), json!(1)] {
            assert!(with("confirmed", value).is_err());
        }
        assert!(with("mode", "all".into()).is_err());
        assert!(with("mode", Value::Null).is_err());
        assert!(with("mode", "replace".into()).err().unwrap().contains("partition of Windows"));
        assert!(with("encrypt", Value::Null).is_err());
        assert!(with("disk", "".into()).is_err());
        assert!(with("size", 0.into()).is_err());
        assert!(with("state", Value::Null).is_err());
    }

    #[test]
    fn names_of_users_are_checked() {
        for good in ["mona", "m", "mona-2", &"a1234567890123456789012345678901"[..31]] {
            assert!(with("user", good.into()).is_ok(), "{good}");
        }
        let long = "a".repeat(32);
        for bad in ["", "Mona", "2mona", "-mona", "mona-", "mona adel", "mona:0", "../mona", "منى", "root", "audio", "live", &long] {
            assert!(with("user", bad.into()).is_err(), "{bad}");
        }
    }

    #[test]
    fn full_names_can_have_any_letters() {
        for good in ["Mona Adel", "منى عادل", "O'Neill", "Zoë"] {
            assert!(with("name", good.into()).is_ok(), "{good}");
        }
        for bad in ["", "  ", "a:b", "a,b", "a\nb", "a\"b"] {
            assert!(with("name", bad.into()).is_err(), "{bad}");
        }
    }

    #[test]
    fn passwords_can_be_typed_at_the_start() {
        assert!(with("password", "a: b\\\"'$#!".into()).is_ok());
        for bad in ["", "short", "كلمة سر طويلة", "two\nlines here", "tab\tinside it"] {
            assert!(with("password", bad.into()).is_err());
        }
        assert!(with("password", "a".repeat(129).into()).is_err());
    }

    #[test]
    fn an_encrypted_disk_always_has_a_recovery_key() {
        let key = Key::new().ok().unwrap();
        assert!(with("key", key.shown().into()).ok().unwrap().key.is_some_and(|read| read.shown() == key.shown()));
        for bad in [Value::Null, "".into(), "BCDEF".into(), key.shown()[1..].into()] {
            assert!(with("key", bad).is_err());
        }
        assert!(with("password", key.shown().into()).is_err());
        assert!(with("encrypt", false.into()).ok().unwrap().key.is_none());
    }

    #[test]
    fn places_keyboards_and_computer_names_are_checked() {
        assert!(with("zone", "UTC".into()).is_ok());
        for bad in ["", "../../etc/passwd", "Africa/", "Africa/Cairo x"] {
            assert!(with("zone", bad.into()).is_err(), "{bad}");
        }
        assert_eq!(with("layouts", json!(["ara"])).ok().unwrap().layouts, ["us", "ara"]);
        assert_eq!(with("layouts", json!(["ru", "de", "de"])).ok().unwrap().layouts, ["de", "ru"]);
        for bad in [json!([]), json!(["xx"]), json!(["us\nX=1"]), json!(["us", "fr", "de", "es", "tr"])] {
            assert!(with("layouts", bad).is_err());
        }
        let list = "! layout\n  cz              Czech\n! variant\n  dvorak          us: English (Dvorak)\n! option\n  grp                  Switching\n";
        assert!(is_listed("cz", list) && is_listed("us(dvorak)", list));
        for bad in ["us", "grp", "cz(dvorak)", "dvorak", "layout", "!", "", "us(dvorak", "us(dvorak)\nX=1"] {
            assert!(!is_listed(bad, list), "{bad}");
        }
        for bad in ["", "-a", "a-", "My PC", "a.b"] {
            assert!(with("host", bad.into()).is_err(), "{bad}");
        }
        for (key, bad) in [("language", "../ar"), ("language", ""), ("region", "eg"), ("region", "EGY")] {
            assert!(with(key, bad.into()).is_err(), "{key} {bad}");
        }
        assert!(with("helps", json!(["large-text", "rm"])).is_err());
        assert!(with("helps", Value::Null).ok().unwrap().helps.is_empty());
        assert!(with("updates", true.into()).ok().unwrap().updates);
        assert!(!with("updates", Value::Null).ok().unwrap().updates);
    }

    #[test]
    fn names_are_read_from_the_lists_of_the_system() {
        assert_eq!(names_in("root:x:0:0::/root:/bin/bash\n\naudio:x:29:\n"), ["root", "audio"]);
    }
}
