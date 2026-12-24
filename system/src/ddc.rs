//! The brightness of monitors on a cable. They listen to a few short messages on two wires of that
//! cable (DDC/CI), which the kernel offers as /dev/i2c-N. A rule of udev lets the user of the
//! desktop write there, but only for the wires of displays.

use crate::run::Answer;
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// Where monitors listen, and the number of "brightness" in their list of settings.
const ADDRESS: libc::c_ulong = 0x37;
const BRIGHTNESS: u8 = 0x10;
/// From linux/i2c-dev.h: whom the next messages are for.
const I2C_SLAVE: libc::c_ulong = 0x0703;

#[derive(Clone, Debug, PartialEq)]
struct Monitor {
    /// The connector, such as "HDMI-A-1".
    name: String,
    file: PathBuf,
    now: u16,
    most: u16,
}

/// Monitors are slow, so what they said is kept until the displays change.
static KNOWN: Mutex<Option<Vec<Monitor>>> = Mutex::new(None);

/// A message, with the sum at its end that the monitor checks.
fn message(parts: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0x51, 0x80 | parts.len() as u8];
    bytes.extend(parts);
    bytes.push(bytes.iter().fold(0x6e, |sum, byte| sum ^ byte));
    bytes
}

/// What a setting is, and the most that it can be.
fn read_answer(bytes: &[u8], setting: u8) -> Option<(u16, u16)> {
    let [_, 0x88, 0x02, 0, code, _, most_high, most_low, now_high, now_low, sum] = *bytes else { return None };
    if code != setting || bytes[..10].iter().fold(0x50, |sum, byte| sum ^ byte) != sum {
        return None;
    }
    let most = u16::from_be_bytes([most_high, most_low]);
    (most > 0).then_some((u16::from_be_bytes([now_high, now_low]).min(most), most))
}

