//! Places the windows of real apps: on a half or a third of the screen, on another display, on top
//! of the others, or on another desktop.
//!
//! No program can ask labwc for that, only keys can. So its settings get keys that no keyboard has,
//! signs of braille with several dots, and the bridge presses them. The page chooses among names.

use crate::run::Answer;
use crate::virtual_keyboard;
use crate::windows::Windows;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

/// These lines of rc.xml get what this module writes.
pub const KEYS_LINE: &str = "<!-- Keys that place windows";
pub const ZONES_LINE: &str = "<!-- Zones of the screen";
/// As many as spaces.js allows.
const DESKS: u32 = 16;

/// Parts of the free area in percent: x, y, width, height. The names are those of shell/tiling.js.
const ZONES: &[(&str, [u8; 4])] = &[
    ("left", [0, 0, 50, 100]),
    ("right", [50, 0, 50, 100]),
    ("top", [0, 0, 100, 50]),
    ("bottom", [0, 50, 100, 50]),
    ("topLeft", [0, 0, 50, 50]),
    ("topRight", [50, 0, 50, 50]),
    ("bottomLeft", [0, 50, 50, 50]),
    ("bottomRight", [50, 50, 50, 50]),
    ("leftThird", [0, 0, 33, 100]),
    ("middleThird", [33, 0, 34, 100]),
    ("rightThird", [67, 0, 33, 100]),
    ("leftTwoThirds", [0, 0, 67, 100]),
    ("rightTwoThirds", [33, 0, 67, 100]),
];

