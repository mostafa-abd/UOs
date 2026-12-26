//! Three fixed commands inside Android. Its answers are not trusted: only known words, names of
//! packages and digits of them are used.

use crate::android_facts::{good_package, WAITING, WAITING_FILE};
use crate::folder::Folder;
use crate::run::{run, Answer};
use crate::session::{self, DATA};
use crate::socket::USER_ID;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Where Android looks for the app: the folder below its data, and as it sees the file.
const PLACE: &str = "waydroid_tmp";
const PLACE_INSIDE: &str = "/data/waydroid_tmp/base.apk";

fn shell(command: &[&str], seconds: u64) -> Answer<String> {
    run("waydroid", &[&["shell", "--"], command].concat(), seconds)
}

fn result_of(output: &str) -> Answer<()> {
    if output.lines().any(|line| line.trim() == "Success") {
        return Ok(());
    }
    // "Failure [INSTALL_FAILED_NO_MATCHING_ABIS: Failed to extract native libraries, res=-113]"
    let reasons = [
        ("NO_MATCHING_ABIS", "This app was made only for the processors of phones (ARM). Search for a version for x86 or x86_64"),
        ("OLDER_SDK", "This app requires a newer version of Android"),
        ("DEPRECATED_SDK", "This app is too old for this version of Android"),
        ("UPDATE_INCOMPATIBLE", "An app with this name by another developer is already installed. First remove it"),
        ("SIGNATURES", "An app with this name by another developer is already installed. First remove it"),
        ("VERSION_DOWNGRADE", "A newer version of this app is already installed"),
        ("MISSING_SPLIT", "This file is only one part of an app. Search for a file with the whole app"),
        ("INSUFFICIENT_STORAGE", "There is not enough free space"),
        ("NO_CERTIFICATES", "The developer did not sign this app, so Android does not accept it"),
        ("INSTALL_PARSE_FAILED", "This is not an Android app, or the file is damaged"),
        ("INVALID_APK", "This is not an Android app, or the file is damaged"),
        ("MISSING_SHARED_LIBRARY", "This app requires a part that this Android does not have"),
    ];
    let known = reasons.iter().find(|(sign, _)| output.contains(sign));
    Err(known.map_or("Android did not install this app", |(_, reason)| reason).into())
}

/// Copies the app that waits in the home of the user to where Android looks for it. Neither the
/// home nor the data of Android can lead to another place with a link.
fn put_in_place(home: &Path, data: &Path, user: u32) -> Answer<(Folder, PathBuf)> {
    let from = Folder::open(home, WAITING).and_then(|folder| folder.file(WAITING_FILE));
    let from = from.ok_or("The app could not be read")?;
    let about = from.metadata().map_err(|error| error.to_string())?;
    if about.uid() != user {
        return Err("The app could not be read".into());
    }
    let lost = "Android did not provide a place for the app";
    let folder = Folder::open(data, ".").ok_or(lost)?;
    let _ = fs::create_dir(folder.path(PLACE));
    let folder = Folder::open(data, PLACE).ok_or(lost)?;
    let place = folder.path("base.apk");
    let _ = fs::remove_file(&place);
    let mut to = File::create_new(&place).map_err(|error| error.to_string())?;
    // Not more than was there when it was looked at, so it cannot grow without an end.
    let copied = io::copy(&mut from.take(about.len()), &mut to).and_then(|_| to.flush());
    copied.map_err(|error| {
        let _ = fs::remove_file(&place);
        error.to_string()
    })?;
    Ok((folder, place))
}

/// "package:/data/app/~~x==/org.fdroid.fdroid-y==/base.apk=org.fdroid.fdroid". Each install puts
/// an app at a new place, so the only line that is new names the app. Google Play may have
/// installed another one at the same time, and then it is not known.
fn installed_between(before: &str, after: &str) -> Option<String> {
    let old: HashSet<&str> = before.lines().collect();
    let mut new = after.lines().filter(|line| line.starts_with("package:") && !old.contains(line));
    let name = new.next()?.trim().rsplit_once('=')?.1;
    (new.next().is_none() && good_package(name)).then(|| name.to_owned())
}

