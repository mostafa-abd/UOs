//! The files of the user. Every path has to be inside the home folder.

use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::ffi::CString;
use std::fs;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

const TAG: &str = "user.universal-os.tag";

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| "/".into(), PathBuf::from)
}

fn trash() -> PathBuf {
    home().join(".local/share/Trash")
}

fn why(error: std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match error.kind() {
        NotFound => "This item is not there any more".into(),
        PermissionDenied => "You are not allowed to change this item".into(),
        AlreadyExists => "There is already an item with this name".into(),
        StorageFull => "The disk is full".into(),
        _ => error.to_string(),
    }
}

/// The passwords of Mail are here, and the page never needs them.
const PRIVATE: &str = ".config/universal-os/mail";

/// Refuses the private folder, what is in it, and the folders around it: whoever could move or
/// copy one of those would take it along. The files next to it can still be used.
fn refuse_private(home: &Path, full: &Path) -> Answer<()> {
    let private = home.join(PRIVATE);
    if full.starts_with(&private) || (full != home && private.starts_with(full)) {
        return Err("This place cannot be opened".into());
    }
    Ok(())
}

/// Turns "Documents/plan.txt" into a full path. Links that lead out of the home folder are refused.
fn inside(path: &str) -> Answer<PathBuf> {
    let relative = Path::new(path);
    if relative.components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err("This place cannot be opened".into());
    }
    let home = home().canonicalize().map_err(why)?;
    let full = home.join(relative);
    let folder = match full.parent() {
        Some(parent) if full != home => parent.canonicalize().map_err(why)?,
        _ => home.clone(),
    };
    if !folder.starts_with(&home) {
        return Err("This place is outside your files".into());
    }
    // The folder can have been a link, so its real place counts.
    let full = full.file_name().filter(|_| full != home).map_or(full.clone(), |name| folder.join(name));
    refuse_private(&home, &full)?;
    Ok(full)
}

/// The same for something that is read or listed, where the last part may be a link too.
fn existing(path: &str) -> Answer<PathBuf> {
    let full = inside(path)?.canonicalize().map_err(why)?;
    let home = home().canonicalize().map_err(why)?;
    refuse_private(&home, &full)?;
    if full.starts_with(home) { Ok(full) } else { Err("This place is outside your files".into()) }
}

fn good_name(name: &str) -> Answer<&str> {
    let name = name.trim();
    if name.is_empty() || name.starts_with('.') || name.len() > 250 || name.contains(['/', '\0']) {
        return Err("This name cannot be used".into());
    }
    Ok(name)
}

/// "Plan.txt" becomes "Plan 2.txt" when there is one already.
fn free(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    if path.symlink_metadata().is_err() {
        return path;
    }
    let (base, end) = match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    };
    (2..).map(|count| folder.join(format!("{base} {count}{end}"))).find(|path| path.symlink_metadata().is_err()).unwrap()
}

fn kind_of(path: &Path, is_folder: bool) -> &'static str {
    if is_folder {
        return "folder";
    }
    let end = path.extension().and_then(|end| end.to_str()).unwrap_or_default().to_ascii_lowercase();
    match end.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "svg" | "bmp" => "picture",
        "mp3" | "ogg" | "oga" | "opus" | "flac" | "m4a" | "wav" | "aac" => "audio",
        "mp4" | "webm" | "mkv" | "mov" | "m4v" | "ogv" => "video",
        "txt" | "md" | "log" | "csv" | "json" | "xml" | "ini" | "conf" | "sh" | "py" | "js" | "css" => "text",
        "exe" | "msi" | "apk" => "installer",
        _ => "file",
    }
}

fn c_path(path: &Path) -> CString {
    CString::new(path.as_os_str().as_bytes()).unwrap_or_default()
}

fn tag_of(path: &Path) -> Option<String> {
    let (path, name) = (c_path(path), CString::new(TAG).unwrap());
    let mut value = [0u8; 16];
    let size = unsafe { libc::getxattr(path.as_ptr(), name.as_ptr(), value.as_mut_ptr().cast(), value.len()) };
    (size > 0).then(|| String::from_utf8_lossy(&value[..size as usize]).into_owned())
}

