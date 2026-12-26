//! What Get Info says about an item, besides what every list has: its real size with everything in
//! it, who may use it, whether it is read only, a comment, where it came from, its checksums, and
//! what a picture, a song or a film tells about itself.

use crate::attributes;
use crate::files::{existing, item, why};
use crate::run::{run, Answer};
use crate::transfer;
use crate::vault;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::ops::Range;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/* ---------- Size ---------- */

/// Adds up everything in some items. `tell` hears now and then how far it is. A job that is
/// stopped, see transfer.rs, answers with nothing.
pub fn measure(id: u64, paths: &Value, tell: &dyn Fn(Value)) -> Answer<Value> {
    let mut rest: Vec<PathBuf> = paths.as_array().into_iter().flatten().filter_map(Value::as_str).map(existing).collect::<Answer<_>>()?;
    let watch = transfer::Watch::new(id);
    let (mut files, mut folders, mut bytes, mut taken) = (0u64, 0u64, 0u64, 0u64);
    let (mut told, mut seen) = (Instant::now(), HashSet::new());
    while let Some(path) = rest.pop() {
        let Ok(about) = path.symlink_metadata() else { continue };
        if about.is_dir() {
            folders += 1;
            rest.extend(fs::read_dir(&path).into_iter().flatten().flatten().map(|entry| entry.path()));
        } else {
            files += 1;
            bytes += about.len();
        }
        // A file with several names takes its room only once.
        if about.is_dir() || about.nlink() < 2 || seen.insert((about.dev(), about.ino())) {
            taken += about.blocks() * 512;
        }
        if told.elapsed() > Duration::from_millis(250) {
            told = Instant::now();
            tell(json!({ "job": id, "files": files, "folders": folders, "bytes": bytes }));
        }
        if watch.is_stopped() {
            return Ok(Value::Null);
        }
    }
    Ok(json!({ "job": id, "files": files, "folders": folders, "bytes": bytes, "taken": taken, "done": true }))
}

/* ---------- About one item ---------- */

pub fn about(path: &str) -> Answer<Value> {
    let full = existing(path)?;
    let about = full.metadata().map_err(why)?;
    let names = run("stat", &["--printf=%U\n%G", "--", &full.to_string_lossy()], 5).unwrap_or_default();
    let (owner, group) = names.split_once('\n').unwrap_or_default();
    Ok(json!({
        "path": full.to_string_lossy(), "mode": about.mode() & 0o777, "owner": owner, "group": group,
        "mine": about.uid() == unsafe { libc::getuid() }, "folder": about.is_dir(),
        "readOnly": is_read_only(&full), "comment": attributes::read(&full, attributes::COMMENT),
        "from": attributes::read(&full, attributes::FROM), "page": attributes::read(&full, attributes::PAGE),
    }))
}

pub fn set_comment(path: &str, text: &str) -> Answer<Value> {
    let full = existing(path)?;
    if text.contains('\0') {
        return Err("This text cannot be used".into());
    }
    vault::dress(&full, || with_leave(&full, || attributes::write(&full, attributes::COMMENT, text)).map(|()| Value::Null))
}

/* ---------- Rights ---------- */

/// What nobody may do to an item that is read only: change it, rename it, move it or delete it.
/// The note has the rights that it had before.
const KEPT: &str = "user.universal-os.read-only";

pub fn is_read_only(path: &Path) -> bool {
    let is_link = path.symlink_metadata().is_ok_and(|about| about.is_symlink());
    !is_link && attributes::read(path, KEPT).is_some()
}

/// For everything that would take an item away from its place or name.
pub fn refuse_read_only(path: &Path) -> Answer<()> {
    if is_read_only(path) { Err("This item is read only. Get Info can change that".into()) } else { Ok(()) }
}

fn mode_of(path: &Path) -> Answer<u32> {
    path.metadata().map(|about| about.mode() & 0o7777).map_err(why)
}

/// Changes the rights and looks whether the disk took them.
fn give(path: &Path, mode: u32) -> Answer<()> {
    let old = mode_of(path)?;
    if old == mode {
        return Ok(());
    }
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|error| match error.raw_os_error() {
        Some(libc::EPERM) => "Only the owner can change this, on a disk that supports access rights".into(),
        _ => why(error),
    })?;
    if mode_of(path)? == mode { Ok(()) } else { Err("The format of this disk does not support access rights".into()) }
}

