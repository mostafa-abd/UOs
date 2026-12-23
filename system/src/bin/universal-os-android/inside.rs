//! Two fixed commands inside Android. Its answers are not trusted: only known words and digits
//! of them are used.

use crate::android_facts::WAITING_INSIDE;
use crate::run::{run, Answer};

fn shell(command: &[&str], seconds: u64) -> Answer<String> {
    run("waydroid", &[&["shell", "--"], command].concat(), seconds)
}

fn result_of(output: &str) -> Answer<()> {
    if output.lines().any(|line| line.trim() == "Success") {
        return Ok(());
    }
    // "Failure [INSTALL_FAILED_NO_MATCHING_ABIS: Failed to extract native libraries, res=-113]"
    let reasons = [
        ("NO_MATCHING_ABIS", "This app was made only for the processors of phones (ARM). Look for a version for x86 or x86_64"),
        ("OLDER_SDK", "This app needs a newer Android than this one"),
        ("DEPRECATED_SDK", "This app is too old for this Android"),
        ("UPDATE_INCOMPATIBLE", "An app with this name by another maker is already here. Remove it first"),
        ("SIGNATURES", "An app with this name by another maker is already here. Remove it first"),
        ("VERSION_DOWNGRADE", "A newer version of this app is already here"),
        ("MISSING_SPLIT", "This file is only one part of an app. Look for a file with the whole app"),
        ("INSUFFICIENT_STORAGE", "There is not enough free space"),
        ("NO_CERTIFICATES", "The maker did not sign this app, so Android refuses it"),
        ("INSTALL_PARSE_FAILED", "This is not an Android app, or the file is damaged"),
        ("INVALID_APK", "This is not an Android app, or the file is damaged"),
        ("MISSING_SHARED_LIBRARY", "This app needs a part that this Android does not have"),
    ];
    let known = reasons.iter().find(|(sign, _)| output.contains(sign));
    Err(known.map_or("Android did not install this app", |(_, reason)| reason).into())
}

pub fn install() -> Answer<()> {
    result_of(&shell(&["pm", "install", "-r", WAITING_INSIDE], 900)?)
}

fn number_in(output: &str) -> Answer<String> {
    let good = |line: &&str| (10..=20).contains(&line.len()) && line.bytes().all(|letter| letter.is_ascii_digit());
    let number = output.lines().map(str::trim).find(good);
    number.map(str::to_owned).ok_or_else(|| "Google has not given this Android a number yet. Wait a minute and try again".into())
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
        assert!(failure("INSTALL_FAILED_OLDER_SDK").contains("newer Android"));
        assert!(failure("INSTALL_PARSE_FAILED_NO_CERTIFICATES").contains("sign"));
        assert!(failure("INSTALL_PARSE_FAILED_NOT_APK").contains("damaged"));
        assert_eq!(failure("<b>Success</b>"), "Android did not install this app");
        assert!(result_of("").is_err());
    }

    #[test]
    fn only_a_number_is_passed_on() {
        assert_eq!(number_in("\n4123456789012345678\n"), Ok("4123456789012345678".into()));
        for text in ["", "Error: unable to open database", "12", "4123456789012345678; <script>"] {
            assert!(number_in(text).is_err(), "{text}");
        }
    }
}