fn open(file: &Path) -> std::io::Result<File> {
    let wire = OpenOptions::new().read(true).write(true).open(file)?;
    if unsafe { libc::ioctl(wire.as_raw_fd(), I2C_SLAVE as _, ADDRESS) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(wire)
}

fn ask(file: &Path, setting: u8) -> Option<(u16, u16)> {
    let mut wire = open(file).ok()?;
    // The first message after a while is often lost.
    (0..3).find_map(|_| {
        wire.write_all(&message(&[0x01, setting])).ok()?;
        std::thread::sleep(Duration::from_millis(50));
        let mut answer = [0; 11];
        wire.read_exact(&mut answer).ok()?;
        read_answer(&answer, setting)
    })
}

fn tell(file: &Path, setting: u8, value: u16) -> std::io::Result<()> {
    let [high, low] = value.to_be_bytes();
    open(file)?.write_all(&message(&[0x03, setting, high, low]))?;
    // It takes no other message for so long.
    std::thread::sleep(Duration::from_millis(50));
    Ok(())
}

/// The connectors with a monitor, and the wires to each.
fn wires(root: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(root.join("sys/class/drm")).into_iter().flatten().flatten() {
        let folder = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // "card1-HDMI-A-1"
        let Some((_, name)) = name.split_once('-').filter(|(card, _)| card.starts_with("card")) else { continue };
        let is_built_in = ["eDP", "LVDS", "DSI"].iter().any(|kind| name.starts_with(kind));
        if is_built_in || fs::read_to_string(folder.join("status")).unwrap_or_default().trim() != "connected" {
            continue;
        }
        let number = |name: &str| name.strip_prefix("i2c-").and_then(|number| number.parse::<u16>().ok());
        let link = fs::read_link(folder.join("ddc")).ok().and_then(|to| number(&to.file_name()?.to_string_lossy()));
        // A DisplayPort has wires of its own.
        let own = || fs::read_dir(&folder).into_iter().flatten().flatten().find_map(|entry| number(&entry.file_name().to_string_lossy()));
        if let Some(number) = link.or_else(own) {
            found.push((name.to_owned(), root.join(format!("dev/i2c-{number}"))));
        }
    }
    found.sort();
    found
}

/// Asks the monitors again. Takes a moment.
pub fn look() {
    let ask = |(name, file): (String, PathBuf)| ask(&file, BRIGHTNESS).map(|(now, most)| Monitor { name, file, now, most });
    let found = wires(Path::new("/")).into_iter().filter_map(ask).collect();
    *KNOWN.lock().unwrap() = Some(found);
}

fn percent(monitor: &Monitor) -> u64 {
    (u64::from(monitor.now) * 100 + u64::from(monitor.most) / 2) / u64::from(monitor.most)
}

/// The monitors that listen, for System Settings.
pub fn list() -> Value {
    let known = KNOWN.lock().unwrap();
    known.iter().flatten().map(|monitor| json!({ "name": monitor.name, "brightness": percent(monitor) })).collect::<Vec<_>>().into()
}

/// Of the first monitor. Never asks, because the menu bar wants to know this often.
pub fn brightness() -> Option<u64> {
    KNOWN.lock().unwrap().iter().flatten().next().map(percent)
}

/// Changes one monitor, or all of them without a name.
pub fn set(name: Option<&str>, percent: u64) -> Answer<Value> {
    let mut known = KNOWN.lock().unwrap();
    let mut answer = Err("The brightness of this display cannot be changed from here".to_owned());
    for monitor in known.iter_mut().flatten().filter(|monitor| name.is_none_or(|name| name == monitor.name)) {
        let value = (u64::from(monitor.most) * percent.min(100) / 100) as u16;
        match tell(&monitor.file, BRIGHTNESS, value) {
            Ok(()) => (monitor.now, answer) = (value, Ok(Value::Null)),
            Err(error) => eprintln!("{} does not listen: {error}", monitor.name),
        }
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_have_the_right_sum() {
        // From the standard: ask for brightness, and set it to 50.
        assert_eq!(message(&[0x01, 0x10]), [0x51, 0x82, 0x01, 0x10, 0xac]);
        assert_eq!(message(&[0x03, 0x10, 0x00, 0x32]), [0x51, 0x84, 0x03, 0x10, 0x00, 0x32, 0x9a]);
    }

    #[test]
    fn answers_are_checked() {
        let mut answer = vec![0x6e, 0x88, 0x02, 0x00, 0x10, 0x00, 0x00, 0x64, 0x00, 0x4b];
        answer.push(answer.iter().fold(0x50, |sum, byte| sum ^ byte));
        assert_eq!(read_answer(&answer, 0x10), Some((75, 100)));
        assert_eq!(read_answer(&answer, 0x12), None);
        answer[9] = 0x20;
        assert_eq!(read_answer(&answer, 0x10), None);
        // "Nothing to say", which many monitors answer when they are busy.
        assert_eq!(read_answer(&[0x6e, 0x80, 0xbe, 0, 0, 0, 0, 0, 0, 0, 0], 0x10), None);
    }

    #[test]
    fn only_monitors_on_a_cable_are_asked() {
        let root = std::env::temp_dir().join(format!("uos-ddc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let connector = |name: &str, status: &str| {
            let folder = root.join("sys/class/drm").join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("status"), status).unwrap();
            folder
        };
        connector("card1-eDP-1", "connected\n");
        fs::create_dir_all(connector("card1-DP-1", "connected\n").join("i2c-7")).unwrap();
        fs::create_dir_all(connector("card1-DP-2", "disconnected\n").join("i2c-8")).unwrap();
        let hdmi = connector("card1-HDMI-A-1", "connected\n");
        std::os::unix::fs::symlink("../../../i2c-4", hdmi.join("ddc")).unwrap();
        fs::create_dir_all(root.join("sys/class/drm/card1")).unwrap();
        assert_eq!(wires(&root), [("DP-1".into(), root.join("dev/i2c-7")), ("HDMI-A-1".into(), root.join("dev/i2c-4"))]);
        fs::remove_dir_all(root).unwrap();
    }
}
