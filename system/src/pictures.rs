//! What Photos saves: a picture that was changed, and copies of one in another format or size.
//! The first version of a changed picture is kept, so the user can always go back to it.

use crate::capture::decode;
use crate::files::{existing, free, good_name, home, kind_of, why};
use crate::run::Answer;
use serde_json::Value;
use std::fs::{self, File};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const LARGEST: usize = 80_000_000;

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let text = |at: usize| args.get(at).and_then(Value::as_str).unwrap_or_default();
    match name {
        "pictures.save" => save(text(0), text(1)),
        "pictures.add" => add(text(0), text(1), text(2)),
        "pictures.changed" => Ok(first_version(&existing(text(0))?).is_some().into()),
        "pictures.revert" => revert(text(0)),
        _ => Err(format!("Unknown request: {name}")),
    }
}

/// What the bytes are, by how they begin: the usual end of such a file.
fn format_of(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Some("png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        [b'%', b'P', b'D', b'F', b'-', ..] => Some("pdf"),
        _ => None,
    }
}

fn end_of(path: &Path) -> String {
    let end = path.extension().and_then(|end| end.to_str()).unwrap_or_default().to_ascii_lowercase();
    if end == "jpeg" { "jpg".into() } else { end }
}

pub fn read(data: &str) -> Answer<(Vec<u8>, &'static str)> {
    let bytes = decode(data).filter(|bytes| bytes.len() <= LARGEST).ok_or("This picture is too large")?;
    let format = format_of(&bytes).ok_or("This is not a picture")?;
    Ok((bytes, format))
}

/// Writes the whole file first, and then puts it in the place of the old one. The time stays, so
/// the picture does not move to another day in Photos.
fn replace(path: &Path, bytes: &[u8]) -> Answer<()> {
    let old = path.metadata().map_err(why)?;
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(".part");
    let part = path.with_file_name(name);
    let written = fs::write(&part, bytes)
        .and_then(|()| fs::set_permissions(&part, old.permissions()).or_else(|_| Ok(())))
        .and_then(|()| match old.modified() {
            Ok(time) => File::options().write(true).open(&part)?.set_modified(time),
            Err(_) => Ok(()),
        })
        .and_then(|()| fs::rename(&part, path));
    written.inspect_err(|_| drop(fs::remove_file(&part))).map_err(why)
}

fn save(path: &str, data: &str) -> Answer<Value> {
    let full = existing(path)?;
    let (mut bytes, format) = read(data)?;
    if !full.is_file() || kind_of(&full, false) != "picture" || end_of(&full) != format {
        return Err("This picture cannot be saved in this format".into());
    }
    keep_first(&full)?;
    if format == "jpg" {
        let first = first_version(&full).unwrap_or_else(|| full.clone());
        if let Some(about) = fs::read(first).ok().and_then(|old| about_photo(&old)) {
            bytes.splice(2..2, about).for_each(drop);
        }
    }
    replace(&full, &bytes)?;
    Ok(Value::Null)
}

/// A new file beside a picture. Returns its path.
fn add(beside: &str, name: &str, data: &str) -> Answer<Value> {
    let full = existing(beside)?;
    let folder = if full.is_dir() { full.as_path() } else { full.parent().ok_or("There is no folder for it")? };
    let (bytes, format) = read(data)?;
    let file = free(folder, good_name(&format!("{}.{format}", name.trim()))?);
    fs::write(&file, bytes).inspect_err(|_| drop(fs::remove_file(&file))).map_err(why)?;
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let place = if full.is_dir() { beside } else { beside.rsplit_once('/').map_or("", |(place, _)| place) };
    Ok(if place.is_empty() { name.into() } else { format!("{place}/{name}").into() })
}

/* ---------- The first version ---------- */

fn store() -> PathBuf {
    home().join(".local/share/universal-os/originals")
}

