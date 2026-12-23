//! The mouse and the touchpad: what is connected, and their settings for the compositor.

use crate::run::Answer;
use serde_json::{json, Value};
use std::fs;

/// Only numbers and switches, so nothing from the page can end up in the settings as text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pointer {
    left_handed: bool,
    mouse: Device,
    touchpad: Device,
    tap: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Device {
    /// -100 to 100. 0 is what the driver finds good.
    speed: i64,
    /// In percent.
    scroll: i64,
    natural: bool,
}

impl Pointer {
    pub fn read(value: &Value) -> Answer<Self> {
        let flag = |value: &Value| value.as_bool().ok_or("Unknown request");
        let device = |value: &Value| -> Answer<Device> {
            let number = |key: &str, least: i64, most: i64| {
                value[key].as_i64().filter(|number| (least..=most).contains(number)).ok_or("Unknown request")
            };
            Ok(Device { speed: number("speed", -100, 100)?, scroll: number("scroll", 25, 400)?, natural: flag(&value["natural"])? })
        };
        Ok(Pointer {
            left_handed: flag(&value["leftHanded"])?,
            mouse: device(&value["mouse"])?,
            touchpad: device(&value["touchpad"])?,
            tap: flag(&value["tap"])?,
        })
    }

    /// The part of rc.xml. Everything is named each time, because the compositor keeps what is
    /// left out as it was.
    pub fn settings(&self) -> String {
        let word = |on: bool| if on { "yes" } else { "no" };
        let device = |category: &str, device: &Device, more: String| {
            format!(
                "    <device category=\"{category}\">\n      <pointerSpeed>{:.2}</pointerSpeed>\n      \
                 <scrollFactor>{:.2}</scrollFactor>\n      <naturalScroll>{}</naturalScroll>\n      \
                 <leftHanded>{}</leftHanded>\n{more}    </device>\n",
                device.speed as f64 / 100.0,
                device.scroll as f64 / 100.0,
                word(device.natural),
                word(self.left_handed),
            )
        };
        let mouse = device("non-touch", &self.mouse, String::new());
        let touchpad = device("touchpad", &self.touchpad, format!("      <tap>{}</tap>\n", word(self.tap)));
        format!("  <libinput>\n{mouse}{touchpad}  </libinput>")
    }
}

/// udev notes in this file what kind of device it found.
fn is_touchpad(notes: &str) -> bool {
    notes.lines().any(|line| line == "E:ID_INPUT_TOUCHPAD=1")
}

pub fn connected() -> Answer<Value> {
    let events = fs::read_dir("/sys/class/input").into_iter().flatten().flatten();
    let touchpad = events.filter_map(|event| fs::read_to_string(event.path().join("dev")).ok()).any(|number| {
        fs::read_to_string(format!("/run/udev/data/c{}", number.trim())).is_ok_and(|notes| is_touchpad(&notes))
    });
    Ok(json!({ "touchpad": touchpad }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked() -> Value {
        json!({
            "leftHanded": true, "tap": false,
            "mouse": { "speed": -35, "scroll": 100, "natural": false },
            "touchpad": { "speed": 20, "scroll": 150, "natural": true },
        })
    }

    #[test]
    fn settings_are_written_for_both_devices() {
        let text = Pointer::read(&asked()).unwrap().settings();
        for part in [
            "<device category=\"non-touch\">\n      <pointerSpeed>-0.35</pointerSpeed>\n      <scrollFactor>1.00</scrollFactor>",
            "<device category=\"touchpad\">\n      <pointerSpeed>0.20</pointerSpeed>\n      <scrollFactor>1.50</scrollFactor>",
            "<naturalScroll>yes</naturalScroll>\n      <leftHanded>yes</leftHanded>\n      <tap>no</tap>",
        ] {
            assert!(text.contains(part), "{part} is not in {text}");
        }
    }

    #[test]
    fn only_numbers_and_switches_are_accepted() {
        for (device, key, value) in [("mouse", "speed", json!(101)), ("mouse", "scroll", json!("1</a>")), ("touchpad", "natural", json!("yes"))] {
            let mut wrong = asked();
            wrong[device][key] = value;
            assert!(Pointer::read(&wrong).is_err(), "{device} {key}");
        }
        assert!(Pointer::read(&Value::Null).is_err());
    }

    #[test]
    fn a_touchpad_is_found_in_the_notes_of_udev() {
        assert!(is_touchpad("I:123\nE:ID_INPUT=1\nE:ID_INPUT_TOUCHPAD=1\n"));
        assert!(!is_touchpad("E:ID_INPUT_MOUSE=1\nE:ID_INPUT_TOUCHPAD_INTEGRATION=internal\n"));
    }
}
