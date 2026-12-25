//! The icon that the user gave to a file, a folder or an alias. It is a short text such as
//! "color=#ff9a0a;symbol=star", "emoji=🎉" or "picture=<number>.webp", and the page draws it.
//!
//! The text lies at the item itself, so it moves along with it. Pictures lie in one folder, under
//! a name made from what is in them, and are never deleted: another item can have the same one.

use crate::attributes::{self, LOOK};
use crate::files::{self, home, why};
use crate::icons;
use crate::base64::read as from_base64;
use crate::run::Answer;
use crate::traces;
use crate::vault;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const LARGEST: usize = 400_000;

fn ours() -> PathBuf {
    let place = if cfg!(test) { std::env::temp_dir().join(format!("uos-looks-{}", std::process::id())) } else { home() };
    place.join(".local/share/universal-os")
}

/* ---------- The text ---------- */

fn is_picture(name: &str) -> bool {
    let number = name.strip_suffix(".webp").or_else(|| name.strip_suffix(".png"));
    number.is_some_and(|number| number.len() == 32 && number.bytes().all(|letter| matches!(letter, b'0'..=b'9' | b'a'..=b'f')))
}

fn is_emoji(text: &str) -> bool {
    let plain = |letter: char| letter.is_control() || letter.is_whitespace() || "<>&\"'=;\\".contains(letter);
    !text.is_empty() && text.len() <= 48 && !text.is_ascii() && !text.contains(plain)
}

/// A text of the page, or one from a disk of somebody else. Only what the page can draw counts.
pub fn is_good(look: &str) -> bool {
    let part = |part: &str| match part.split_once('=') {
        Some(("color", color)) => color.strip_prefix('#').is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|letter| letter.is_ascii_hexdigit())),
        Some(("symbol", name)) => (1..=24).contains(&name.len()) && name.bytes().all(|letter| letter.is_ascii_alphanumeric()),
        Some(("emoji", emoji)) => is_emoji(emoji),
        Some(("picture", name)) => is_picture(name),
        _ => false,
    };
    !look.is_empty() && look.len() <= 200 && look.split(';').all(part)
}

/* ---------- Items ---------- */

/// Links have no place for notes, so those of aliases are in a list, by the number of the link.
/// The number is used again after a link is deleted, but not together with the same time.
type Aliases = BTreeMap<String, String>;
static ALIASES: Mutex<Option<Aliases>> = Mutex::new(None);

fn aliases<T>(work: impl FnOnce(&mut Aliases, &Path) -> T) -> T {
    let file = ours().join("alias-icons.json");
    let mut known = ALIASES.lock().unwrap();
    let known = known.get_or_insert_with(|| fs::read_to_string(&file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default());
    work(known, &file)
}

fn number_of(link: &fs::Metadata) -> String {
    format!("{}.{}.{}", link.ino(), link.mtime(), link.mtime_nsec())
}

/// The look of an item. An alias without one of its own looks like its original.
pub fn of(path: &Path, about: &fs::Metadata) -> Option<String> {
    let own = about.is_symlink().then(|| aliases(|all, _| all.get(&number_of(about)).cloned())).flatten();
    own.or_else(|| attributes::read(path, LOOK)).filter(|look| is_good(look))
}

/// Gives an item another icon, or its first one back when `look` is empty.
pub fn set(path: &str, look: &str) -> Answer<Value> {
    if !look.is_empty() && !is_good(look) {
        return Err("This icon cannot be used".into());
    }
    let full = files::item(path)?;
    let about = full.symlink_metadata().map_err(why)?;
    if !about.is_symlink() {
        return vault::dress(&full, || attributes::write(&full, LOOK, look).map(|()| Value::Null));
    }
    files::folder_at_home(path.rsplit_once('/').map_or("", |(folder, _)| folder))?;
    aliases(|all, file| {
        if look.is_empty() { all.remove(&number_of(&about)) } else { all.insert(number_of(&about), look.to_owned()) };
        fs::create_dir_all(ours()).map_err(why)?;
        traces::replace(file, &json!(all).to_string()).map_err(why)
    })?;
    Ok(Value::Null)
}

/* ---------- Pictures ---------- */

/// Keeps a picture that the page has made small and returns its name.
pub fn keep(text: &str) -> Answer<Value> {
    let bytes = Some(text).filter(|text| text.len() <= LARGEST).and_then(from_base64).ok_or("This picture is too large for an icon")?;
    let end = icons::kind(&bytes).filter(|end| ["png", "webp"].contains(end)).ok_or("This is not a picture")?;
    let digest = ring::digest::digest(&ring::digest::SHA256, &bytes);
    let number: String = digest.as_ref()[..16].iter().map(|byte| format!("{byte:02x}")).collect();
    let folder = ours().join("looks");
    fs::create_dir_all(&folder).map_err(why)?;
    let (name, new) = (format!("{number}.{end}"), folder.join(format!("{number}.new")));
    if !folder.join(&name).is_file() {
        fs::write(&new, bytes).and_then(|()| fs::rename(&new, folder.join(&name))).map_err(why)?;
    }
    Ok(name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_page_can_draw_is_a_look() {
        for good in ["color=#ff9a0a", "color=#ff9a0a;symbol=star", "emoji=🎉", "emoji=👩‍👩‍👧", "picture=0123456789abcdef0123456789abcdef.webp"] {
            assert!(is_good(good), "{good}");
        }
        for bad in [
            "", "x", "color=red", "color=#ff9a0", "symbol=", "symbol=a b", "symbol=<b>", "emoji=a", "emoji=<", "emoji=🎉\"", "emoji=🎉 x", "picture=../../x.png",
            "picture=0123456789abcdef0123456789abcdef.svg", "picture=0123456789ABCDEF0123456789abcdef.png", "color=#ff9a0a;", "look=1",
        ] {
            assert!(!is_good(bad), "{bad}");
        }
    }

    #[test]
    fn pictures_are_kept_by_what_is_in_them() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0, 0, 1, 0, 0, 0, 1, 0, 8, 6, 0, 0, 0]);
        let name = keep(&files::base64(&png)).unwrap();
        assert!(is_picture(name.as_str().unwrap()));
        assert_eq!(keep(&files::base64(&png)).unwrap(), name);
        assert_eq!(fs::read(ours().join("looks").join(name.as_str().unwrap())).unwrap(), png);
        for bad in ["", "%", &files::base64(b"<svg xmlns=''></svg>"), &files::base64(b"hello"), &"A".repeat(LARGEST + 4)] {
            assert!(keep(bad).is_err());
        }
        let _ = fs::remove_dir_all(ours().join("looks"));
    }
}
