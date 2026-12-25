//! What apps ask to start by themselves. Apps from Flathub write a file into the folder that all
//! Linux desktops know, ~/.config/autostart. What the user chose is a preference of the shell,
//! which also opens Windows, Android, web and own apps.

use crate::files::{home, why};
use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Nobody waits longer for a program that was wanted at the start.
const LONGEST: u64 = 600;
const DELAY: &str = "X-GNOME-Autostart-Delay";

fn folder() -> PathBuf {
    home().join(".config/autostart")
}

/// The value of a key in the first group.
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line.trim() == "[Desktop Entry]";
        } else if let Some(value) = line.strip_prefix(key).filter(|_| inside).and_then(|rest| rest.trim_start().strip_prefix('=')) {
            return Some(value.trim());
        }
    }
    None
}

/// The same text with another value for a key, which is added when it is not there.
fn with(text: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().filter(|line| line.split('=').next().is_none_or(|name| name.trim() != key)).map(str::to_owned).collect();
    let at = lines.iter().position(|line| line.trim() == "[Desktop Entry]").map_or(0, |at| at + 1);
    lines.insert(at, format!("{key}={value}"));
    lines.join("\n") + "\n"
}

fn is_on(text: &str) -> bool {
    field(text, "Hidden") != Some("true") && field(text, "X-GNOME-Autostart-enabled") != Some("false")
}

fn delay(text: &str) -> u64 {
    field(text, DELAY).and_then(|value| value.parse().ok()).unwrap_or(0).min(LONGEST)
}

/// "flatpak run --command=app org.example.App --hidden" belongs to org.example.App.
fn app_of(text: &str) -> Option<&str> {
    if let Some(app) = field(text, "X-Flatpak") {
        return Some(app);
    }
    let mut words = field(text, "Exec")?.split_whitespace();
    if !words.next()?.ends_with("flatpak") || words.next()? != "run" {
        return None;
    }
    words.find(|word| !word.starts_with('-'))
}

fn files() -> Vec<(PathBuf, String)> {
    let entries = fs::read_dir(folder()).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut files: Vec<_> = entries.filter(|path| path.extension().is_some_and(|end| end == "desktop")).filter_map(|path| Some((path.clone(), fs::read_to_string(path).ok()?))).collect();
    files.sort();
    files.retain(|(_, text)| field(text, "Exec").is_some());
    files
}

fn file(name: &str) -> Answer<(PathBuf, String)> {
    files().into_iter().find(|(path, _)| path.file_name().is_some_and(|own| own == name)).ok_or_else(|| "This is not there any more".into())
}

pub fn list() -> Value {
    files().iter().map(|(path, text)| json!({
        "file": path.file_name().and_then(|name| name.to_str()),
        "name": field(text, "Name").unwrap_or("App"),
        "app": app_of(text),
        "on": is_on(text),
        "delay": delay(text),
    })).collect()
}

pub fn change(name: &str, change: &Value) -> Answer<Value> {
    let (path, mut text) = file(name)?;
    if let Some(on) = change["on"].as_bool() {
        text = with(&text, "Hidden", if on { "false" } else { "true" });
        if on && field(&text, "X-GNOME-Autostart-enabled").is_some() {
            text = with(&text, "X-GNOME-Autostart-enabled", "true");
        }
    }
    if let Some(delay) = change["delay"].as_u64() {
        text = with(&text, DELAY, &delay.min(LONGEST).to_string());
    }
    crate::traces::replace(&path, &text).map_err(why)?;
    Ok(Value::Null)
}

/// An app with a limit for files has it here too, whatever its own line says.
fn with_limit(path: &Path) -> Option<PathBuf> {
    let text = crate::app_files::limited_start(&fs::read_to_string(path).ok()?)?;
    let folder = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("universal-os/start");
    fs::create_dir_all(&folder).ok()?;
    let file = folder.join(path.file_name()?);
    fs::write(&file, text).ok()?;
    Some(file)
}

fn begin_one(path: &Path) {
    let limited = with_limit(path);
    let path = limited.as_deref().unwrap_or(path);
    if let Err(reason) = run("gio", &["launch", &path.to_string_lossy()], 30) {
        eprintln!("{} did not start: {reason}", path.display());
    }
}

/// Starts them, once for each time that somebody signs in. Says whether this was that time, so
/// that the shell opens its own ones too, and not again when only the desktop started anew.
pub fn begin() -> Value {
    let Some(mark) = std::env::var_os("XDG_RUNTIME_DIR").map(|folder| PathBuf::from(folder).join("universal-os-started")) else { return false.into() };
    if fs::File::options().write(true).create_new(true).open(mark).is_err() {
        return false.into();
    }
    for (path, text) in files().into_iter().filter(|(_, text)| is_on(text)) {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(delay(&text)));
            begin_one(&path);
        });
    }
    true.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "[Desktop Entry]\nType=Application\nName=Chat\nX-XDP-Autostart=org.example.Chat\nExec=/usr/bin/flatpak run --command=chat org.example.Chat --hidden\n\n[Desktop Action New]\nName=New\nHidden=true\n";

    #[test]
    fn an_app_that_starts_by_itself_is_known() {
        assert_eq!((field(TEXT, "Name"), app_of(TEXT), is_on(TEXT), delay(TEXT)), (Some("Chat"), Some("org.example.Chat"), true, 0));
        assert_eq!(app_of("[Desktop Entry]\nExec=/usr/bin/thing run org.example.Chat\n"), None);
    }

    #[test]
    fn it_can_be_turned_off_and_on_again() {
        let off = with(TEXT, "Hidden", "true");
        assert!(!is_on(&off) && off.contains("[Desktop Action New]"));
        let on = with(&off, "Hidden", "false");
        assert!(is_on(&on));
        assert_eq!(on.matches("Hidden=").count(), 1);
        assert_eq!(delay(&with(&on, DELAY, "9999")), LONGEST);
    }
}
