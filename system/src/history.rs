//! Which files were opened last. The disk of the system does not keep the time when a file was read,
//! so the shell notes what it opens itself, and reads what other programs note for the same purpose.

use crate::files::{self, home, why};
use crate::run::Answer;
use crate::vault;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MOST: usize = 500;
/// Two calls at once must not lose what the other one writes.
static ONE: Mutex<()> = Mutex::new(());

fn place() -> PathBuf {
    home().join(".local/share/universal-os/opened.json")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64)
}

/// Real paths with the time, and the time when everything was forgotten.
#[derive(Default)]
struct Own {
    files: Vec<(String, u64)>,
    since: u64,
}

fn read(place: &Path) -> Own {
    let value: Value = fs::read(place).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    let one = |one: &Value| Some((one[0].as_str()?.to_owned(), one[1].as_u64()?));
    Own { files: value["files"].as_array().into_iter().flatten().filter_map(one).collect(), since: value["since"].as_u64().unwrap_or(0) }
}

fn write(place: &Path, own: &Own) -> Answer<()> {
    let folder = place.parent().ok_or("There is no place for this list")?;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(why)?;
    let new = place.with_extension("new");
    let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&new).map_err(why)?;
    file.write_all(json!({ "files": own.files, "since": own.since }).to_string().as_bytes()).map_err(why)?;
    fs::rename(new, place).map_err(why)
}

fn note(own: &mut Own, path: String, time: u64) {
    own.files.retain(|(known, _)| *known != path);
    own.files.insert(0, (path, time));
    own.files.truncate(MOST);
}

pub fn opened(path: &str) -> Answer<Value> {
    let full = files::existing(path)?;
    // What is in a folder with a password is noted nowhere outside of it.
    if vault::around(&full).is_some() {
        return Ok(Value::Null);
    }
    let full = full.to_str().ok_or("This name cannot be used")?.to_owned();
    let _one = ONE.lock().unwrap();
    let mut own = read(&place());
    note(&mut own, full, now());
    write(&place(), &own)?;
    Ok(Value::Null)
}

/// Returns whether there was something to forget.
fn leave_out(own: &mut Own, folder: &Path) -> bool {
    let before = own.files.len();
    own.files.retain(|(path, _)| !Path::new(path).starts_with(folder));
    own.files.len() < before
}

/// Forgets the files in a folder that gets a password.
pub fn forget_below(folder: &Path) -> Answer<()> {
    let _one = ONE.lock().unwrap();
    let mut own = read(&place());
    if leave_out(&mut own, folder) { write(&place(), &own) } else { Ok(()) }
}

pub fn forget() -> Answer<Value> {
    let _one = ONE.lock().unwrap();
    // The lists of other programs stay as they are. What they noted before is not shown any more.
    write(&place(), &Own { files: Vec::new(), since: now() })?;
    Ok(Value::Null)
}

/// "2026-12-25T10:15:30.123Z" in milliseconds. These lists always use the time of Greenwich.
fn millis(time: &str) -> Option<u64> {
    let number = |from: usize, to: usize| time.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    // Days since 1970, counted in years that begin in March.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1 - 719_468;
    let seconds = number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19)?;
    u64::try_from((days * 86_400 + seconds) * 1000).ok()
}

fn decode(address: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = address.strip_prefix("file://")?.as_bytes();
    while let Some((first, more)) = rest.split_first() {
        rest = more;
        let code = (*first == b'%').then(|| more.get(..2)).flatten().and_then(|code| u8::from_str_radix(std::str::from_utf8(code).ok()?, 16).ok());
        if code.is_some() {
            rest = &more[2..];
        }
        bytes.push(code.unwrap_or(*first));
    }
    String::from_utf8(bytes).ok()
}

/// The list that GTK, LibreOffice and others share.
fn shared(text: &str) -> Vec<(String, u64)> {
    let value = |tag: &str, name: &str| {
        let start = tag.find(&format!("{name}=\""))? + name.len() + 2;
        Some(tag[start..].split('"').next()?.replace("&amp;", "&").replace("&apos;", "'").replace("&quot;", "\""))
    };
    let one = |tag: &str| {
        let tag = tag.split('>').next()?;
        let time = ["visited", "modified", "added"].iter().filter_map(|name| millis(&value(tag, name)?)).max()?;
        Some((decode(&value(tag, " href")?)?, time))
    };
    text.split("<bookmark").skip(1).filter_map(one).collect()
}

/// All that is known: how the page calls each file, with the time, the newest first.
pub fn list() -> Answer<Value> {
    let own = read(&place());
    let text = match fs::read_to_string(home().join(".local/share/recently-used.xbel")) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(why(error)),
    };
    let mut times: HashMap<String, u64> = HashMap::new();
    for (path, time) in shared(&text).into_iter().filter(|(_, time)| *time > own.since).chain(own.files) {
        let known = times.entry(path).or_default();
        *known = time.max(*known);
    }
    let mut times: Vec<_> = times.into_iter().collect();
    times.sort_by_key(|(_, time)| std::cmp::Reverse(*time));
    let one = |(path, time): (String, u64)| Some(json!([files::page_path(Path::new(&path))?, time]));
    Ok(times.into_iter().take(MOST).filter_map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read() {
        assert_eq!(millis("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(millis("2026-12-25T10:15:30.123456Z"), Some(1_798_193_730_000));
        assert_eq!(millis("2024-02-29T00:00:00Z"), Some(1_709_164_800_000));
        assert_eq!(millis("soon"), None);
    }

    #[test]
    fn the_list_of_other_programs_is_understood() {
        let text = r#"<xbel><bookmark href="file:///home/a/My%20%D9%85.txt" added="2024-01-01T00:00:00Z" modified="2024-02-29T00:00:00Z" visited="1969-12-31T23:59:59Z"><info/></bookmark>
            <bookmark href="https://example.org/" added="2024-01-01T00:00:00Z"/><bookmark href="file:///home/a/R&amp;D" added="1970-01-01T00:00:01Z"/></xbel>"#;
        assert_eq!(shared(text), [("/home/a/My م.txt".to_owned(), 1_709_164_800_000), ("/home/a/R&D".to_owned(), 1000)]);
    }

    #[test]
    fn the_own_list_stays_short_and_new() {
        let place = std::env::temp_dir().join(format!("universal-os-opened-{}/opened.json", std::process::id()));
        let mut own = read(&place);
        for at in 0..MOST as u64 + 5 {
            note(&mut own, format!("/a/{at}"), at);
        }
        note(&mut own, "/a/100".into(), 9999);
        write(&place, &own).unwrap();
        let own = read(&place);
        assert_eq!((own.files.len(), own.files[0].clone()), (MOST, ("/a/100".into(), 9999)));
        assert_eq!(own.files.iter().filter(|(path, _)| path == "/a/100").count(), 1);
        fs::remove_dir_all(place.parent().unwrap()).unwrap();
    }

    #[test]
    fn what_is_in_a_folder_is_forgotten() {
        let mut own = Own::default();
        for path in ["/a/Secret/x", "/a/Secret/in/y", "/a/Secret 2/z", "/a/b"] {
            note(&mut own, path.into(), 1);
        }
        assert!(leave_out(&mut own, Path::new("/a/Secret")) && !leave_out(&mut own, Path::new("/a/Secret")));
        assert_eq!(own.files.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(), ["/a/b", "/a/Secret 2/z"]);
    }
}