/// Answers with the package, if it is known.
pub fn install() -> Answer<Option<String>> {
    let list = || shell(&["pm", "list", "packages", "-f"], 60);
    let before = list();
    let (_folder, place) = put_in_place(&session::user()?.home, Path::new(DATA), USER_ID)?;
    let output = shell(&["pm", "install", "-r", PLACE_INSIDE], 900);
    let _ = fs::remove_file(place);
    result_of(&output?)?;
    Ok(before.ok().and_then(|before| installed_between(&before, &list().ok()?)))
}

fn number_in(output: &str) -> Answer<String> {
    let good = |line: &&str| (10..=20).contains(&line.len()) && line.bytes().all(|letter| letter.is_ascii_digit());
    let number = output.lines().map(str::trim).find(good);
    number.map(str::to_owned).ok_or_else(|| "Google has not assigned a number to this Android yet. Wait a minute and try again".into())
}

/// The command is the one that Waydroid documents for this.
pub fn number() -> Answer<String> {
    const COMMAND: &str = "sqlite3 /data/data/*/*/gservices.db 'select value from main where name = \"android_id\";'";
    number_in(&shell(&["sh", "-c", COMMAND], 30)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_android_become_plain_reasons() {
        assert_eq!(result_of("Success\n"), Ok(()));
        let failure = |sign: &str| result_of(&format!("Failure [{sign}: some words]\n")).unwrap_err();
        assert!(failure("INSTALL_FAILED_NO_MATCHING_ABIS").contains("ARM"));
        assert!(failure("INSTALL_FAILED_OLDER_SDK").contains("newer version of Android"));
        assert!(failure("INSTALL_PARSE_FAILED_NO_CERTIFICATES").contains("sign"));
        assert!(failure("INSTALL_PARSE_FAILED_NOT_APK").contains("damaged"));
        assert_eq!(failure("<b>Success</b>"), "Android did not install this app");
        assert!(result_of("").is_err());
    }

    #[test]
    fn the_installed_app_is_the_one_with_a_new_place() {
        let line = |place: &str, name: &str| format!("package:/data/app/~~{place}==/{name}-{place}==/base.apk={name}\n");
        let before = line("a", "org.one") + &line("b", "org.two");
        let known = |after: &str| installed_between(&before, after);
        assert_eq!(known(&(line("a", "org.one") + &line("c", "org.two"))).as_deref(), Some("org.two"), "an update");
        assert_eq!(known(&(before.clone() + &line("c", "org.three"))).as_deref(), Some("org.three"));
        assert_eq!(known(&before), None);
        assert_eq!(known(&(line("c", "org.one") + &line("c", "org.two"))), None);
        for odd in ["package:/a/b.apk=../../etc\n", "package:nothing\n", "words = org.three\n"] {
            assert_eq!(known(&(before.clone() + odd)), None, "{odd}");
        }
    }

    #[test]
    fn only_a_file_of_the_user_reaches_android() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("universal-os-waiting-{}", std::process::id()));
        let (home, data) = (base.join("home"), base.join("data"));
        fs::create_dir_all(home.join(WAITING)).unwrap();
        fs::create_dir_all(&data).unwrap();
        let waiting = home.join(WAITING).join(WAITING_FILE);
        let me = unsafe { libc::geteuid() };
        let put = |user| put_in_place(&home, &data, user).map(|(_folder, place)| fs::read(place).unwrap());
        assert!(put(me).is_err());
        symlink("/etc/passwd", &waiting).unwrap();
        assert!(put(me).is_err());
        fs::remove_file(&waiting).unwrap();
        fs::write(&waiting, "app").unwrap();
        assert!(put(me + 1).is_err());
        assert_eq!(put(me).unwrap(), b"app");
        // A link that is already there is replaced and not written through.
        fs::write(base.join("precious"), "old").unwrap();
        fs::remove_file(data.join("waydroid_tmp/base.apk")).unwrap();
        symlink(base.join("precious"), data.join("waydroid_tmp/base.apk")).unwrap();
        assert_eq!(put(me).unwrap(), b"app");
        assert_eq!(fs::read(base.join("precious")).unwrap(), b"old");
        fs::remove_dir_all(data.join(PLACE)).unwrap();
        symlink(&base, data.join(PLACE)).unwrap();
        assert!(put(me).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn only_a_number_is_passed_on() {
        assert_eq!(number_in("\n4123456789012345678\n"), Ok("4123456789012345678".into()));
        for text in ["", "Error: unable to open database", "12", "4123456789012345678; <script>"] {
            assert!(number_in(text).is_err(), "{text}");
        }
    }
}
