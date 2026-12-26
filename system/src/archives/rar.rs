//! The program that makes RAR files. Only its makers have one, and their licence lets nobody put
//! it into another system: it has to come in its own package, and the user has to want it. So it
//! comes from Debian when the user asks, for this user alone, and apt checks the signature. It is
//! a trial of 40 days. After that it needs a key that the user buys from the makers.

use super::room::{run, Input, Output, Room};
use super::{write_private, Watch};
use crate::extra::{self, Package};
use crate::files::{existing, home, why};
use crate::run::Answer;
use serde_json::{json, Value};
use std::fs::{self, Permissions};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub const INSIDE: &str = "/rar/rar";
const TRIAL_DAYS: u64 = 40;
const DAY: u64 = 24 * 60 * 60;

fn folder() -> PathBuf {
    home().join(".local/share/universal-os/rar")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// Days of the trial that are left. A clock that was turned back does not make more of them.
fn days_left(since: u64, now: u64) -> u64 {
    TRIAL_DAYS.saturating_sub(now.saturating_sub(since) / DAY).min(TRIAL_DAYS)
}

pub fn state() -> Value {
    let folder = folder();
    let since = fs::read_to_string(folder.join("since")).ok().and_then(|text| text.trim().parse().ok());
    json!({
        "there": folder.join("rar").is_file(),
        "key": folder.join("rarreg.key").is_file(),
        "days": since.map_or(TRIAL_DAYS, |since| days_left(since, now())),
    })
}

/// Shows the program to a room, with its key.
pub fn enter(room: Room) -> Answer<Room> {
    let state = state();
    if state["there"] != true {
        return Err("The program that makes RAR files is not installed yet".into());
    }
    if state["key"] != true && state["days"] == 0 {
        return Err("The trial of RAR has ended. It now requires a key from its developers".into());
    }
    let folder = folder();
    let room = room.show(&folder.join("rar"), INSIDE);
    let key = folder.join("rarreg.key");
    // RAR looks for its key in the home folder, in /etc and next to itself.
    let places = ["/tmp/rarreg.key", "/tmp/.rarreg.key", "/etc/rarreg.key", "/rar/rarreg.key"];
    Ok(if key.is_file() { places.iter().fold(room, |room, place| room.show(&key, place)) } else { room })
}

pub fn get(watch: &Watch) -> Answer<Value> {
    let work = home().join(".cache/universal-os/rar");
    super::remove(&work);
    let result = fetch(&work, watch);
    super::remove(&work);
    result.map(|()| state())
}

fn fetch(work: &Path, watch: &Watch) -> Answer<()> {
    let package = Package { name: "rar", title: "RAR", component: "non-free", files: &["./usr/bin/rar", "./usr/share/doc/rar"] };
    let out = extra::fetch(&package, work, &|| watch.job(0, Some(work)), &|percent| watch.progress(percent))?;
    let program = out.join("usr/bin/rar");
    fs::set_permissions(&program, Permissions::from_mode(0o755)).map_err(why)?;
    let folder = folder();
    fs::create_dir_all(&folder).map_err(why)?;
    let _ = fs::copy(out.join("usr/share/doc/rar/copyright"), folder.join("copyright"));
    // The trial begins once. Getting the program again does not begin it again.
    if !folder.join("since").exists() {
        fs::write(folder.join("since"), now().to_string()).map_err(why)?;
    }
    fs::rename(program, folder.join("rar")).map_err(why)
}

/// Takes the key file that the makers send to those who paid. RAR itself decides if it is good.
pub fn use_key(path: &str) -> Answer<Value> {
    let mut key = Vec::new();
    let file = fs::File::open(existing(path)?).map_err(why)?;
    if !file.metadata().map_err(why)?.is_file() {
        return Err("This is not a file".into());
    }
    file.take(16384).read_to_end(&mut key).map_err(why)?;
    if !is_key(&key) {
        return Err("This is not a key for RAR. The file is called rarreg.key".into());
    }
    let place = folder().join("rarreg.key");
    if !folder().join("rar").is_file() {
        return Err("The program that makes RAR files is not installed yet".into());
    }
    write_private(&place, &key)?;
    let asked = enter(Room::new()).and_then(|room| {
        run(Input::Nothing, vec![room.command(INSIDE, [""; 0])], Output::Text, &Arc::default(), &|_| ())
    });
    let says = asked.map(|done| String::from_utf8_lossy(&done.text).into_owned())?;
    if says.contains("Trial version") || says.contains("Evaluation copy") || !says.contains("RAR ") {
        let _ = fs::remove_file(place);
        return Err("RAR does not accept this key".into());
    }
    Ok(state())
}

fn is_key(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(bytes).trim_start_matches('\u{feff}').trim_start().starts_with("RAR registration data")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trial_ends_after_forty_days() {
        assert_eq!(days_left(1000, 1000), 40);
        assert_eq!(days_left(0, 39 * DAY + 5), 1);
        assert_eq!(days_left(0, 40 * DAY), 0);
        assert_eq!(days_left(0, 400 * DAY), 0);
        assert_eq!(days_left(5 * DAY, 0), 40);
    }

    #[test]
    fn only_a_key_is_taken_as_one() {
        assert!(is_key(b"RAR registration data\r\nMona\r\n"));
        assert!(is_key(b"\xef\xbb\xbfRAR registration data\nMona\n"));
        assert!(!is_key(b"RAR") && !is_key(b""));
    }
}
