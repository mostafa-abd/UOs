//! The pictures in Notes. The page keeps the text of the notes, and each picture is a file of its
//! own, named after what is in it, so the same picture is there only once.

use crate::files::{home, why};
use crate::pictures;
use crate::run::Answer;
use serde_json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

fn store() -> PathBuf {
    home().join(".local/share/universal-os/notes")
}

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let text = args.first().and_then(Value::as_str).unwrap_or_default();
    match name {
        "notes.keep" => keep(&store(), text).map(Value::from),
        "notes.drop" => drop_one(&store(), text),
        _ => Err(format!("Unknown request: {name}")),
    }
}

/// Only names that this file gives, so no other file can be meant.
fn is_ours(name: &str) -> bool {
    let end = |end| ["jpg", "png", "webp"].contains(&end);
    name.split_once('.').is_some_and(|(start, last)| {
        start.len() == 16 && start.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) && end(last)
    })
}

fn keep(folder: &Path, data: &str) -> Answer<String> {
    let (bytes, format) = pictures::read(data)?;
    if format == "pdf" {
        return Err("This is not a picture".into());
    }
    let name = format!("{:016x}.{format}", pictures::number_of(&bytes));
    let file = folder.join(&name);
    if !file.exists() {
        fs::create_dir_all(folder).map_err(why)?;
        let part = folder.join(format!("{name}.part"));
        fs::write(&part, bytes).and_then(|()| fs::rename(&part, &file)).inspect_err(|_| drop(fs::remove_file(&part))).map_err(why)?;
    }
    Ok(name)
}

fn drop_one(folder: &Path, name: &str) -> Answer<Value> {
    if !is_ours(name) {
        return Err("This is not a picture of a note".into());
    }
    match fs::remove_file(folder.join(name)) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(why(error)),
        _ => Ok(Value::Null),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::base64;

    #[test]
    fn a_picture_is_kept_once_and_only_ours_are_dropped() {
        let folder = std::env::temp_dir().join(format!("notes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let data = base64(b"\x89PNG\r\n\x1a\nmore");
        let name = keep(&folder, &data).unwrap();
        assert!(is_ours(&name) && name.ends_with(".png"));
        assert_eq!(keep(&folder, &data).unwrap(), name);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        assert!(keep(&folder, &base64(b"%PDF-1.7")).is_err());
        assert!(keep(&folder, "text").is_err());
        for other in ["", "../x.png", "0123456789abcdef.png/..", "0123456789ABCDEF.png", "0123456789abcdef.txt", "0123456789abcdef.png.part"] {
            assert!(drop_one(&folder, other).is_err(), "{other}");
        }
        drop_one(&folder, &name).unwrap();
        drop_one(&folder, &name).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&folder);
    }
}