/// Notes need the right to write, which an item that is read only does not give.
pub fn with_leave<T>(path: &Path, work: impl FnOnce() -> Answer<T>) -> Answer<T> {
    let mode = mode_of(path)?;
    if mode & 0o200 != 0 {
        return work();
    }
    give(path, mode | 0o200)?;
    let done = work();
    give(path, mode)?;
    done
}

/// What may happen to a folder with a password is not a question of rights. They say whether it is
/// closed, so they stay as they are.
fn refuse_locked(path: &Path) -> Answer<()> {
    if vault::state(path).is_some() { Err("This folder has a password, which already protects it".into()) } else { Ok(()) }
}

pub fn set_read_only(path: &str, on: bool) -> Answer<Value> {
    item(path)?;
    let full = existing(path)?;
    refuse_locked(&full)?;
    let mode = mode_of(&full)?;
    if on && !is_read_only(&full) {
        with_leave(&full, || attributes::write(&full, KEPT, &format!("{mode:o}")))?;
        give(&full, mode & !0o222).inspect_err(|_| drop(attributes::write(&full, KEPT, "")))?;
    } else if !on {
        let before = attributes::read(&full, KEPT).and_then(|text| u32::from_str_radix(&text, 8).ok()).filter(|mode| *mode < 0o10000);
        give(&full, mode | 0o200)?;
        attributes::write(&full, KEPT, "")?;
        give(&full, before.unwrap_or(mode | 0o200) | 0o200)?;
    }
    Ok(Value::Null)
}

/// Three digits, as "644". The owner can always look, or nobody could change it back here.
fn good_mode(text: &str) -> Answer<u32> {
    let is_good = text.len() == 3 && text.bytes().all(|digit| (b'0'..=b'7').contains(&digit));
    let mode = u32::from_str_radix(text, 8).ok().filter(|mode| is_good && mode & 0o400 != 0);
    mode.ok_or_else(|| "Unknown rights".into())
}

pub fn set_rights(path: &str, mode: &str) -> Answer<Value> {
    item(path)?;
    let full = existing(path)?;
    refuse_read_only(&full)?;
    refuse_locked(&full)?;
    let special = mode_of(&full)? & 0o7000;
    give(&full, good_mode(mode)? | special).map(|()| Value::Null)
}

/// Gives everything in a folder the rights of the folder itself. A file can only be started
/// afterwards when it could be before.
pub fn spread_rights(path: &str) -> Answer<Value> {
    item(path)?;
    let full = existing(path)?;
    refuse_locked(&full)?;
    let mode = mode_of(&full)? & 0o777;
    let (mut done, mut failed) = (0, 0);
    let mut folders = vec![full];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else { continue };
            if about.is_symlink() {
                continue;
            }
            let path = entry.path();
            if vault::state(&path).is_some() {
                failed += 1;
                continue;
            }
            let own = if about.is_dir() || about.mode() & 0o111 != 0 { mode } else { mode & 0o666 };
            let given = if is_read_only(&path) { Err(String::new()) } else { give(&path, own | about.mode() & 0o7000) };
            if given.is_ok() { done += 1 } else { failed += 1 }
            if about.is_dir() {
                folders.push(path);
            }
        }
    }
    Ok(json!({ "done": done, "failed": failed }))
}

