//! Facts for the page "Privacy & Security", and the fingerprint of a file, by which others can say
//! whether they know it as bad.

use crate::files;
use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

const SECURE_BOOT: &str = "sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";

/// Null means that this computer starts in the old way, which knows nothing of it.
fn secure_boot(root: &Path) -> Value {
    if !root.join("sys/firmware/efi").exists() {
        return Value::Null;
    }
    // Four bytes about the value come before it.
    fs::read(root.join(SECURE_BOOT)).is_ok_and(|bytes| bytes.get(4) == Some(&1)).into()
}

fn look(root: &Path) -> Value {
    let read = |file: &str| fs::read_to_string(root.join(file)).unwrap_or_default();
    json!({ "secureBoot": secure_boot(root), "confined": read("sys/module/apparmor/parameters/enabled").trim() == "Y" })
}

pub fn state() -> Value {
    look(Path::new("/"))
}

/// The SHA-256 of a file. Two files with the same one are the same.
pub fn fingerprint(path: &str) -> Answer<Value> {
    let file = files::existing(path)?;
    if !file.is_file() {
        return Err("This is not a file".into());
    }
    let text = run("sha256sum", &["--binary", "--", &file.to_string_lossy()], 600)?;
    // A name with odd letters puts a backslash before it.
    let sum = text.trim_start_matches('\\').split(' ').next().unwrap_or_default();
    if sum.len() == 64 && sum.bytes().all(|letter| letter.is_ascii_hexdigit()) { Ok(sum.into()) } else { Err("This file could not be read".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_boot_is_read_from_the_firmware() {
        let root = std::env::temp_dir().join(format!("universal-os-safety-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        assert_eq!(look(&root), json!({ "secureBoot": null, "confined": false }));
        let file = root.join(SECURE_BOOT);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        assert_eq!(secure_boot(&root), false);
        fs::write(&file, [6, 0, 0, 0, 1]).unwrap();
        assert_eq!(secure_boot(&root), true);
        fs::remove_dir_all(root).unwrap();
    }
}
