//! The reasons that the page shows. The kernel has words of its own for what went wrong, such as
//! "Permission denied (os error 13)". Nobody has to know them, so the page never gets them.

use crate::files;
use serde_json::Value;

const SIGN: &str = " (os error ";

/// The reason in words for people. What stands around the words of the kernel stays.
pub fn plain(reason: &str) -> String {
    let mut text = reason.to_owned();
    while let Some(at) = text.find(SIGN) {
        let rest = &text[at + SIGN.len()..];
        let Some((number, _)) = rest.split_once(')') else { break };
        let end = at + SIGN.len() + number.len() + 1;
        // "The file: Permission denied" and "It was not saved (Permission denied": the words begin there.
        let begin = [": ", "(", "\n"].iter().filter_map(|sign| text[..at].rfind(sign).map(|place| place + sign.len())).max().unwrap_or(0);
        let words = number.parse().ok().map(|number| files::why(std::io::Error::from_raw_os_error(number)));
        let words = words.filter(|words| !words.contains(SIGN)).unwrap_or_else(|| "The system could not do this".into());
        text.replace_range(begin..end, &words);
    }
    if text != reason {
        eprintln!("The page shows \"{text}\" for: {reason}");
    }
    text
}

/// The same for everything in a message to the page.
pub fn plain_all(value: &Value) -> Value {
    match value {
        Value::String(text) => plain(text).into(),
        Value::Array(list) => list.iter().map(plain_all).collect(),
        Value::Object(all) => all.iter().map(|(key, value)| (key.clone(), plain_all(value))).collect(),
        other => other.clone(),
    }
}

/// Most messages have nothing of it, and then nothing is copied.
pub fn has_sign(text: &str) -> bool {
    text.contains(SIGN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_words_of_the_kernel_become_ours() {
        let denied = std::io::Error::from_raw_os_error(libc::EACCES).to_string();
        assert!(has_sign(&denied));
        let ours = "You are not allowed to change this item";
        assert_eq!(plain(&denied), ours);
        assert_eq!(plain(&format!("The picture was not saved ({denied})")), format!("The picture was not saved ({ours})"));
        assert_eq!(plain(&format!("Plan.txt: {denied}\nB.txt: {denied}")), format!("Plan.txt: {ours}\nB.txt: {ours}"));
        assert_eq!(plain("Bad file descriptor (os error 9)"), "The system could not do this");
        for same in ["", "The disk is full", "A song (os error x", "صورة: لا"] {
            assert_eq!(plain(same), same);
        }
        assert_eq!(plain("x (os error y)"), "The system could not do this");
        assert_eq!(plain_all(&json!({ "error": denied, "list": [1, denied, null] })), json!({ "error": ours, "list": [1, ours, null] }));
    }
}