/* ---------- Checksums ---------- */

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The checksums that people compare after a download. All of them come from reading once.
pub fn sums(id: u64, path: &str, tell: &dyn Fn(Value)) -> Answer<Value> {
    use ring::digest::{Context, SHA1_FOR_LEGACY_USE_ONLY, SHA256};
    let mut file = fs::File::open(existing(path)?).map_err(why)?;
    let about = file.metadata().map_err(why)?;
    if !about.is_file() {
        return Err("This is not a file".into());
    }
    let watch = transfer::Watch::new(id);
    let mut md5 = Command::new("md5sum").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok();
    let mut pipe = md5.as_mut().and_then(|child| child.stdin.take());
    let (mut sha256, mut sha1) = (Context::new(&SHA256), Context::new(&SHA1_FOR_LEGACY_USE_ONLY));
    let (mut part, mut read, mut told) = (vec![0; 1 << 18], 0u64, Instant::now());
    let mut stopped = false;
    loop {
        let size = file.read(&mut part).map_err(why)?;
        if size == 0 {
            break;
        }
        sha256.update(&part[..size]);
        sha1.update(&part[..size]);
        if pipe.as_mut().is_some_and(|pipe| pipe.write_all(&part[..size]).is_err()) {
            pipe = None;
        }
        read += size as u64;
        if told.elapsed() > Duration::from_millis(250) {
            told = Instant::now();
            tell(json!({ "job": id, "percent": (read as f64 / about.len().max(1) as f64 * 100.0).min(100.0) }));
        }
        if watch.is_stopped() {
            stopped = true;
            break;
        }
    }
    drop(pipe);
    let words = md5.and_then(|child| child.wait_with_output().ok()).map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
    if stopped {
        return Ok(Value::Null);
    }
    let md5 = words.as_deref().and_then(|words| words.split(' ').next()).filter(|sum| sum.len() == 32);
    Ok(json!({ "md5": md5, "sha1": hex(sha1.finish().as_ref()), "sha256": hex(sha256.finish().as_ref()) }))
}

/* ---------- Pictures, songs and films ---------- */

pub fn media(path: &str) -> Answer<Value> {
    let full = existing(path)?;
    if !full.metadata().map_err(why)?.is_file() {
        return Err("This is not a file".into());
    }
    match crate::files::kind_of(&full, false) {
        "picture" => {
            let mut start = Vec::new();
            fs::File::open(full).map_err(why)?.take(256 << 10).read_to_end(&mut start).map_err(why)?;
            Ok(camera(&start).unwrap_or(Value::Null))
        }
        "audio" | "video" => {
            let entries = "format=duration,bit_rate:format_tags:stream=codec_type,codec_name,width,height,avg_frame_rate,sample_rate,channels:stream_tags:stream_disposition=attached_pic";
            Ok(sound_and_film(&probe(&full, entries)?))
        }
        _ => Ok(Value::Null),
    }
}

/// Many songs are read one after the other, so this lets other programs go first.
fn probe(full: &Path, entries: &str) -> Answer<Value> {
    let args = ["-n", "10", "ffprobe", "-v", "error", "-protocol_whitelist", "file", "-show_entries", entries, "-of", "json", "-i", &full.to_string_lossy()];
    let words = run("nice", &args, 20).map_err(|_| "This file contains no information about itself")?;
    Ok(serde_json::from_str(&words).unwrap_or_default())
}

/// Only what the Music app shows and sorts by.
pub fn song(full: &Path) -> Answer<Value> {
    let mut about = sound_and_film(&probe(full, "format=duration:format_tags:stream=codec_type:stream_tags")?);
    let wanted = ["seconds", "title", "artist", "album", "album_artist", "genre", "date", "track", "disc"];
    if let Some(about) = about.as_object_mut() {
        about.retain(|name, _| wanted.contains(&name.as_str()));
    }
    Ok(about)
}

/// Picks what people want to know from the long answer of ffprobe.
fn sound_and_film(found: &Value) -> Value {
    let streams = found["streams"].as_array().cloned().unwrap_or_default();
    let of = |kind: &str| streams.iter().find(|one| one["codec_type"] == kind && one["disposition"]["attached_pic"] != 1).cloned().unwrap_or_default();
    let (film, sound) = (of("video"), of("audio"));
    let number = |value: &Value| value.as_f64().or_else(|| value.as_str()?.parse().ok());
    let rate = film["avg_frame_rate"].as_str().and_then(|rate| rate.split_once('/')).and_then(|(all, by)| {
        let (all, by): (f64, f64) = (all.parse().ok()?, by.parse().ok()?);
        (by > 0.0 && all > 0.0).then_some(all / by)
    });
    let mut about = Map::new();
    let mut add = |name: &str, value: Value| {
        if !value.is_null() {
            about.insert(name.into(), value);
        }
    };
    add("seconds", number(&found["format"]["duration"]).into());
    add("bitrate", number(&found["format"]["bit_rate"]).into());
    add("width", film["width"].clone());
    add("height", film["height"].clone());
    add("frames", rate.into());
    add("film", film["codec_name"].clone());
    add("sound", sound["codec_name"].clone());
    add("channels", sound["channels"].clone());
    add("samples", number(&sound["sample_rate"]).into());
    // Some kinds of files have the names at the sound instead, and with capital letters.
    for tags in [&found["format"]["tags"], &sound["tags"]] {
        for (name, value) in tags.as_object().into_iter().flatten() {
            let name = name.to_ascii_lowercase();
            if ["title", "artist", "album", "genre", "date", "track", "composer", "album_artist", "disc"].contains(&&*name) {
                add(&name, value.clone());
            }
        }
    }
    about.into()
}

