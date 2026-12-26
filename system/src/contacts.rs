//! The people in Contacts. They are one file of vCards in the home folder, which every other address
//! book reads too. The page understands vCards (data/vcard.js), and this keeps the file safe.

use crate::capture::short;
use crate::files::{existing, free, good_name, home, why};
use crate::run::Answer;
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Some thousand people with pictures.
const LARGEST: u64 = 64 << 20;
static ONE: Mutex<()> = Mutex::new(());

fn store() -> PathBuf {
    home().join(".local/share/universal-os/contacts.vcf")
}

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let text = |at: usize| args.get(at).and_then(Value::as_str).unwrap_or_default();
    match name {
        "contacts.load" => match fs::exists(store()) {
            Ok(false) => Ok("".into()),
            _ => read(&store()).map(Value::from),
        },
        "contacts.save" => save(&store(), text(0)).map(|()| Value::Null),
        "contacts.read" => read_file(text(0)),
        "contacts.export" => export(text(0), text(1), text(2)),
        _ => Err(format!("Unknown request: {name}")),
    }
}

/// A whole file of a person, with cards or with events.
pub fn read_file(path: &str) -> Answer<Value> {
    // A pipe or a device would never come to an end.
    let path = existing(path)?;
    if !path.is_file() {
        return Err("This is not a file".into());
    }
    read(&path).map(Value::from)
}

/// Old address books wrote one byte for each letter.
fn decode(bytes: Vec<u8>) -> String {
    let text = String::from_utf8(bytes).unwrap_or_else(|error| error.into_bytes().into_iter().map(char::from).collect());
    text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text)
}

fn read(path: &Path) -> Answer<String> {
    let mut bytes = Vec::new();
    fs::File::open(path).map_err(why)?.take(LARGEST + 1).read_to_end(&mut bytes).map_err(why)?;
    if bytes.len() as u64 > LARGEST {
        return Err("This file is too large".into());
    }
    Ok(decode(bytes))
}

fn is_cards(text: &str) -> bool {
    text.len() as u64 <= LARGEST && text.trim_start().get(..11).is_some_and(|start| start.eq_ignore_ascii_case("BEGIN:VCARD"))
}

/// The file is never half written, and the one before stays beside it.
fn save(path: &Path, text: &str) -> Answer<()> {
    if !text.is_empty() && !is_cards(text) {
        return Err("This file does not contain contacts".into());
    }
    let _one = ONE.lock().unwrap();
    fs::create_dir_all(path.parent().unwrap_or(Path::new("/"))).map_err(why)?;
    let part = path.with_extension("vcf.part");
    write_private(&part, text).map_err(why)?;
    if fs::exists(path).unwrap_or(false) {
        fs::copy(path, path.with_extension("vcf.before")).map_err(why)?;
    }
    fs::rename(&part, path).map_err(why)
}

fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

fn export(folder: &str, name: &str, text: &str) -> Answer<Value> {
    if !is_cards(text) {
        return Err("This file does not contain contacts".into());
    }
    let folder = existing(folder)?;
    if !folder.is_dir() {
        return Err("This is not a folder".into());
    }
    let path = free(&folder, &format!("{}.vcf", good_name(name)?));
    fs::write(&path, text).map_err(why)?;
    Ok(short(&path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contacts_of_before_stay_beside_the_new_ones() {
        let folder = std::env::temp_dir().join(format!("uos-contacts-{}", std::process::id()));
        let path = folder.join("contacts.vcf");
        save(&path, "BEGIN:VCARD\r\nFN:One\r\nEND:VCARD\r\n").unwrap();
        save(&path, "BEGIN:VCARD\r\nFN:Two\r\nEND:VCARD\r\n").unwrap();
        assert!(read(&path).unwrap().contains("Two"));
        assert!(read(&folder.join("contacts.vcf.before")).unwrap().contains("One"));
        assert!(save(&path, "something else").is_err());
        assert!(read(&path).unwrap().contains("Two"));
        save(&path, "").unwrap();
        assert_eq!(read(&path).unwrap(), "");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn old_files_keep_their_letters() {
        assert_eq!(decode(b"J\xfcrgen".to_vec()), "J\u{fc}rgen");
        assert_eq!(decode("\u{feff}BEGIN".into()), "BEGIN");
        assert_eq!(decode("سارة".into()), "سارة");
    }
}