pub fn set_tag(path: &str, tag: &str) -> Answer<Value> {
    let full = existing(path)?;
    if tag.len() > 15 || !tag.bytes().all(|letter| letter.is_ascii_lowercase()) {
        return Err("Unknown tag".into());
    }
    let (path, name) = (c_path(&full), CString::new(TAG).unwrap());
    let result = unsafe {
        if tag.is_empty() {
            libc::removexattr(path.as_ptr(), name.as_ptr())
        } else {
            libc::setxattr(path.as_ptr(), name.as_ptr(), tag.as_ptr().cast(), tag.len(), 0)
        }
    };
    if result == 0 { Ok(Value::Null) } else { Err(why(std::io::Error::last_os_error())) }
}

fn describe(path: &Path) -> Option<Value> {
    let name = path.file_name()?.to_str()?;
    let about = path.metadata().ok()?;
    let time = |time: std::io::Result<std::time::SystemTime>| {
        time.ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map(|time| time.as_millis() as u64)
    };
    Some(json!({
        "name": name, "kind": kind_of(path, about.is_dir()), "bytes": about.len(),
        "modified": time(about.modified()), "created": time(about.created()).or(time(about.modified())),
        "tag": tag_of(path),
    }))
}

pub fn list(path: &str) -> Answer<Value> {
    let mut items: Vec<Value> = fs::read_dir(existing(path)?)
        .map_err(why)?
        .flatten()
        .filter(|entry| !entry.file_name().as_bytes().starts_with(b"."))
        .filter_map(|entry| describe(&entry.path()))
        .collect();
    items.sort_by_key(|item| item["name"].as_str().unwrap_or_default().to_lowercase());
    Ok(items.into())
}

/// Pictures or music in a folder and in the folders below it, newest first.
pub fn collect(path: &str, kind: &str) -> Answer<Value> {
    let root = existing(path)?;
    let mut found = Vec::new();
    let mut folders = vec![(root.clone(), 0)];
    while let Some((folder, depth)) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.file_type() else { continue };
            if entry.file_name().as_bytes().starts_with(b".") || about.is_symlink() || found.len() >= 2000 {
                continue;
            }
            let full = entry.path();
            if about.is_dir() {
                if depth < 6 {
                    folders.push((full, depth + 1));
                }
            } else if kind_of(&full, false) == kind {
                if let (Some(mut item), Some(place)) = (describe(&full), full.strip_prefix(&root).ok().and_then(Path::to_str)) {
                    item["path"] = if path.is_empty() { place.into() } else { format!("{path}/{place}").into() };
                    found.push(item);
                }
            }
        }
    }
    found.sort_by_key(|item| std::cmp::Reverse(item["modified"].as_u64()));
    Ok(found.into())
}

pub fn make_folder(path: &str, name: &str) -> Answer<Value> {
    let full = free(&existing(path)?, good_name(name)?);
    fs::create_dir(&full).map_err(why)?;
    Ok(name_of(&full))
}

fn name_of(path: &Path) -> Value {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).into()
}

/// Moves without ever replacing what is already there.
fn move_to(from: &Path, to: &Path) -> Answer<()> {
    let (old, new) = (c_path(from), c_path(to));
    let done = unsafe {
        libc::renameat2(libc::AT_FDCWD, old.as_ptr(), libc::AT_FDCWD, new.as_ptr(), libc::RENAME_NOREPLACE)
    };
    if done == 0 { Ok(()) } else { Err(why(std::io::Error::last_os_error())) }
}

pub fn rename(path: &str, name: &str) -> Answer<Value> {
    let full = inside(path)?;
    let folder = full.parent().ok_or("This item has no folder")?;
    let new = free(folder, good_name(name)?);
    move_to(&full, &new)?;
    Ok(name_of(&new))
}