/// What else can be done with the window in front, in the words of labwc.
const ACTS: &[(&str, &str)] = &[
    ("fill", r#"<action name="Maximize" />"#),
    ("restore", r#"<action name="UnSnap" />"#),
    ("center", r#"<action name="UnSnap" /><action name="AutoPlace" policy="center" />"#),
    ("on-top", r#"<action name="ToggleAlwaysOnTop" />"#),
    ("display-left", r#"<action name="MoveToOutput" direction="left" wrap="yes" />"#),
    ("display-right", r#"<action name="MoveToOutput" direction="right" wrap="yes" />"#),
    ("display-up", r#"<action name="MoveToOutput" direction="up" wrap="yes" />"#),
    ("display-down", r#"<action name="MoveToOutput" direction="down" wrap="yes" />"#),
];

/// Sides where labwc puts a window that was dragged to the edge.
const EDGES: [(&str, &str); 4] = [("left", "left"), ("right", "right"), ("up", "top"), ("down", "bottom")];

/// The name of the key with this number, from 1 to 255.
fn sign(number: u32) -> String {
    let dots = (0..8).filter(|bit| number >> bit & 1 != 0).map(|bit| char::from(b'1' + bit));
    format!("braille_dots_{}", dots.collect::<String>())
}

/// Every key in one row: asking, the zones, the acts, showing a desktop, sending to one.
fn number_of(name: &str) -> Option<u32> {
    if name == "where" {
        return Some(1);
    }
    let names = ZONES.iter().map(|(name, _)| *name).chain(ACTS.iter().map(|(name, _)| *name));
    names.zip(2..).find(|(other, _)| *other == name).map(|(_, number)| number)
}

#[derive(Clone, Copy)]
enum To {
    /// Go to the desktop.
    Show = 64,
    /// The window in front goes there.
    Send = 96,
    /// All windows of the desktop that is shown go there, and the user too.
    Merge = 128,
}

fn desk_key(desk: u32, to: To) -> u32 {
    to as u32 + desk
}

fn keybind(number: u32, actions: &str) -> String {
    format!("    <keybind key=\"{}\">{actions}</keybind>\n", sign(number))
}

/// Tells in which zone the window in front is, with one more key for the bridge.
fn where_actions() -> String {
    let tell = |zone: &str| format!(r#"<action name="Execute" command="/usr/libexec/universal-os/bridge --key zone-{zone}" />"#);
    let when = |query: String, zone: &str| format!(r#"<action name="If"><query {query} /><then>{}</then></action>"#, tell(zone));
    let mut actions: String = ZONES.iter().map(|(name, _)| when(format!(r#"tiled_region="{name}""#), name)).collect();
    actions.extend(EDGES.iter().map(|(edge, zone)| when(format!(r#"tiled="{edge}""#), zone)));
    let edges: String = EDGES.iter().map(|(edge, _)| format!(r#"<query tiled="{edge}" />"#)).collect();
    actions + &format!(r#"<action name="If"><query tiled_region="*" />{edges}<else>{}</else></action>"#, tell("none"))
}

pub fn keybinds() -> String {
    let mut lines = keybind(1, &where_actions());
    for (name, _) in ZONES {
        lines += &keybind(number_of(name).unwrap_or(0), &format!(r#"<action name="SnapToRegion" region="{name}" />"#));
    }
    for (name, action) in ACTS {
        lines += &keybind(number_of(name).unwrap_or(0), action);
    }
    for desk in 1..=DESKS {
        let show = format!(r#"<action name="GoToDesktop" to="Desk {desk}" wrap="no" />"#);
        let send = format!(r#"<action name="SendToDesktop" to="Desk {desk}" follow="no" />"#);
        let merge = format!(r#"<action name="ForEach"><query desktop="current" /><then>{send}</then></action>{show}"#);
        lines += &keybind(desk_key(desk, To::Show), &show);
        lines += &keybind(desk_key(desk, To::Send), &send);
        lines += &keybind(desk_key(desk, To::Merge), &merge);
    }
    lines
}

pub fn zones() -> String {
    let zone = |(name, [x, y, width, height]): &(&str, [u8; 4])| {
        format!("    <region name=\"{name}\" x=\"{x}%\" y=\"{y}%\" width=\"{width}%\" height=\"{height}%\" />\n")
    };
    let names: String = (1..=DESKS).map(|desk| format!("<name>Desk {desk}</name>")).collect();
    format!(
        "  <regions>\n{}  </regions>\n  <desktops><popupTime>0</popupTime><names>{names}</names></desktops>\n",
        ZONES.iter().map(zone).collect::<String>()
    )
}

/* ---------- What is known ---------- */

struct Known {
    /// The desktop that is shown.
    desk: u32,
    /// The desktops of windows, by the number of the window.
    desks: BTreeMap<u32, u32>,
    on_top: BTreeSet<u32>,
}

static KNOWN: Mutex<Known> = Mutex::new(Known { desk: 1, desks: BTreeMap::new(), on_top: BTreeSet::new() });
/// Who waits for the answer of the compositor.
static ASKED: Mutex<Option<Sender<String>>> = Mutex::new(None);
static ONE_BY_ONE: Mutex<()> = Mutex::new(());

/// The desktop of a window. New ones open on the one that is shown, and labwc goes to the desktop
/// of a window that gets the focus.
pub fn desk_of(window: u32, is_active: bool) -> u32 {
    let mut known = KNOWN.lock().unwrap();
    let shown = known.desk;
    let desk = *known.desks.entry(window).or_insert(shown);
    if is_active && !known.on_top.contains(&window) {
        known.desk = desk;
    }
    desk
}

pub fn is_on_top(window: u32) -> bool {
    KNOWN.lock().unwrap().on_top.contains(&window)
}

pub fn is_shown(window: u32) -> bool {
    let known = KNOWN.lock().unwrap();
    known.on_top.contains(&window) || known.desks.get(&window).is_none_or(|desk| *desk == known.desk)
}

pub fn forget(window: u32) {
    let mut known = KNOWN.lock().unwrap();
    known.desks.remove(&window);
    known.on_top.remove(&window);
}

/* ---------- What the page asks for ---------- */

fn press(number: u32) -> Answer<()> {
    virtual_keyboard::press_named(&[], &sign(number))
}

/// The answer comes as a key named "zone-…". Returns whether the name was one.
pub fn heard(name: &str) -> bool {
    let Some(zone) = name.strip_prefix("zone-") else { return false };
    if let Some(asked) = ASKED.lock().unwrap().take() {
        let _ = asked.send(zone.to_owned());
    }
    true
}

/// The zone of a window: one of the names above, "fill", or "none".
pub fn zone(windows: &Windows, window: u32) -> Answer<Value> {
    let _turn = ONE_BY_ONE.lock().unwrap();
    windows.bring(window)?;
    if windows.is_maximized(window) {
        return Ok("fill".into());
    }
    let (sender, receiver) = channel();
    *ASKED.lock().unwrap() = Some(sender);
    press(1)?;
    let zone = receiver.recv_timeout(Duration::from_millis(700));
    *ASKED.lock().unwrap() = None;
    Ok(zone.unwrap_or_else(|_| "none".into()).into())
}

/// Puts a window into a zone, or does one of the acts with it.
pub fn place(windows: &Windows, window: u32, name: &str) -> Answer<Value> {
    let number = number_of(name).filter(|number| *number > 1).ok_or("Unknown request")?;
    let _turn = ONE_BY_ONE.lock().unwrap();
    windows.bring(window)?;
    press(number)?;
    if name == "on-top" {
        let mut known = KNOWN.lock().unwrap();
        if !known.on_top.remove(&window) {
            known.on_top.insert(window);
        }
    }
    Ok(Value::Null)
}

/// Shows another desktop. The shell comes along and lies over its windows until the page asks for
/// them, see `Windows::back`.
pub fn show_desk(desk: u32) -> Answer<Value> {
    if !(1..=DESKS).contains(&desk) {
        return Err("Unknown desktop".into());
    }
    let _turn = ONE_BY_ONE.lock().unwrap();
    press(desk_key(desk, To::Show))?;
    KNOWN.lock().unwrap().desk = desk;
    Ok(Value::Null)
}

/// Removes a desktop: its windows go to another one, which is shown from then on.
pub fn merge_desk(desk: u32, into: u32) -> Answer<Value> {
    if !(1..=DESKS).contains(&desk) || !(1..=DESKS).contains(&into) || desk == into {
        return Err("Unknown desktop".into());
    }
    show_desk(desk)?;
    let _turn = ONE_BY_ONE.lock().unwrap();
    press(desk_key(into, To::Merge))?;
    let mut known = KNOWN.lock().unwrap();
    known.desks.values_mut().filter(|other| **other == desk).for_each(|other| *other = into);
    known.desk = into;
    Ok(Value::Null)
}

/// Moves a window to another desktop, and stays on this one.
pub fn send(windows: &Windows, window: u32, desk: u32) -> Answer<Value> {
    if !(1..=DESKS).contains(&desk) {
        return Err("Unknown desktop".into());
    }
    let _turn = ONE_BY_ONE.lock().unwrap();
    windows.bring(window)?;
    press(desk_key(desk, To::Send))?;
    // It loses the focus on the way, and until then it counts as being here.
    windows.wait_until_resting(window);
    KNOWN.lock().unwrap().desks.insert(window, desk);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_there_once() {
        let text = keybinds();
        let keys: Vec<_> = text.lines().filter_map(|line| line.split('"').nth(1)).collect();
        assert_eq!(keys.len(), 1 + ZONES.len() + ACTS.len() + 3 * DESKS as usize);
        assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), keys.len());
        assert_eq!((sign(1).as_str(), sign(6).as_str(), sign(255).as_str()), ("braille_dots_1", "braille_dots_23", "braille_dots_12345678"));
        assert_eq!(number_of("where"), Some(1));
        assert!(number_of("left; reboot").is_none());
        assert!(number_of("display-down").unwrap() < desk_key(1, To::Show));
        assert!(desk_key(DESKS, To::Merge) < 256 && desk_key(DESKS, To::Show) < desk_key(1, To::Send));
        assert!(merge_desk(2, 2).is_err() && show_desk(0).is_err() && show_desk(17).is_err());
    }

    #[test]
    fn zones_stay_on_the_screen() {
        for (name, [x, y, width, height]) in ZONES {
            assert!(x + width <= 100 && y + height <= 100 && *width > 0 && *height > 0, "{name}");
        }
        assert_eq!(zones().matches("<region ").count(), ZONES.len());
        assert_eq!(zones().matches("<name>").count(), DESKS as usize);
    }

    #[test]
    fn new_windows_are_on_the_desktop_that_is_shown() {
        assert_eq!(desk_of(900, false), 1);
        KNOWN.lock().unwrap().desks.insert(901, 3);
        assert!(is_shown(900) && !is_shown(901));
        // The compositor went to its desktop.
        assert_eq!(desk_of(901, true), 3);
        assert!(!is_shown(900) && is_shown(901));
        assert_eq!(desk_of(902, false), 3);
        KNOWN.lock().unwrap().desk = 1;
        [900, 901, 902].into_iter().for_each(forget);
        assert!(!heard("left") && heard("zone-left"));
    }
}
