//! The session around the shell: the settings of the compositor, the keys it passes on,
//! pictures of the screen and messages.

use crate::files::home;
use crate::run::{run, Answer};
use serde_json::Value;
use std::fs;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

const TEMPLATE: &str = "/etc/xdg/labwc/rc.xml";

/// What the shell changes in the settings of the compositor.
struct Look {
    top: u64,
    bottom: u64,
    dark: bool,
    layouts: Vec<String>,
}

static LOOK: Mutex<Look> = Mutex::new(Look { top: 28, bottom: 76, dark: false, layouts: Vec::new() });

/// The folder of this session in memory. Only this user can read it.
pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into())).join("universal-os")
}

fn settings(template: &str, look: &Look) -> String {
    let theme = if look.dark { "Universal-OS-dark" } else { "Universal-OS" };
    let margin = format!(r#"<margin top="{}" bottom="{}" left="0" right="0" />"#, look.top, look.bottom);
    let change = |line: &str| match line.trim_start() {
        text if text.starts_with("<margin ") => format!("  {margin}"),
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
    run("grim", &["-t", "png", "-l", "0", &path], 5)?;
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
        let look = Look { top: 28, bottom: 90, dark: true, layouts: Vec::new() };
        let text = "<a>\n  <margin top=\"1\" />\n  <theme>\n    <name>Universal-OS</name>\n    <name>Noto</name>\n";
        assert_eq!(
            settings(text, &look),
            "<a>\n  <margin top=\"28\" bottom=\"90\" left=\"0\" right=\"0\" />\n  <theme>\n    <name>Universal-OS-dark</name>\n    <name>Noto</name>\n"
        );
    }

    #[test]
    fn layouts_are_checked() {
        assert!(set_layouts(vec!["us\nLD_PRELOAD=x".into()]).is_err());
        assert!(set_layouts(Vec::new()).is_err());
    }
}
