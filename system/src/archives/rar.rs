//! The program that makes RAR files. Only its makers have one, and their licence lets nobody put
//! it into another system: it has to come in its own package, and the user has to want it. So it
//! comes from Debian when the user asks, for this user alone, and apt checks the signature. It is
//! a trial of 40 days. After that it needs a key that the user buys from the makers.

use super::room::{run, Input, Output, Room};
use super::{write_private, Watch, BSDTAR};
use crate::files::{existing, home, why};
use crate::run::Answer;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::fs::{self, Permissions};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub const INSIDE: &str = "/rar/rar";
const TRIAL_DAYS: u64 = 40;
const DAY: u64 = 24 * 60 * 60;

/// Where Debian keeps it, and the keys that its lists are signed with. The https is only for
/// privacy, because apt believes nothing without a signature.
const SOURCE: &str = "Types: deb\nURIs: https://deb.debian.org/debian\nSuites: trixie\nComponents: non-free\nArchitectures: amd64\n\
    Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg\n";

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
        return Err("The program that makes RAR files is not here yet".into());
    }
    if state["key"] != true && state["days"] == 0 {
        return Err("The trial of RAR is over. It needs a key from its makers now".into());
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
    for name in ["lists/partial", "archives/partial", "out"] {
        fs::create_dir_all(work.join(name)).map_err(why)?;
    }
    let source = work.join("rar.sources");
    fs::write(&source, SOURCE).map_err(why)?;
    let option = |name: &str, path: &Path| [OsString::from("-o"), format!("{name}={}", path.display()).into()];
    // apt keeps everything in this folder, so it needs no rights and changes nothing of the system.
    let options: Vec<OsString> = [
        option("Dir::Etc::SourceList", &source), option("Dir::Etc::SourceParts", Path::new("/dev/null")),
        option("Dir::State", work), option("Dir::State::status", Path::new("/var/lib/dpkg/status")), option("Dir::Cache", work),
        ["-o".into(), "Acquire::Languages=none".into()], ["-o".into(), "Acquire::Retries=2".into()],
        ["-o".into(), "Acquire::IndexTargets::deb::Contents-deb::DefaultEnabled=false".into()], ["-o".into(), "APT::Sandbox::User=".into()],
    ].concat();
    let apt = |args: &[&str]| -> Answer<()> {
        let mut command = Command::new("apt-get");
        command.args(&options).args(args).env("LC_ALL", "C.UTF-8").current_dir(work);
        let done = run(Input::Nothing, vec![command], Output::Text, &watch.job(0, Some(work)), &|_| ())?;
        let lost = ["Could not resolve", "Could not connect", "Failed to fetch", "Temporary failure"];
        match () {
            _ if lost.iter().any(|words| done.errors.contains(words)) => Err("RAR could not be downloaded. Check the internet connection".into()),
            _ if !done.is_good() => Err(done.errors.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("RAR could not be downloaded").to_owned()),
            _ => Ok(()),
        }
    };
    watch.progress(10.0);
    apt(&["update"])?;
    watch.progress(50.0);
    apt(&["download", "rar"])?;
    watch.progress(80.0);
    let is_package = |path: &PathBuf| path.extension().is_some_and(|end| end == "deb");
    let package = fs::read_dir(work).map_err(why)?.flatten().map(|entry| entry.path()).find(is_package).ok_or("RAR could not be downloaded")?;
    let commands = vec![
        Room::new().command(BSDTAR, ["-xOf", "-", "--", "data.tar*"]),
        Room::new().open(&work.join("out"), "/out").command(BSDTAR, ["-xf", "-", "-C", "/out", "--", "./usr/bin/rar", "./usr/share/doc/rar"]),
    ];
    let file = fs::File::open(package).map_err(why)?;
    let done = run(Input::File(file), commands, Output::Text, &watch.job(0, Some(work)), &|_| ())?;
    let program = work.join("out/usr/bin/rar");
    if !done.is_good() || !program.symlink_metadata().is_ok_and(|about| about.is_file()) {
        return Err("The package of RAR is not as expected".into());
    }
    fs::set_permissions(&program, Permissions::from_mode(0o755)).map_err(why)?;
    let folder = folder();
    fs::create_dir_all(&folder).map_err(why)?;
    let _ = fs::copy(work.join("out/usr/share/doc/rar/copyright"), folder.join("copyright"));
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
        return Err("The program that makes RAR files is not here yet".into());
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
