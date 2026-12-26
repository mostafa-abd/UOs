//! The keyboard on the screen. The program of the lock draws it and presses the keys, see
//! bin/universal-os-lock/keyboard.rs. The bridge tells it which layout is on and what stands on the
//! keys. Nothing runs while it is not shown.

use crate::keyboard;
use crate::keys::Style;
use crate::run::{run_with, Answer};
use crate::xkb;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, OnceLock};

const PROGRAM: &str = "/usr/libexec/universal-os/lock";

struct Shown {
    child: Child,
    words: ChildStdin,
    is_dark: bool,
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);
static ON_CLOSE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// `on_close` hears when the user has closed it with its own button.
pub fn start(on_close: impl Fn() + Send + Sync + 'static) {
    let _ = ON_CLOSE.set(Box::new(on_close));
}

pub fn is_there() -> bool {
    std::path::Path::new(PROGRAM).exists()
}

pub fn show(is_wanted: bool, is_dark: bool) -> Answer<Value> {
    let mut shown = SHOWN.lock().unwrap();
    if !is_wanted {
        end(shown.take());
        return Ok(Value::Null);
    }
    // One that ended by itself is started again.
    if shown.as_mut().is_some_and(|shown| !matches!(shown.child.try_wait(), Ok(None))) {
        end(shown.take());
    }
    match shown.as_mut() {
        Some(shown) => shown.is_dark = is_dark,
        None => {
            if !is_there() {
                return Err("The keyboard on the screen is not included in this version of the system".into());
            }
            let child = Command::new(PROGRAM).arg("--keyboard").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
            let mut child = child.map_err(|error| format!("The keyboard did not start: {error}"))?;
            let (Some(words), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return Err("The keyboard did not start".into()) };
            std::thread::spawn(move || BufReader::new(output).lines().map_while(Result::ok).for_each(|line| hear(&line)));
            *shown = Some(Shown { child, words, is_dark });
        }
    }
    drop(shown);
    changed();
    Ok(Value::Null)
}

/// The desktop is dark now, or light.
pub fn set_dark(is_dark: bool) {
    if let Some(shown) = SHOWN.lock().unwrap().as_mut() {
        shown.is_dark = is_dark;
    }
    changed();
}

/// Without its input it lets go of all keys and ends.
fn end(shown: Option<Shown>) {
    let Some(Shown { mut child, words, .. }) = shown else { return };
    drop(words);
    std::thread::spawn(move || child.wait());
}

fn hear(line: &str) {
    match line {
        "layout" => {
            if let Err(reason) = keyboard::switch(None) {
                eprintln!("The layout did not change: {reason}");
            }
        }
        "close" => {
            let _ = show(false, false);
            if let Some(tell) = ON_CLOSE.get() {
                tell();
            }
        }
        _ => {}
    }
}

/// Another layout is on, or the keyboard has just started.
pub fn changed() {
    let mut shown = SHOWN.lock().unwrap();
    let Some(shown) = shown.as_mut() else { return };
    let on = keyboard::for_screen();
    let (keymap, keys) = match labels(&on.keymap) {
        Ok(layouts) => (on.keymap.as_str(), layouts[on.group].clone()),
        Err(reason) => {
            eprintln!("The keyboard on the screen shows English letters: {reason}");
            ("", Value::Null)
        }
    };
    let news = json!({
        "dark": shown.is_dark, "mac": on.style != Style::Windows, "layout": if on.count > 1 { short(&on.layout) } else { String::new() },
        "group": on.group, "keymap": keymap, "keys": keys,
    });
    if let Err(error) = writeln!(shown.words, "{news}") {
        eprintln!("The keyboard on the screen does not listen: {error}");
    }
}

/// What stands on the keys of each layout of a keymap. The last one is kept.
fn labels(keymap: &str) -> Answer<Value> {
    static LAST: Mutex<(String, Value)> = Mutex::new((String::new(), Value::Null));
    let mut last = LAST.lock().unwrap();
    if last.0 != keymap {
        // In a process of its own, like all that needs this library.
        let text = run_with("/proc/self/exe", &["--labels"], Some(keymap), 5)?;
        *last = (keymap.to_owned(), serde_json::from_str(&text).map_err(|error| error.to_string())?);
    }
    Ok(last.1.clone())
}

/// The work of `bridge --labels`.
pub fn main() -> Answer<()> {
    let text = std::io::read_to_string(std::io::stdin()).map_err(|error| error.to_string())?;
    println!("{}", xkb::labels(&text)?);
    Ok(())
}

/// Two letters for a layout, as in the menu bar.
fn short(id: &str) -> String {
    let name = id.split('(').next().unwrap_or_default();
    match name {
        "us" | "gb" | "au" | "za" | "ie" | "nz" => "EN".into(),
        "ara" | "eg" | "iq" | "sy" | "ma" | "dz" => "AR".into(),
        _ => name.chars().take(2).collect::<String>().to_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_have_short_names() {
        assert_eq!(["us", "us(dvorak)", "ara", "de", "fr(azerty)"].map(short), ["EN", "EN", "AR", "DE", "FR"]);
    }

    #[test]
    fn nothing_is_told_while_it_is_not_shown() {
        changed();
        assert_eq!(show(false, true), Ok(Value::Null));
    }
}
