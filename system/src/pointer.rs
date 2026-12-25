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
    menu: Menu,
}

/// What a press on a touchpad must be to open the menu of a thing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Menu {
    /// As the touchpad was made. Nobody has chosen anything.
    #[default]
    Standard,
    Fingers,
    RightCorner,
    LeftCorner,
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
            menu: match value["menu"].as_str() {
                Some("") => Menu::Standard,
                Some("fingers") => Menu::Fingers,
                Some("right") => Menu::RightCorner,
                Some("left") => Menu::LeftCorner,
                _ => return Err("Unknown request".into()),
            },
        })
    }

    /// The part of rc.xml. Everything is named each time, because the compositor keeps what is
    /// left out as it was.
    pub fn settings(&self) -> String {
        let word = |on: bool| if on { "yes" } else { "no" };
        let device = |category: &str, device: &Device, left_handed: bool, more: String| {
            format!(
                "    <device category=\"{category}\">\n      <pointerSpeed>{:.2}</pointerSpeed>\n      \
                 <scrollFactor>{:.2}</scrollFactor>\n      <naturalScroll>{}</naturalScroll>\n      \
                 <leftHanded>{}</leftHanded>\n{more}    </device>\n",
                device.speed as f64 / 100.0,
                device.scroll as f64 / 100.0,
                word(device.natural),
                word(left_handed),
            )
        };
        let mouse = device("non-touch", &self.mouse, self.left_handed, String::new());
        // The corners change their sides together with the buttons.
        let (method, left_handed) = match self.menu {
            Menu::Standard => (None, self.left_handed),
            Menu::Fingers => (Some("clickfinger"), self.left_handed),
            Menu::RightCorner => (Some("buttonAreas"), false),
            Menu::LeftCorner => (Some("buttonAreas"), true),
        };
        let method = method.map(|name| format!("      <clickMethod>{name}</clickMethod>\n")).unwrap_or_default();
        let touchpad = device("touchpad", &self.touchpad, left_handed, format!("      <tap>{}</tap>\n{method}", word(self.tap)));
        format!("  <libinput>\n{mouse}{touchpad}  </libinput>")
    }
}

/// udev notes in a file what kind of device it found.
fn is_kind(notes: &str, kind: &str) -> bool {
    notes.lines().any(|line| line.strip_prefix("E:ID_INPUT_").is_some_and(|line| line.strip_suffix("=1") == Some(kind)))
}

/// Whether there is a touchpad and a touch screen, and how the touchpad opens menus before anybody
/// has chosen: those of Apple have no corners.
pub fn connected() -> Answer<Value> {
    let (mut touchpad, mut screen, mut fingers) = (false, false, false);
    for event in fs::read_dir("/sys/class/input").into_iter().flatten().flatten() {
        let Ok(number) = fs::read_to_string(event.path().join("dev")) else { continue };
        let Ok(notes) = fs::read_to_string(format!("/run/udev/data/c{}", number.trim())) else { continue };
        screen |= is_kind(&notes, "TOUCHSCREEN");
        if is_kind(&notes, "TOUCHPAD") {
            touchpad = true;
            let maker = fs::read_to_string(event.path().join("device/id/vendor")).unwrap_or_default();
            fingers |= ["05ac", "004c"].contains(&maker.trim());
        }
    }
    Ok(json!({ "touchpad": touchpad, "screen": screen, "standard": if fingers { "fingers" } else { "right" } }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked() -> Value {
        json!({
            "leftHanded": true, "tap": false, "menu": "",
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
        assert!(is_kind("I:123\nE:ID_INPUT=1\nE:ID_INPUT_TOUCHPAD=1\n", "TOUCHPAD"));
        assert!(!is_kind("E:ID_INPUT_MOUSE=1\nE:ID_INPUT_TOUCHPAD_INTEGRATION=internal\n", "TOUCHPAD"));
        assert!(is_kind("E:ID_INPUT_TOUCHSCREEN=1", "TOUCHSCREEN") && !is_kind("E:ID_INPUT_TOUCHSCREEN=1", "TOUCHPAD"));
    }

    #[test]
    fn a_touchpad_opens_menus_with_fingers_or_in_a_corner() {
        let settings = |menu: &str| {
            let mut wish = asked();
            wish["menu"] = menu.into();
            Pointer::read(&wish).map(|pointer| pointer.settings())
        };
        // The mouse stays for the left hand, whatever the touchpad does.
        for (menu, left, method) in [("", 2, None), ("fingers", 2, Some("clickfinger")), ("right", 1, Some("buttonAreas")), ("left", 2, Some("buttonAreas"))] {
            let text = settings(menu).unwrap();
            assert_eq!(text.matches("<leftHanded>yes").count(), left, "{menu}");
            assert_eq!(text.matches("<clickMethod>").count(), usize::from(method.is_some()));
            assert!(method.is_none_or(|method| text.contains(&format!("<clickMethod>{method}</clickMethod>\n    </device>"))));
        }
        assert!(settings("middle").is_err());
    }
}
