//! A drawing that was not saved yet, for the case that the computer or the desktop stops. Each one
//! has a folder with a picture for every layer, and a list that says how they belong together. The
//! list is written last, so it never names a picture that is not there.

use crate::files::{base64, full_path, home, why};
use crate::pictures;
use crate::run::Answer;
use crate::{safe, text};
use serde_json::{json, Value};
use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

const LIST: &str = "drawing.json";
const MOST_LAYERS: usize = 16;

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let number = || args.first().and_then(Value::as_u64).ok_or("This drawing has no number");
    match name {
        "drawing.keep" => keep(number()?, args.get(1).unwrap_or(&Value::Null), args.get(2).unwrap_or(&Value::Null)),
        "drawing.kept" => Ok(kept()),
        "drawing.read" => read(number()?, args.get(1).and_then(Value::as_str).unwrap_or_default()),
        "drawing.forget" => forget(number()?),
        _ => Err(format!("Unknown request: {name}")),
    }
}

fn place() -> PathBuf {
    let top = if cfg!(test) { std::env::temp_dir().join(format!("uos-drawing-{}", std::process::id())) } else { home() };
    top.join(".local/share/universal-os/drawing")
}

/// A drawing of a folder with a password is kept in that folder, never outside of it.
fn places() -> Vec<PathBuf> {
    let locked = crate::vault::cipher::all_open();
    std::iter::once(place()).chain(locked.iter().map(|folder| place_in(folder))).collect()
}

fn place_in(folder: &Path) -> PathBuf {
    folder.join(".universal-os/drawing")
}

/// Names that the page can give: "3-12.png" and nothing with a way in it.
fn is_name(name: &str) -> bool {
    name.strip_suffix(".png").is_some_and(|name| (1..=40).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_digit() || byte == b'-'))
}

fn layers(list: &Value) -> Option<Vec<&str>> {
    let layers = list["layers"].as_array().filter(|layers| (1..=MOST_LAYERS).contains(&layers.len()))?;
    layers.iter().map(|layer| layer["file"].as_str().filter(|name| is_name(name))).collect()
}

/// `pictures` holds only the layers that changed since the last time.
fn keep(number: u64, list: &Value, pictures: &Value) -> Answer<Value> {
    let names = layers(list).ok_or("This drawing cannot be kept")?;
    let top = text::place_for(list["path"].as_str())?.map_or_else(place, |folder| place_in(&folder));
    let folder = top.join(number.to_string());
    DirBuilder::new().recursive(true).mode(0o700).create(&folder).map_err(why)?;
    for (name, data) in pictures.as_object().into_iter().flatten() {
        if !names.contains(&name.as_str()) {
            return Err("This drawing cannot be kept".into());
        }
        let (bytes, format) = pictures::read(data.as_str().unwrap_or_default())?;
        if format != "png" {
            return Err("This drawing cannot be kept".into());
        }
        safe::write(&folder.join(name), &bytes, 0o600).map_err(why)?;
    }
    if names.iter().any(|name| !folder.join(name).is_file()) {
        return Err("A part of this drawing is missing".into());
    }
    let mut list = list.clone();
    list["number"] = number.into();
    safe::write(&folder.join(LIST), list.to_string().as_bytes(), 0o600).map_err(why)?;
    for entry in fs::read_dir(&folder).map_err(why)?.flatten() {
        let name = entry.file_name();
        if name != LIST && !names.iter().any(|one| name == *one) {
            let _ = fs::remove_file(entry.path());
        }
    }
    // It was saved in another place in between, and is kept there from now on.
    for other in places().into_iter().filter(|other| *other != top) {
        remove(&other.join(number.to_string()))?;
    }
    Ok(Value::Null)
}

/// Drawings outside whose pictures lie in this folder.
fn outside_of(folder: &Path) -> Vec<PathBuf> {
    let list = |drawing: &Path| serde_json::from_slice::<Value>(&fs::read(drawing.join(LIST)).ok()?).ok();
    let is_in = |list: Value| list["path"].as_str().and_then(|path| full_path(path).ok()).is_some_and(|full| Path::new(&full).starts_with(folder));
    let entries = fs::read_dir(place()).into_iter().flatten().flatten().map(|entry| entry.path());
    entries.filter(|drawing| list(drawing).is_some_and(is_in)).collect()
}