/// The notes that a camera writes into a picture. They are a table of numbered entries, in the
/// order of bytes that the camera likes.
pub struct Notes<'a> {
    bytes: &'a [u8],
    pub big: bool,
}

pub struct Entry {
    pub tag: u16,
    pub kind: u16,
    count: usize,
    /// Where the value is.
    pub at: usize,
}

impl<'a> Notes<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Notes { bytes, big: bytes.starts_with(b"MM") }
    }

    pub fn small(&self, at: usize) -> Option<u16> {
        let two = self.bytes.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if self.big { u16::from_be_bytes(two) } else { u16::from_le_bytes(two) })
    }

    pub fn long(&self, at: usize) -> Option<u32> {
        let four = self.bytes.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if self.big { u32::from_be_bytes(four) } else { u32::from_le_bytes(four) })
    }

    pub fn table(&self, at: usize) -> Vec<Entry> {
        let count = self.small(at).unwrap_or(0).min(200) as usize;
        let read = |start: usize| {
            let (kind, count) = (self.small(start + 2)?, self.long(start + 4)? as usize);
            let size = match kind {
                1 | 2 | 7 => 1,
                3 => 2,
                4 | 9 => 4,
                5 | 10 => 8,
                _ => return None,
            };
            let at = if count.checked_mul(size)? <= 4 { start + 8 } else { self.long(start + 8)? as usize };
            Some(Entry { tag: self.small(start)?, kind, count, at })
        };
        (0..count).filter_map(|index| read(at + 2 + index * 12)).collect()
    }

    fn text(&self, entry: &Entry) -> Option<String> {
        let bytes = self.bytes.get(entry.at..entry.at.checked_add(entry.count.min(200))?)?;
        let text = String::from_utf8_lossy(bytes.split(|byte| *byte == 0).next()?).trim().to_owned();
        (entry.kind == 2 && !text.is_empty()).then_some(text)
    }

    fn number(&self, entry: &Entry, index: usize) -> Option<f64> {
        match entry.kind {
            3 => self.small(entry.at + index * 2).map(f64::from),
            4 => self.long(entry.at + index * 4).map(f64::from),
            5 => {
                let (all, by) = (self.long(entry.at + index * 8)?, self.long(entry.at + index * 8 + 4)?);
                (by != 0).then(|| f64::from(all) / f64::from(by))
            }
            _ => None,
        }
    }
}

/// Where the notes stand in a JPEG. They can be cut off when the picture is.
pub fn camera_notes(picture: &[u8]) -> Option<Range<usize>> {
    let mut at = 2;
    if !picture.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    loop {
        let [0xFF, mark, high, low] = *picture.get(at..at + 4)? else { return None };
        let size = usize::from(high) << 8 | usize::from(low);
        let part = picture.get(at + 4..(at + 2 + size).min(picture.len()))?;
        match mark {
            0xE1 if part.starts_with(b"Exif\0\0") => return Some(at + 10..at + 4 + part.len()),
            // The picture itself begins.
            0xDA | 0xD9 => return None,
            _ => at += 2 + size,
        }
    }
}

