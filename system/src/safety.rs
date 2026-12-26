//! Facts for the page "Privacy & Security", and the fingerprint of a file, by which others can say
//! whether they know it as bad.

use crate::files;
use crate::run::{run, words_of, Answer};
use serde_json::{json, Value};
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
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

/// The program that tells apps where the computer is. It does not come with this system.
const LOCATION: &str = "usr/share/dbus-1/system-services/org.freedesktop.GeoClue2.service";

fn look(root: &Path) -> Value {
    let read = |file: &str| fs::read_to_string(root.join(file)).unwrap_or_default();
    // How old the lists of the scanner are, in hours.
    let lists = ["daily.cld", "daily.cvd"].iter().find_map(|name| fs::metadata(root.join("var/lib/clamav").join(name)).ok()?.modified().ok()?.elapsed().ok());
    json!({
        "secureBoot": secure_boot(root), "confined": read("sys/module/apparmor/parameters/enabled").trim() == "Y",
        "lists": lists.map(|age| age.as_secs() / 3600), "location": root.join(LOCATION).exists(),
    })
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

/// "https://example.com/a/b.exe?x=1" as "example.com".
fn host(address: &str) -> Option<&str> {
    let (way, rest) = address.split_once("://")?;
    let place = rest.split(['/', '?', '#']).next()?;
    let name = place.rsplit('@').next()?.split(':').next()?;
    let is_good = ["http", "https"].contains(&way) && !name.is_empty() && name.len() <= 253;
    (is_good && name.bytes().all(|letter| letter.is_ascii_alphanumeric() || b".-".contains(&letter))).then_some(name)
}

/// The page that a downloaded file came from. Browsers write it to the file itself.
pub fn origin(path: &str) -> Answer<Value> {
    let file = files::existing(path)?;
    let name = CString::new(file.as_os_str().as_bytes()).map_err(|_| "This file does not exist")?;
    let found = ["user.xdg.referrer.url", "user.xdg.origin.url"].iter().find_map(|key| {
        let (key, mut text) = (CString::new(*key).ok()?, vec![0u8; 4096]);
        let length = unsafe { libc::getxattr(name.as_ptr(), key.as_ptr(), text.as_mut_ptr().cast(), text.len()) };
        text.truncate(usize::try_from(length).ok()?);
        host(&String::from_utf8(text).ok()?).map(str::to_owned)
    });
    Ok(json!(found))
}

/// What the scanner wrote: each bad file is a line "/home/a/x.exe: Win.Test.EICAR_HDB-1 FOUND".
fn found(text: &str) -> Vec<Value> {
    let line = |line: &str| line.trim_end().strip_suffix(" FOUND").and_then(|line| line.rsplit_once(": ")).map(|(file, name)| json!({ "file": file, "page": files::page_path(Path::new(file)), "name": name }));
    text.lines().filter_map(line).collect()
}

/// Looks through a file or folder with ClamAV, which the user has to add first.
pub fn scan(path: &str) -> Answer<Value> {
    let place = files::existing(path)?;
    if !Path::new("/usr/bin/clamscan").exists() {
        return Err("The scanner is not installed yet".into());
    }
    let text = words_of("clamscan", &["--infected", "--stdout", "--recursive", "--max-filesize=400M", "--max-scansize=800M", "--", &place.to_string_lossy()], 3600);
    // Its last lines are a summary, and without them it did not come to its end.
    let number = |name: &str| text.lines().find_map(|line| line.strip_prefix(name)).and_then(|rest| rest.trim().parse::<u64>().ok());
    let files = number("Scanned files:").ok_or("The scan could not be completed. It requires about 1.5 GB of free memory")?;
    Ok(json!({ "files": files, "found": found(&text) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_name_of_the_page_is_taken() {
        assert_eq!(host("https://downloads.example.com:8443/a/b.exe?x=1"), Some("downloads.example.com"));
        assert_eq!(host("https://good.example@bad.example/x"), Some("bad.example"));
        for address in ["", "example.com/x", "file:///etc/passwd", "https://<b>/x", "https:///x"] {
            assert_eq!(host(address), None, "{address}");
        }
    }

    #[test]
    fn what_the_scanner_found_is_read() {
        let text = "/home/a/x: y.exe: Win.Test.EICAR_HDB-1 FOUND\n\n----------- SCAN SUMMARY -----------\nInfected files: 1\n";
        let bad = found(text);
        assert_eq!((bad.len(), &bad[0]["file"], &bad[0]["name"]), (1, &json!("/home/a/x: y.exe"), &json!("Win.Test.EICAR_HDB-1")));
    }

    #[test]
    fn secure_boot_is_read_from_the_firmware() {
        let root = std::env::temp_dir().join(format!("universal-os-safety-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        assert_eq!(look(&root), json!({ "secureBoot": null, "confined": false, "lists": null, "location": false }));
        let file = root.join(SECURE_BOOT);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        assert_eq!(secure_boot(&root), false);
        fs::write(&file, [6, 0, 0, 0, 1]).unwrap();
        assert_eq!(secure_boot(&root), true);
        fs::remove_dir_all(root).unwrap();
    }
}