pub fn duplicate(path: &str) -> Answer<Value> {
    let full = existing(path)?;
    let name = full.file_name().and_then(|name| name.to_str()).ok_or("This name cannot be used")?;
    let (base, end) = match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    };
    let new = free(full.parent().ok_or("This item has no folder")?, &format!("{base} copy{end}"));
    copy_to(&full, &new)?;
    Ok(name_of(&new))
}

/// Copies a file or a whole folder with its dates and tags. Half a copy is removed again.
fn copy_to(from: &Path, to: &Path) -> Answer<()> {
    if to.starts_with(from) {
        return Err("A folder cannot be put into itself".into());
    }
    let (old, new) = (from.to_string_lossy(), to.to_string_lossy());
    run("cp", &["--archive", "--no-target-directory", "--", &old, &new], 3600).map(drop).map_err(|reason| {
        let _ = if to.is_dir() { fs::remove_dir_all(to) } else { fs::remove_file(to) };
        match reason {
            reason if reason.ends_with("No space left on device") => "The disk is full".into(),
            reason if reason.ends_with("Permission denied") => "You are not allowed to copy this item".into(),
            reason => reason,
        }
    })
}

/// Puts a copy of an item into another folder and returns its name there.
pub fn copy(path: &str, folder: &str) -> Answer<Value> {
    let full = existing(path)?;
    let name = full.file_name().and_then(|name| name.to_str()).ok_or("This name cannot be used")?;
    let new = free(&existing(folder)?, name);
    copy_to(&full, &new)?;
    Ok(name_of(&new))
}

/// Copies a file of the user for Mail. The size is checked again when it is read.
pub fn copy_out(path: &str, to: &Path) -> Answer<()> {
    let full = existing(path)?;
    let about = full.metadata().map_err(why)?;
    if !about.is_file() || about.len() > 25 << 20 {
        return Err("Only files of up to 25 MB can go with a letter".into());
    }
    fs::copy(full, to).map(drop).map_err(why)
}

/// Moves a file that Mail made to the files of the user and returns its name there.
pub fn take_in(from: &Path, folder: &str, name: &str) -> Answer<Value> {
    let new = free(&existing(folder)?, good_name(name)?);
    move_to(from, &new)?;
    Ok(name_of(&new))
}

/// Moves an item into another folder and returns its name there.
pub fn move_into(path: &str, folder: &str) -> Answer<Value> {
    let full = inside(path)?;
    let folder = existing(folder)?;
    let name = full.file_name().and_then(|name| name.to_str()).ok_or("This name cannot be used")?;
    if folder.starts_with(&full) {
        return Err("A folder cannot be put into itself".into());
    }
    if full.parent() == Some(&*folder) {
        return Ok(name.into());
    }
    let new = free(&folder, name);
    move_to(&full, &new)?;
    Ok(name_of(&new))
}

/* ---------- Trash, in the folder and format that all desktops share ---------- */

