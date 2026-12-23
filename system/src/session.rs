//! The session around the shell: the settings of the compositor, the keys it passes on,
//! pictures of the screen and messages.

use crate::files::home;
use crate::pointer::Pointer;
use crate::run::{run, Answer};
use serde_json::Value;
use std::fs;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

const TEMPLATE: &str = "/etc/xdg/labwc/rc.xml";
/// Stands in the template where the name of the main display belongs.
const NO_DISPLAY: &str = r#"output="none""#;

/// The display with the menu bar and the dock, when there are several.
#[derive(Clone, PartialEq)]
pub struct MainDisplay {
    pub name: String,
    /// The others show more of the desktop, not the same.
    pub has_neighbours: bool,
}

/// What the shell changes in the settings of the compositor.
struct Look {
    top: u64,
    bottom: u64,
    dark: bool,
    layouts: Vec<String>,
    display: Option<MainDisplay>,
    pointer: Option<Pointer>,
}

static LOOK: Mutex<Look> =
    Mutex::new(Look { top: 28, bottom: 76, dark: false, layouts: Vec::new(), display: None, pointer: None });

/// The folder of this session in memory. Only this user can read it.
pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into())).join("universal-os")
}

fn settings(template: &str, look: &Look) -> String {
    let theme = if look.dark { "Universal-OS-dark" } else { "Universal-OS" };
    let display = look.display.as_ref().filter(|display| display.has_neighbours);
    let display = display.map(|display| format!(r#"output="{}" "#, display.name)).unwrap_or_default();
    let margin = format!(r#"<margin top="{}" bottom="{}" left="0" right="0" {display}/>"#, look.top, look.bottom);
    let pointer = look.pointer.as_ref().map(Pointer::settings);
    let change = |line: &str| match line.trim_start() {
        text if text.starts_with("<margin ") => format!("  {margin}"),
        text if text.starts_with("<libinput />") => pointer.clone().unwrap_or_else(|| line.to_owned()),
        text if text.contains(NO_DISPLAY) => match &look.display {
            Some(display) => line.replace(NO_DISPLAY, &format!(r#"output="{}""#, display.name)),
            None => line.to_owned(),
        },
        text if text.starts_with("<name>Universal-OS") => format!("    <name>{theme}</name>"),
        _ => line.to_owned(),
    };
    template.lines().map(change).collect::<Vec<_>>().join("\n") + "\n"
}

fn apply(look: &Look) -> Answer<Value> {
    let template = fs::read_to_string(TEMPLATE).map_err(|error| error.to_string())?;
    fs::write(folder().join("rc.xml"), settings(&template, look)).map_err(|error| error.to_string())?;
    if !look.layouts.is_empty() {
        let text = format!("XKB_DEFAULT_LAYOUT={}\nXKB_DEFAULT_OPTIONS=grp:alt_shift_toggle\n", look.layouts.join(","));
        fs::write(folder().join("environment"), text).map_err(|error| error.to_string())?;
    }
    if let Some(compositor) = std::env::var("LABWC_PID").ok().and_then(|id| id.parse::<i32>().ok()).filter(|id| *id > 1) {
        unsafe { libc::kill(compositor, libc::SIGHUP) };
    }
    Ok(Value::Null)
}

/// The space at the edges that belongs to the menu bar and the dock.
pub fn set_margins(top: u64, bottom: u64) -> Answer<Value> {
    let mut look = LOOK.lock().unwrap();
    let (top, bottom) = (top.min(200), bottom.min(300));
    if (look.top, look.bottom) == (top, bottom) {
        return Ok(Value::Null);
    }
    (look.top, look.bottom) = (top, bottom);
    apply(&look)
}

/// Light or dark, for the frames of windows and for apps that ask.
pub fn set_dark(dark: bool) -> Answer<Value> {
    let scheme = if dark { "prefer-dark" } else { "prefer-light" };
    let _ = run("gsettings", &["set", "org.gnome.desktop.interface", "color-scheme", scheme], 5);
    let mut look = LOOK.lock().unwrap();
    if look.dark == dark {
        return Ok(Value::Null);
    }
    look.dark = dark;
    apply(&look)
}

/// Keyboard layouts by their short names, such as "us" and "ara".
pub fn set_layouts(layouts: Vec<String>) -> Answer<Value> {
    let good = |name: &String| (2..=12).contains(&name.len()) && name.bytes().all(|letter| letter.is_ascii_lowercase());
    if layouts.is_empty() || layouts.len() > 4 || !layouts.iter().all(good) {
        return Err("Unknown keyboard layout".into());
    }
    let mut look = LOOK.lock().unwrap();
    look.layouts = layouts;
    apply(&look)
}

/// Speed, direction and buttons of the mouse and the touchpad.
pub fn set_pointer(pointer: Pointer) -> Answer<Value> {
    let mut look = LOOK.lock().unwrap();
    if look.pointer.as_ref() == Some(&pointer) {
        return Ok(Value::Null);
    }
    look.pointer = Some(pointer);
    apply(&look)
}

/// Returns true when it was another one before.
pub fn set_main_display(display: Option<MainDisplay>) -> Answer<bool> {
    let good = |name: &str| name.len() <= 40 && name.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'-');
    if display.as_ref().is_some_and(|display| !good(&display.name)) {
        return Err("Unknown display".into());
    }
    let mut look = LOOK.lock().unwrap();
    if look.display == display {
        return Ok(false);
    }
    look.display = display;
    apply(&look).map(|_| true)
}

/* ---------- Keys ---------- */

fn socket() -> PathBuf {
    folder().join("keys")
}

/// The compositor starts "bridge --key <name>" for keys that work in every app.
pub fn send_key(name: &str) -> std::io::Result<()> {
    UnixDatagram::unbound()?.send_to(name.as_bytes(), socket()).map(drop)
}

/// Waits for these keys. The names only choose among what the shell offers for keys anyway.
pub fn listen_for_keys(on_key: impl Fn(&str)) -> std::io::Result<()> {
    let _ = fs::remove_file(socket());
    let keys = UnixDatagram::bind(socket())?;
    let mut bytes = [0; 64];
    loop {
        let size = keys.recv(&mut bytes)?;
        if let Ok(name) = std::str::from_utf8(&bytes[..size]) {
            on_key(name);
        }
    }
}

/* ---------- Pictures of the screen ---------- */

/// Takes a picture of the screen for the shell itself and returns its place in memory.
pub fn picture() -> Answer<Value> {
    static LAST: AtomicU32 = AtomicU32::new(0);
    let number = LAST.fetch_add(1, Ordering::Relaxed);
    let file = |number: u32| folder().join(format!("screen-{number}.png"));
    // Not compressed: it only stays in memory for a moment, and speed counts.
    let path = file(number).to_string_lossy().into_owned();
    let mut args = vec!["-t", "png", "-l", "0"];
    let display = LOOK.lock().unwrap().display.clone();
    if let Some(display) = &display {
        args.extend(["-o", &display.name]);
    }
    args.push(&path);
    run("grim", &args, 5)?;
    // The one before may still be on the screen.
    let _ = fs::remove_file(file(number.wrapping_sub(2)));
    Ok(path.into())
}

/// Saves a picture of the screen for the user and returns its name.
pub fn save_picture() -> Answer<Value> {
    let time = run("date", &["+Screenshot %Y-%m-%d at %H.%M.%S.png"], 5)?;
    let folder = home().join("Pictures/Screenshots");
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    run("grim", &[&folder.join(time.trim()).to_string_lossy()], 10)?;
    Ok(time.trim().into())
}

/// Shows a message above all windows.
pub fn tell(title: &str, text: &str) -> Answer<Value> {
    run("notify-send", &["--app-name=Universal OS", "--", title, text], 5).map(|_| Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_marked_lines_change() {
        let look = Look { top: 28, bottom: 90, dark: true, layouts: Vec::new(), display: None, pointer: None };
        let text = "<a>\n  <margin top=\"1\" />\n  <theme>\n    <name>Universal-OS</name>\n    <name>Noto</name>\n";
        assert_eq!(
            settings(text, &look),
            "<a>\n  <margin top=\"28\" bottom=\"90\" left=\"0\" right=\"0\" />\n  <theme>\n    <name>Universal-OS-dark</name>\n    <name>Noto</name>\n"
        );
    }

    #[test]
    fn the_real_template_takes_every_change() {
        let template = include_str!("../../image/config/includes.chroot/etc/xdg/labwc/rc.xml");
        let mut look = Look { top: 28, bottom: 90, dark: false, layouts: Vec::new(), display: None, pointer: None };
        let plain = settings(template, &look);
        assert!(plain.contains(NO_DISPLAY) && plain.contains("<libinput />"));
        look.display = Some(MainDisplay { name: "HDMI-A-1".into(), has_neighbours: true });
        look.pointer = Some(Pointer::default());
        let changed = settings(template, &look);
        assert!(!changed.contains(NO_DISPLAY));
        assert_eq!(changed.matches(r#"output="HDMI-A-1""#).count(), 3);
        assert_eq!(changed.matches("<libinput>").count(), 1);
        // The keys and the buttons of the image stay.
        for part in ["<keybind ", "<mousebind ", "<windowRule "] {
            assert_eq!(changed.matches(part).count(), template.matches(part).count(), "{part}");
        }
        assert!(set_main_display(Some(MainDisplay { name: "a\" /><x".into(), has_neighbours: true })).is_err());
    }

    #[test]
    fn layouts_are_checked() {
        assert!(set_layouts(vec!["us\nLD_PRELOAD=x".into()]).is_err());
        assert!(set_layouts(Vec::new()).is_err());
    }
}