/// A folder is about to get a password, so the drawings of its pictures are kept in it. The answer is
/// what lies outside and has to go when the folder is locked.
pub fn take_into(folder: &Path) -> Answer<Vec<PathBuf>> {
    let outside = outside_of(folder);
    for drawing in &outside {
        let to = place_in(folder).join(drawing.file_name().unwrap_or_default());
        remove(&to)?;
        DirBuilder::new().recursive(true).mode(0o700).create(&to).map_err(why)?;
        let mut parts: Vec<_> = fs::read_dir(&drawing).map_err(why)?.flatten().map(|entry| entry.file_name()).collect();
        parts.sort_by_key(|name| name == LIST);
        for name in parts {
            fs::copy(drawing.join(&name), to.join(&name)).map_err(why)?;
        }
    }
    Ok(outside)
}

/// The lists of all drawings of which every part is there.
fn kept() -> Value {
    let mut lists = Vec::new();
    for entry in places().iter().flat_map(|place| fs::read_dir(place).into_iter().flatten().flatten()) {
        let Some(number) = entry.file_name().to_str().and_then(|name| name.parse::<u64>().ok()) else { continue };
        let list = fs::read(entry.path().join(LIST)).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok());
        let is_whole = |list: &Value| layers(list).is_some_and(|names| names.iter().all(|name| entry.path().join(name).is_file()));
        lists.extend(list.filter(|list| list["number"] == json!(number) && is_whole(list)));
    }
    lists.sort_by_key(|list| list["number"].as_u64());
    lists.into()
}

fn read(number: u64, name: &str) -> Answer<Value> {
    if !is_name(name) {
        return Err("This is not a part of a drawing".into());
    }
    let file = places().into_iter().map(|place| place.join(number.to_string()).join(name)).find(|file| file.is_file());
    let bytes = fs::read(file.ok_or("This part of the drawing does not exist")?).map_err(why)?;
    Ok(base64(&bytes).into())
}

fn forget(number: u64) -> Answer<Value> {
    for place in places() {
        remove(&place.join(number.to_string()))?;
    }
    Ok(Value::Null)
}

fn remove(folder: &Path) -> Answer<()> {
    // The list first: a power cut in between leaves nothing that looks whole.
    let gone = fs::remove_file(folder.join(LIST)).or_else(|error| if error.kind() == ErrorKind::NotFound { Ok(()) } else { Err(error) });
    let all = gone.and_then(|()| fs::remove_dir_all(folder));
    all.or_else(|error| if error.kind() == ErrorKind::NotFound { Ok(()) } else { Err(why(error)) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    const DOT: &str = "iVBORw0KGgo=";

    #[test]
    fn a_drawing_comes_back_with_its_layers() {
        let list = |files: &[&str]| json!({ "name": "Cat", "layers": files.iter().map(|file| json!({ "file": file })).collect::<Vec<_>>() });
        keep(5, &list(&["1-1.png", "2-1.png"]), &json!({ "1-1.png": DOT, "2-1.png": DOT })).unwrap();
        // Only what changed comes again, and what is not needed any more goes.
        keep(5, &list(&["1-1.png", "2-2.png"]), &json!({ "2-2.png": DOT })).unwrap();
        let folder = place().join("5");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
        assert_eq!(folder.metadata().unwrap().mode() & 0o777, 0o700);
        assert_eq!(folder.join("1-1.png").metadata().unwrap().mode() & 0o777, 0o600);
        assert_eq!(kept()[0]["name"], "Cat");
        assert_eq!(read(5, "2-2.png").unwrap(), DOT);

        assert!(keep(5, &list(&["1-1.png", "9-9.png"]), &json!({})).is_err(), "a part is missing");
        assert!(keep(6, &list(&["../x.png"]), &json!({ "../x.png": DOT })).is_err());
        assert!(keep(6, &list(&["1-1.png"]), &json!({ "7-7.png": DOT })).is_err());
        assert!(keep(6, &list(&["1-1.png"]), &json!({ "1-1.png": "aGVsbG8=" })).is_err(), "no picture");
        assert!(keep(6, &json!({ "layers": [] }), &json!({})).is_err());
        assert!(read(5, "../5/drawing.json").is_err());
        assert_eq!(kept().as_array().unwrap().len(), 1);

        fs::remove_file(folder.join("1-1.png")).unwrap();
        assert_eq!(kept(), json!([]), "half a drawing is none");
        forget(5).unwrap();
        forget(5).unwrap();
        assert!(!folder.exists());
        let _ = fs::remove_dir_all(std::env::temp_dir().join(format!("uos-drawing-{}", std::process::id())));
    }
}