fn encode(path: &Path) -> String {
    let safe = |byte: &u8| byte.is_ascii_alphanumeric() || b"/-_.~".contains(byte);
    path.as_os_str().as_bytes().iter().map(|byte| if safe(byte) { (*byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}

fn decode(text: &str) -> PathBuf {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        let value = after.get(..2).and_then(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok());
        match (first, value) {
            (b'%', Some(value)) => {
                bytes.push(value);
                rest = &after[2..];
            }
            _ => {
                bytes.push(*first);
                rest = after;
            }
        }
    }
    PathBuf::from(std::ffi::OsString::from(String::from_utf8_lossy(&bytes).into_owned()))
}

pub fn throw_away(path: &str) -> Answer<Value> {
    let full = inside(path)?;
    let name = full.file_name().and_then(|name| name.to_str()).ok_or("This item cannot be moved")?;
    if path.is_empty() || full.symlink_metadata().is_err() {
        return Err("This item is not there any more".into());
    }
    let (files, info) = (trash().join("files"), trash().join("info"));
    fs::create_dir_all(&files).and_then(|()| fs::create_dir_all(&info)).map_err(why)?;
    let target = free(&files, name);
    let date = run("date", &["+%Y-%m-%dT%H:%M:%S"], 5)?;
    let note = info.join(format!("{}.trashinfo", target.file_name().unwrap_or_default().to_string_lossy()));
    fs::write(&note, format!("[Trash Info]\nPath={}\nDeletionDate={}\n", encode(&full), date.trim())).map_err(why)?;
    if let Err(reason) = move_to(&full, &target) {
        let _ = fs::remove_file(note);
        return Err(reason);
    }
    Ok(Value::Null)
}

pub fn list_trash() -> Answer<Value> {
    let entries = fs::read_dir(trash().join("files")).into_iter().flatten().flatten();
    Ok(entries.filter_map(|entry| describe(&entry.path())).collect())
}

pub fn put_back(name: &str) -> Answer<Value> {
    let from = trash().join("files").join(good_trash_name(name)?);
    let note = trash().join("info").join(format!("{name}.trashinfo"));
    let about = fs::read_to_string(&note).map_err(why)?;
    let old = about.lines().find_map(|line| line.strip_prefix("Path=")).map(decode).ok_or("Its old place is not known")?;
    let home = home().canonicalize().map_err(why)?;
    let folder = old.parent().and_then(|folder| folder.canonicalize().ok());
    let folder = folder.filter(|folder| folder.starts_with(&home)).unwrap_or(home);
    let old_name = old.file_name().and_then(|name| name.to_str()).unwrap_or(name);
    move_to(&from, &free(&folder, old_name))?;
    let _ = fs::remove_file(note);
    Ok(Value::Null)
}

fn good_trash_name(name: &str) -> Answer<&str> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        return Err("This item is not in the Trash".into());
    }
    Ok(name)
}

pub fn empty_trash() -> Answer<Value> {
    for part in ["files", "info"] {
        for entry in fs::read_dir(trash().join(part)).into_iter().flatten().flatten() {
            let path = entry.path();
            // Links are deleted themselves, never what they point to.
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder { fs::remove_dir_all(path) } else { fs::remove_file(path) }.map_err(why)?;
        }
    }
    Ok(Value::Null)
}

/// The beginning of a text file, for a preview.
pub fn read_text(path: &str) -> Answer<Value> {
    let mut bytes = Vec::new();
    let file = fs::File::open(existing(path)?).map_err(why)?;
    file.take(200_000).read_to_end(&mut bytes).map_err(why)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned().into())
}

/// A whole picture, which the page needs to make a smaller copy for the wallpaper.
pub fn read_picture(path: &str) -> Answer<Value> {
    const LARGEST: u64 = 60_000_000;
    let file = fs::File::open(existing(path)?).map_err(why)?;
    let about = file.metadata().map_err(why)?;
    if !about.is_file() || about.len() > LARGEST {
        return Err("This picture is too large".into());
    }
    let mut bytes = Vec::new();
    file.take(LARGEST).read_to_end(&mut bytes).map_err(why)?;
    Ok(base64(&bytes).into())
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let all = (0..3).fold(0, |all, at| all << 8 | u32::from(*part.get(at).unwrap_or(&0)));
        for at in 0..4 {
            let letter = LETTERS[(all >> (18 - 6 * at)) as usize & 63];
            text.push(if at > part.len() { '=' } else { letter.into() });
        }
    }
    text
}

pub fn full_path(path: &str) -> Answer<String> {
    existing(path)?.into_os_string().into_string().map_err(|_| "This name cannot be used".into())
}

