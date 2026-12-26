//! The Terminal app: starting it, and what it is told. The app itself is in the folder terminal/ and
//! reads its settings again whenever they change, see terminal/look.py.

use crate::defaults;
use crate::files::home;
use crate::run::{start, Answer};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::{fs, io};

pub const PROGRAM: &str = "/usr/libexec/universal-os/terminal";
/// Before, the terminal was "foot". Whoever has it can go on with it.
pub const BEFORE: &str = "/usr/bin/foot";
pub const ENTRY: &str = "universal-os-terminal.desktop";

fn file() -> PathBuf {
    home().join(".config/universal-os/terminal.json")
}

/// A script runs as the program that reads it, so its name is only in the line it was started with.
pub fn is_it(program: &Path, line: &str) -> bool {
    let is_script = || line.split('\0').skip(1).take(3).any(|word| word == PROGRAM);
    program == Path::new(BEFORE) || (program.to_str().is_some_and(|name| name.starts_with("/usr/bin/python3")) && is_script())
}

/// Only what can be right. The app checks it once more.
fn read(wish: &Value) -> Value {
    let given = &wish["look"];
    let number = |key: &str, least: f64, most: f64| given[key].as_f64().filter(|value| (least..=most).contains(value)).map(|value| json!(value));
    let text = |key: &str, good: fn(&str) -> bool| given[key].as_str().filter(|text| good(text)).map(|text| json!(text));
    let is_family = |name: &str| !name.is_empty() && name.len() <= 200 && !name.contains(',') && !name.chars().any(char::is_control);
    let is_color = |name: &str| name.len() == 7 && name.starts_with('#') && name[1..].bytes().all(|letter| letter.is_ascii_hexdigit());
    let parts = [
        ("family", text("family", is_family)),
        ("size", number("size", 6.0, 48.0)),
        ("weight", number("weight", 100.0, 900.0)),
        ("spacing", number("spacing", 0.0, 20.0)),
        ("color", text("color", is_color)),
        ("italic", given["italic"].as_bool().filter(|is_on| *is_on).map(Value::from)),
    ];
    let look: Map<String, Value> = parts.into_iter().filter_map(|(key, value)| Some((key.to_owned(), value?))).collect();
    let is_language = |id: &&str| (2..=8).contains(&id.len()) && id.bytes().all(|letter| letter.is_ascii_lowercase() || letter == b'-');
    json!({ "language": wish["language"].as_str().filter(is_language).unwrap_or("en"), "again": wish["again"] == true, "look": look })
}

fn write(file: &Path, wish: &Value) -> io::Result<()> {
    let text = read(wish).to_string();
    if fs::read_to_string(file).is_ok_and(|old| old == text) {
        return Ok(());
    }
    fs::create_dir_all(file.parent().unwrap_or(file))?;
    crate::safe::write(file, text.as_bytes(), 0o600)
}

fn open(words: &[&str]) -> Answer<Value> {
    if !defaults::open_terminal().unwrap_or(false) {
        start(PROGRAM, words)?;
    }
    Ok(Value::Null)
}

pub fn launch() -> Answer<Value> {
    open(&[])
}

/// Opens it in a folder.
pub fn open_in(folder: &str) -> Answer<Value> {
    match defaults::terminal() {
        Some(entry) => start("env", &[&format!("--chdir={folder}"), "gio", "launch", &entry])?,
        None => start(PROGRAM, &[&format!("--folder={folder}")])?,
    }
    Ok(Value::Null)
}

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    match name {
        "terminal.set" => write(&file(), args.first().unwrap_or(&Value::Null)).map(|()| Value::Null).map_err(|error| error.to_string()),
        // With the tabs from before the restart.
        "terminal.again" => open(&["--again"]),
        _ => Err(format!("Unknown request: {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terminal_is_known_by_its_line() {
        let python = Path::new("/usr/bin/python3.13");
        assert!(is_it(python, "/usr/bin/python3\0-I\0/usr/libexec/universal-os/terminal\0--again\0"));
        assert!(is_it(Path::new(BEFORE), "foot\0"));
        assert!(!is_it(python, "python3\0/home/a/game.py\0"));
        assert!(!is_it(Path::new("/usr/bin/cat"), "cat\0/usr/libexec/universal-os/terminal\0"));
    }

    #[test]
    fn only_good_settings_are_written() {
        let wish = json!({ "language": "ar", "again": true, "look": { "family": "DejaVu Sans Mono", "size": 14, "color": "#00ff00", "italic": true, "underline": true } });
        assert_eq!(read(&wish), json!({ "language": "ar", "again": true, "look": { "family": "DejaVu Sans Mono", "size": 14.0, "color": "#00ff00", "italic": true } }));
        let bad = json!({ "language": "../ar", "again": "yes", "look": { "family": "a,b", "size": 900, "weight": "x", "color": "#ü0000", "spacing": -3 } });
        assert_eq!(read(&bad), json!({ "language": "en", "again": false, "look": {} }));
        assert_eq!(read(&Value::Null)["look"], json!({}));
    }

    #[test]
    fn the_file_is_there_afterwards() {
        let folder = std::env::temp_dir().join(format!("uos-terminal-{}", std::process::id()));
        let file = folder.join("a/terminal.json");
        write(&file, &json!({ "again": true })).unwrap();
        write(&file, &json!({ "again": true })).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), r#"{"again":true,"language":"en","look":{}}"#);
        fs::remove_dir_all(folder).unwrap();
    }
}
