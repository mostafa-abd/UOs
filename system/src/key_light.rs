//! The light of the keyboard. The kernel shows it as a lamp, and logind changes it for whoever sits
//! at the computer. Its keys work here, without the page, so they also do on a locked screen.
//! systemd remembers the light over a restart.

use crate::run::{run, Answer};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

const LAMPS: &str = "/sys/class/leds";
/// The light before it was turned off with its key, in steps of the lamp.
static BEFORE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, PartialEq)]
struct Lamp {
    name: String,
    now: u64,
    most: u64,
}

fn find(folder: &Path) -> Option<Lamp> {
    let mut names: Vec<String> = fs::read_dir(folder).ok()?.flatten().filter_map(|entry| entry.file_name().into_string().ok()).collect();
    names.sort();
    names.into_iter().filter(|name| name.contains("kbd_backlight")).find_map(|name| {
        let value = |file: &str| fs::read_to_string(folder.join(&name).join(file)).ok()?.trim().parse::<u64>().ok();
        let (now, most) = (value("brightness")?, value("max_brightness").filter(|most| *most > 0)?);
        Some(Lamp { now: now.min(most), most, name })
    })
}

fn set_steps(lamp: &Lamp, value: u64) -> Answer<Value> {
    let value = value.min(lamp.most).to_string();
    let args = [
        "--quiet", "call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto",
        "org.freedesktop.login1.Session", "SetBrightness", "ssu", "leds", &lamp.name, &value,
    ];
    run("busctl", &args, 5).map(|_| Value::Null)
}

/// In percent, or null without such a light.
pub fn state() -> Value {
    find(Path::new(LAMPS)).map_or(Value::Null, |lamp| ((lamp.now * 100 + lamp.most / 2) / lamp.most).into())
}

/// Many keyboards only know two or three steps. A little light is never none.
fn steps(percent: u64, most: u64) -> u64 {
    let percent = percent.min(100);
    if percent == 0 { 0 } else { ((most * percent + 50) / 100).max(1) }
}

pub fn set(percent: u64) -> Answer<Value> {
    let lamp = find(Path::new(LAMPS)).ok_or("This keyboard has no light")?;
    set_steps(&lamp, steps(percent, lamp.most))
}

/// What a key makes of the light, and None for any other key.
fn after(key: &str, now: u64, most: u64, before: u64) -> Option<u64> {
    let step = (most / 10).max(1);
    match key {
        "key-light-up" => Some((now + step).min(most)),
        "key-light-down" => Some(now.saturating_sub(step)),
        "key-light" if now > 0 => Some(0),
        "key-light" => Some(if before > 0 { before.min(most) } else { most }),
        _ => None,
    }
}

/// Returns whether it was one of these keys.
pub fn act(key: &str) -> bool {
    if after(key, 0, 1, 0).is_none() {
        return false;
    }
    let Some(lamp) = find(Path::new(LAMPS)) else { return true };
    let next = after(key, lamp.now, lamp.most, BEFORE.load(Ordering::Relaxed)).unwrap_or(lamp.now);
    if next == 0 && lamp.now > 0 {
        BEFORE.store(lamp.now, Ordering::Relaxed);
    }
    if let Err(reason) = set_steps(&lamp, next) {
        eprintln!("The light of the keyboard was not changed: {reason}");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamp_of_the_keyboard_is_found() {
        let root = std::env::temp_dir().join(format!("uos-key-light-{}", std::process::id()));
        for (name, now, most) in [("input3::capslock", "0", "1"), ("tpacpi::kbd_backlight", "1", "2"), ("tpacpi::power", "1", "1")] {
            fs::create_dir_all(root.join(name)).unwrap();
            fs::write(root.join(name).join("brightness"), format!("{now}\n")).unwrap();
            fs::write(root.join(name).join("max_brightness"), format!("{most}\n")).unwrap();
        }
        let found = find(&root);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, Some(Lamp { name: "tpacpi::kbd_backlight".into(), now: 1, most: 2 }));
        assert_eq!(find(&root), None);
    }

    #[test]
    fn a_slider_fits_a_lamp_with_few_steps() {
        assert_eq!([0, 1, 50, 80, 100, 900].map(|percent| steps(percent, 2)), [0, 1, 1, 2, 2, 2]);
        assert_eq!(steps(50, 255), 128);
        assert_eq!(steps(10, 1), 1);
    }

    #[test]
    fn keys_change_the_light() {
        assert_eq!(after("key-light-up", 1, 3, 0), Some(2));
        assert_eq!(after("key-light-up", 250, 255, 0), Some(255));
        assert_eq!(after("key-light-down", 0, 3, 0), Some(0));
        assert_eq!(after("key-light", 2, 3, 0), Some(0));
        assert_eq!(after("key-light", 0, 3, 2), Some(2));
        assert_eq!(after("key-light", 0, 3, 0), Some(3));
        assert_eq!(after("louder", 1, 3, 0), None);
    }
}