/// A number made from bytes, the same in every version of the system (FNV-1a).
pub fn number_of(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |all, byte| (all ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

/// The folder of one picture: a number made from its path.
fn drawer(full: &Path) -> PathBuf {
    let number = number_of(full.as_os_str().as_bytes());
    store().join(format!("{number:016x}"))
}

fn first_version(full: &Path) -> Option<PathBuf> {
    let drawer = drawer(full);
    let belongs = fs::read(drawer.join("path")).is_ok_and(|path| path == full.as_os_str().as_bytes());
    Some(drawer.join("original")).filter(|file| belongs && file.is_file())
}

fn keep_first(full: &Path) -> Answer<()> {
    if first_version(full).is_some() {
        return Ok(());
    }
    tidy();
    let drawer = drawer(full);
    let _ = fs::remove_dir_all(&drawer);
    let kept = fs::create_dir_all(&drawer).and_then(|()| {
        let copy = drawer.join("original");
        fs::copy(full, &copy)?;
        File::options().write(true).open(&copy)?.set_modified(full.metadata()?.modified()?)?;
        fs::write(drawer.join("path"), full.as_os_str().as_bytes())
    });
    kept.inspect_err(|_| drop(fs::remove_dir_all(&drawer))).map_err(|error| format!("The original version could not be kept: {}", why(error)))
}

/// First versions of pictures that are gone are not needed any more. A picture on a disk that is
/// not there just now can come back, so only those at home count.
fn tidy() {
    let home = home().canonicalize().unwrap_or_else(|_| home());
    for drawer in fs::read_dir(store()).into_iter().flatten().flatten() {
        let Ok(path) = fs::read(drawer.path().join("path")) else { continue };
        let path = Path::new(std::ffi::OsStr::from_bytes(&path));
        if path.starts_with(&home) && !path.exists() {
            let _ = fs::remove_dir_all(drawer.path());
        }
    }
}

fn revert(path: &str) -> Answer<Value> {
    let full = existing(path)?;
    let first = first_version(&full).ok_or("The original version no longer exists")?;
    replace(&full, &fs::read(&first).map_err(why)?)?;
    let _ = fs::remove_dir_all(drawer(&full));
    Ok(Value::Null)
}

/* ---------- When and where a photo was taken ---------- */

/// One line of a table: the tag, the kind of its values, how many, and the bytes.
type Line = (u16, u16, u32, Vec<u8>);

/// What stays with a photo that was changed: the time, the place, the camera and its settings.
/// Small copies of the old picture are not taken over, because they would show what was cut off
/// or hidden.
const FROM_MAIN: [u16; 6] = [0x010e, 0x010f, 0x0110, 0x0132, 0x013b, 0x8298];
const FROM_CAMERA: [u16; 14] = [0x829a, 0x829d, 0x8827, 0x9003, 0x9004, 0x9010, 0x9011, 0x9012, 0x9204, 0x920a, 0xa405, 0xa433, 0xa434, 0x9209];
const CAMERA: u16 = 0x8769;
const PLACE: u16 = 0x8825;

struct Tables<'a> {
    bytes: &'a [u8],
    is_big: bool,
}

impl Tables<'_> {
    fn short(&self, at: usize) -> Option<u16> {
        let two = self.bytes.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if self.is_big { u16::from_be_bytes(two) } else { u16::from_le_bytes(two) })
    }
    fn long(&self, at: usize) -> Option<u32> {
        let four = self.bytes.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if self.is_big { u32::from_be_bytes(four) } else { u32::from_le_bytes(four) })
    }
    /// The lines of the table that begins there.
    fn lines(&self, at: usize) -> Vec<Line> {
        let line = |at: usize| {
            let (tag, kind, count) = (self.short(at)?, self.short(at + 2)?, self.long(at + 4)?);
            let one = *[1, 1, 2, 4, 8, 1, 1, 2, 4, 8, 4, 8].get(usize::from(kind).checked_sub(1)?)?;
            let size = usize::try_from(count).ok()?.checked_mul(one).filter(|size| *size < 32_000)?;
            let from = if size <= 4 { at + 8 } else { self.long(at + 8)? as usize };
            Some((tag, kind, count, self.bytes.get(from..from.checked_add(size)?)?.to_vec()))
        };
        let count = usize::from(self.short(at).unwrap_or(0)).min(200);
        (0..count).filter_map(|number| line(at + 2 + number * 12)).collect()
    }
    fn write_short(&self, number: u16) -> [u8; 2] {
        if self.is_big { number.to_be_bytes() } else { number.to_le_bytes() }
    }
    fn write_long(&self, number: usize) -> [u8; 4] {
        let number = number as u32;
        if self.is_big { number.to_be_bytes() } else { number.to_le_bytes() }
    }
    /// A table as bytes. What does not fit into a line comes behind it.
    fn write(&self, lines: &[Line], start: usize) -> Vec<u8> {
        let mut table = self.write_short(lines.len() as u16).to_vec();
        let mut more = Vec::new();
        for (tag, kind, count, value) in lines {
            table.extend(self.write_short(*tag));
            table.extend(self.write_short(*kind));
            table.extend(self.write_long(*count as usize));
            if value.len() <= 4 {
                table.extend(value.iter().copied().chain([0; 4]).take(4));
            } else {
                table.extend(self.write_long(start + 6 + lines.len() * 12 + more.len()));
                more.extend(value);
                more.resize(more.len().next_multiple_of(2), 0);
            }
        }
        table.extend([0; 4]);
        table.extend(more);
        table
    }
}