/// Folders every home has.
pub fn prepare() {
    for name in ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"] {
        let _ = fs::create_dir_all(home().join(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_written_as_text() {
        for (bytes, text) in [("", ""), ("M", "TQ=="), ("Ma", "TWE="), ("Man", "TWFu"), ("Many", "TWFueQ==")] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
        assert_eq!(base64(&[0xff, 0xfe, 0xfd]), "//79");
    }

    #[test]
    fn files_stay_inside_the_home_folder() {
        let home = std::env::temp_dir().join(format!("uos-files-{}", std::process::id()));
        fs::create_dir_all(home.join("Documents")).unwrap();
        std::env::set_var("HOME", &home);
        std::os::unix::fs::symlink("/etc", home.join("way-out")).unwrap();
        for path in ["../etc/passwd", "/etc/passwd", "Documents/../../x", "way-out", "way-out/passwd"] {
            assert!(read_text(path).is_err(), "{path} was opened");
            assert!(throw_away(path).is_err() || path == "way-out", "{path} was moved");
        }
        assert!(Path::new("/etc/passwd").exists());

        let private = home.join(PRIVATE);
        fs::create_dir_all(&private).unwrap();
        fs::write(private.join("accounts.json"), "secret").unwrap();
        std::os::unix::fs::symlink(&private, home.join("Documents/short-cut")).unwrap();
        std::os::unix::fs::symlink(home.join(".config"), home.join("settings")).unwrap();
        for path in [
            PRIVATE, ".config/universal-os/mail/accounts.json", ".config/universal-os", ".config",
            "Documents/short-cut/accounts.json", "settings/universal-os", "settings/universal-os/mail",
        ] {
            assert!(read_text(path).is_err() && list(path).is_err(), "{path} was opened");
            assert!(rename(path, "x").is_err(), "{path} was renamed");
            assert!(move_into(path, "Documents").is_err(), "{path} was moved");
            assert!(copy(path, "Documents").is_err() && duplicate(path).is_err(), "{path} was copied");
            assert!(throw_away(path).is_err(), "{path} was thrown away");
            assert!(make_folder(path, "x").is_err() && full_path(path).is_err(), "{path} was used");
        }
        assert_eq!(fs::read_to_string(private.join("accounts.json")).unwrap(), "secret");
        for link in ["Documents/short-cut", "settings"] {
            fs::remove_file(home.join(link)).unwrap();
        }

        fs::write(home.join("Documents/ملف 1%.txt"), "hello").unwrap();
        assert_eq!(rename("Documents/ملف 1%.txt", "b.txt").unwrap(), "b.txt");
        assert_eq!(duplicate("Documents/b.txt").unwrap(), "b copy.txt");
        assert_eq!(rename("Documents/b copy.txt", "b.txt").unwrap(), "b 2.txt");
        assert!(rename("Documents/b.txt", "../b.txt").is_err());
        assert!(rename("Documents/b.txt", ".hidden").is_err());
        assert_eq!(make_folder("Documents", "New").unwrap(), "New");
        assert_eq!(make_folder("Documents", "New").unwrap(), "New 2");

        fs::write(home.join("Documents/New/-in.txt"), "in").unwrap();
        assert_eq!(duplicate("Documents/New").unwrap(), "New copy");
        assert_eq!(read_text("Documents/New copy/-in.txt").unwrap(), "in");
        assert!(copy("Documents/New", "Documents/New").is_err());
        assert!(move_into("Documents/New", "Documents/New").is_err());
        assert!(copy("Documents/New", "../").is_err());
        assert!(move_into("Documents/New", "way-out").is_err());
        assert_eq!(copy("Documents/New/-in.txt", "Documents").unwrap(), "-in.txt");
        assert_eq!(move_into("Documents/-in.txt", "Documents/New").unwrap(), "-in 2.txt");
        assert_eq!(move_into("Documents/New copy", "").unwrap(), "New copy");
        assert_eq!(read_text("New copy/-in.txt").unwrap(), "in");

        throw_away("Documents/b.txt").unwrap();
        assert_eq!(list("Documents").unwrap().as_array().unwrap().len(), 3);
        put_back("b.txt").unwrap();
        assert_eq!(read_text("Documents/b.txt").unwrap(), "hello");
        throw_away("Documents/b.txt").unwrap();
        empty_trash().unwrap();
        assert!(list_trash().unwrap().as_array().unwrap().is_empty());
        assert!(Path::new("/etc/passwd").exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn names_in_the_trash_survive_the_way_there_and_back() {
        let path = Path::new("/home/live/ملف 100%/a b.txt");
        assert_eq!(decode(&encode(path)), path);
    }
}