fn camera(picture: &[u8]) -> Option<Value> {
    let notes = Notes::new(&picture[camera_notes(picture)?]);
    let first = notes.table(notes.long(4)? as usize);
    let below = |tag: u16| first.iter().find(|entry| entry.tag == tag).and_then(|entry| notes.long(entry.at)).map(|at| notes.table(at as usize)).unwrap_or_default();
    let (shot, place) = (below(0x8769), below(0x8825));
    let find = |table: &'_ [Entry], tag: u16| table.iter().position(|entry| entry.tag == tag);
    let text = |table: &[Entry], tag| find(table, tag).and_then(|at| notes.text(&table[at]));
    let number = |table: &[Entry], tag| find(table, tag).and_then(|at| notes.number(&table[at], 0));
    let angle = |tag, side| {
        let entry = &place[find(&place, tag)?];
        let part = |index| notes.number(entry, index);
        let angle = part(0)? + part(1)? / 60.0 + part(2)? / 3600.0;
        let sign = if text(&place, side).is_some_and(|side| ["S", "W"].contains(&&*side)) { -1.0 } else { 1.0 };
        (angle <= 180.0).then_some(angle * sign)
    };
    Some(json!({
        "maker": text(&first, 0x010F), "model": text(&first, 0x0110), "taken": text(&shot, 0x9003), "lens": text(&shot, 0xA434),
        "exposure": number(&shot, 0x829A), "aperture": number(&shot, 0x829D), "iso": number(&shot, 0x8827), "focal": number(&shot, 0x920A),
        "latitude": angle(2, 1), "longitude": angle(4, 3),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_says_what_it_did() {
        // One table with the name of the camera, and one with the exposure.
        let mut notes = b"MM\0\x2A\0\0\0\x08".to_vec();
        let entry = |tag: u16, kind: u16, count: u32, value: u32| [&tag.to_be_bytes()[..], &kind.to_be_bytes(), &count.to_be_bytes(), &value.to_be_bytes()].concat();
        notes.extend([0, 2]);
        notes.extend(entry(0x0110, 2, 6, 38));
        notes.extend(entry(0x8769, 4, 1, 44));
        notes.extend([0; 4]);
        assert_eq!(notes.len(), 38);
        notes.extend(b"Box 1\0");
        notes.extend([0, 2]);
        notes.extend(entry(0x829A, 5, 1, 74));
        notes.extend(entry(0x8827, 3, 1, 400 << 16));
        notes.extend([0; 4]);
        assert_eq!(notes.len(), 74);
        notes.extend([0, 0, 0, 1, 0, 0, 0, 200]);
        let mut picture = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 2, 0xFF, 0xE1];
        picture.extend(((notes.len() + 8) as u16).to_be_bytes());
        picture.extend(b"Exif\0\0");
        picture.extend(&notes);
        let about = camera(&picture).unwrap();
        assert_eq!((about["model"].as_str(), about["exposure"].as_f64(), about["iso"].as_f64()), (Some("Box 1"), Some(0.005), Some(400.0)));
        assert!(about["latitude"].is_null());
        // Half a picture, or a broken one, is no reason to fall over.
        for end in 0..picture.len() {
            camera(&picture[..end]);
        }
        for at in 0..picture.len() {
            let mut broken = picture.clone();
            broken[at] = 0xFF;
            camera(&broken);
        }
    }

    #[test]
    fn only_what_is_there_is_told_about_a_song() {
        let found = json!({
            "streams": [
                { "codec_type": "video", "codec_name": "mjpeg", "width": 500, "disposition": { "attached_pic": 1 } },
                { "codec_type": "audio", "codec_name": "opus", "sample_rate": "48000", "channels": 2, "tags": { "ARTIST": "Somebody" } },
            ],
            "format": { "duration": "61.5", "tags": { "title": "Song", "encoder": "x" } },
        });
        let about = sound_and_film(&found);
        assert_eq!(about, json!({ "seconds": 61.5, "sound": "opus", "channels": 2, "samples": 48000.0, "title": "Song", "artist": "Somebody" }));
        assert_eq!(sound_and_film(&Value::Null), json!({}));
    }

    #[test]
    fn rights_are_three_digits() {
        assert_eq!(good_mode("640").unwrap(), 0o640);
        for bad in ["", "64", "0640", "089", "+64", "240", "7777"] {
            assert!(good_mode(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn read_only_goes_on_and_off() {
        let path = std::env::temp_dir().join(format!("uos-facts-{}", std::process::id()));
        fs::write(&path, "x").unwrap();
        give(&path, 0o640).unwrap();
        // The disk of the test may have no place for notes.
        if attributes::write(&path, KEPT, "640").is_ok() {
            assert!(refuse_read_only(&path).is_err());
            give(&path, 0o440).unwrap();
            with_leave(&path, || attributes::write(&path, attributes::COMMENT, "hello")).unwrap();
            assert_eq!((mode_of(&path).unwrap(), attributes::read(&path, attributes::COMMENT).as_deref()), (0o440, Some("hello")));
        }
        fs::remove_file(&path).unwrap();
    }
}