/// The part of a JPEG file with the tables, without its head.
fn tables_in(jpeg: &[u8]) -> Option<&[u8]> {
    let mut at = 2;
    loop {
        let [0xff, mark, high, low] = *jpeg.get(at..at + 4)? else { return None };
        // The picture itself begins.
        if mark == 0xda {
            return None;
        }
        let end = at + 2 + usize::from(u16::from_be_bytes([high, low]));
        let part = jpeg.get(at + 4..end)?;
        if mark == 0xe1 && part.starts_with(b"Exif\0\0") {
            return Some(&part[6..]);
        }
        at = end;
    }
}

/// What is known about a photo, ready to be put behind the first two bytes of a JPEG file.
fn about_photo(jpeg: &[u8]) -> Option<Vec<u8>> {
    let bytes = tables_in(jpeg)?;
    let old = Tables { bytes, is_big: bytes.starts_with(b"MM") };
    if old.short(2)? != 42 {
        return None;
    }
    let all = old.lines(old.long(4)? as usize);
    let table = |tag: u16| {
        let line = all.iter().find(|line| line.0 == tag && line.3.len() == 4)?;
        let four = line.3.as_slice().try_into().ok()?;
        Some(old.lines(if old.is_big { u32::from_be_bytes(four) } else { u32::from_le_bytes(four) } as usize))
    };
    let mut main: Vec<Line> = all.iter().filter(|line| FROM_MAIN.contains(&line.0)).cloned().collect();
    let camera: Vec<Line> = table(CAMERA).unwrap_or_default().into_iter().filter(|line| FROM_CAMERA.contains(&line.0)).collect();
    let place = table(PLACE).unwrap_or_default();
    // First with empty addresses, to know how long the first table is.
    main.push((CAMERA, 4, 1, vec![0; 4]));
    main.push((PLACE, 4, 1, vec![0; 4]));
    main.sort_by_key(|line| line.0);
    let camera_at = 8 + old.write(&main, 8).len();
    let camera = old.write(&camera, camera_at);
    let place_at = camera_at + camera.len();
    for line in &mut main {
        match line.0 {
            CAMERA => line.3 = old.write_long(camera_at).to_vec(),
            PLACE => line.3 = old.write_long(place_at).to_vec(),
            _ => {}
        }
    }
    let mut tables = if old.is_big { b"MM".to_vec() } else { b"II".to_vec() };
    tables.extend(old.write_short(42));
    tables.extend(old.write_long(8));
    tables.extend(old.write(&main, 8));
    tables.extend(camera);
    tables.extend(old.write(&place, place_at));
    let length = u16::try_from(tables.len() + 8).ok()?;
    let mut part = vec![0xff, 0xe1];
    part.extend(length.to_be_bytes());
    part.extend(b"Exif\0\0");
    part.extend(tables);
    Some(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_known_by_how_it_begins() {
        assert_eq!(format_of(b"\x89PNG\r\n\x1a\n..."), Some("png"));
        assert_eq!(format_of(b"\xff\xd8\xff\xe0"), Some("jpg"));
        assert_eq!(format_of(b"RIFF....WEBPVP8 "), Some("webp"));
        assert_eq!(format_of(b"%PDF-1.4"), Some("pdf"));
        for bytes in [&b"<svg>"[..], b"#!/bin/sh", b"", b"RIFF....WAVE"] {
            assert_eq!(format_of(bytes), None);
        }
        assert_eq!(end_of(Path::new("a/B.JPEG")), "jpg");
    }

    /// A photo as a camera writes it, with a small copy of itself and a turned picture.
    fn photo(is_big: bool) -> Vec<u8> {
        let mut tables = if is_big { b"MM".to_vec() } else { b"II".to_vec() };
        let made = Tables { bytes: &[], is_big };
        tables.extend(made.write_short(42));
        tables.extend(made.write_long(8));
        let camera_at = 300;
        let place_at = 400;
        let main = [
            (0x010f, 2, 8, b"Example\0".to_vec()),
            (0x0112, 3, 1, made.write_short(6).to_vec()),
            (CAMERA, 4, 1, made.write_long(camera_at).to_vec()),
            (PLACE, 4, 1, made.write_long(place_at).to_vec()),
        ];
        tables.extend(made.write(&main, 8));
        tables.resize(camera_at, 0);
        tables.extend(made.write(&[(0x9003, 2, 20, b"2026:12-24 10:11:12\0".to_vec()), (0x927c, 7, 12, b"SMALLPICTURE".to_vec())], camera_at));
        tables.resize(place_at, 0);
        tables.extend(made.write(&[(0x0001, 2, 2, b"N\0".to_vec()), (0x0002, 5, 1, vec![1; 8])], place_at));
        let mut file = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xe1];
        file.extend((tables.len() as u16 + 8).to_be_bytes());
        file.extend(b"Exif\0\0");
        file.extend(tables);
        file.extend([0xff, 0xda, 0, 2, 0xff, 0xd9]);
        file
    }

    #[test]
    fn time_and_place_stay_and_small_copies_do_not() {
        for is_big in [true, false] {
            let part = about_photo(&photo(is_big)).unwrap();
            let mut file = vec![0xff, 0xd8];
            file.extend(&part);
            file.extend([0xff, 0xda, 0, 2]);
            let bytes = tables_in(&file).unwrap();
            let tables = Tables { bytes, is_big };
            let main = tables.lines(8);
            let tags: Vec<u16> = main.iter().map(|line| line.0).collect();
            assert_eq!(tags, [0x010f, CAMERA, PLACE]);
            assert_eq!(main[0].3, b"Example\0");
            let at = |line: &Line| {
                let four = line.3.as_slice().try_into().unwrap();
                (if is_big { u32::from_be_bytes(four) } else { u32::from_le_bytes(four) }) as usize
            };
            let camera = tables.lines(at(&main[1]));
            assert_eq!(camera, [(0x9003, 2, 20, b"2026:12-24 10:11:12\0".to_vec())]);
            assert_eq!(tables.lines(at(&main[2])).len(), 2);
            assert!(!part.windows(5).any(|bytes| bytes == b"SMALL"));
        }
    }

    #[test]
    fn broken_photos_are_no_trouble() {
        let whole = photo(false);
        for length in 0..whole.len() {
            let _ = about_photo(&whole[..length]);
        }
        for at in 0..whole.len() {
            let mut file = whole.clone();
            file[at] = 0xff;
            let _ = about_photo(&file);
        }
        assert_eq!(about_photo(b"\x89PNG\r\n\x1a\n"), None);
    }

    #[test]
    fn a_changed_picture_goes_back() {
        let folder = std::env::temp_dir().join(format!("uos-pictures-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Beach.png");
        fs::write(&file, b"first").unwrap();
        let time = file.metadata().unwrap().modified().unwrap();
        replace(&file, b"second").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"second");
        assert_eq!(file.metadata().unwrap().modified().unwrap(), time);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        assert_eq!(drawer(&file), drawer(&file));
        assert_ne!(drawer(&file), drawer(&folder));
        fs::remove_dir_all(&folder).unwrap();
    }
}
