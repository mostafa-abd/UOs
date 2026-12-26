//! The clock of the computer: by a time server or by hand, and where on earth it is.

use crate::device::set_zone;
use crate::run::{run, words_of, Answer};
use crate::web;
use serde_json::{json, Value};

/// Answers an empty request with the time zone of the address it came from, and nothing else.
const WHERE: &str = "https://geoip.kde.org/v1/calamares";

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let text = args.first().and_then(Value::as_str).unwrap_or_default();
    match name {
        "time.state" => Ok(state(&words_of("timedatectl", &["show"], 10))),
        "time.automatic" => {
            let on = if args.first() == Some(&Value::Bool(true)) { "true" } else { "false" };
            run("timedatectl", &["--no-ask-password", "set-ntp", on], 20).map_err(explain).map(|_| Value::Null)
        }
        "time.set" if is_time(text) => run("timedatectl", &["--no-ask-password", "set-time", text], 20).map_err(explain).map(|_| Value::Null),
        "time.set" => Err("This is not a valid time".into()),
        "time.zone" => set_zone(text),
        "time.find" => find(),
        _ => Err(format!("Unknown request: {name}")),
    }
}

fn state(text: &str) -> Value {
    let is = |name: &str| text.lines().any(|line| line.strip_prefix(name) == Some("=yes"));
    json!({ "automatic": is("NTP"), "reached": is("NTPSynchronized") })
}

/// Only a user who may not manage the computer gets here.
fn explain(reason: String) -> String {
    if reason.contains("authentication") || reason.contains("Access denied") {
        return "Only an administrator can change the clock".into();
    }
    reason
}

/// Exactly "2026-12-25 14:30:00", after 2020.
fn is_time(text: &str) -> bool {
    let shape = "dddd-dd-dd dd:dd:dd";
    text.len() == shape.len()
        && text.bytes().zip(shape.bytes()).all(|(letter, wanted)| if wanted == b'd' { letter.is_ascii_digit() } else { letter == wanted })
        && text > "2020"
        && text < "2100"
}

fn find() -> Answer<Value> {
    let answer = web::fetch(WHERE, &Value::Null)?;
    let zone = zone_in(answer["text"].as_str().unwrap_or_default());
    zone.map(Value::from).ok_or_else(|| "The server did not know where this is".into())
}

/// What a server says is only taken when this computer knows such a place.
fn zone_in(text: &str) -> Option<String> {
    let zone = serde_json::from_str::<Value>(text).ok()?["time_zone"].as_str()?.to_owned();
    let is_plain = zone.len() < 60 && zone.split('/').all(|part| !part.is_empty() && part.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"_+-".contains(&letter)));
    (is_plain && std::path::Path::new("/usr/share/zoneinfo").join(&zone).is_file()).then_some(zone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_system_says() {
        let text = "Timezone=Africa/Cairo\nLocalRTC=no\nCanNTP=yes\nNTP=yes\nNTPSynchronized=no\n";
        assert_eq!(state(text), json!({ "automatic": true, "reached": false }));
        assert_eq!(state(""), json!({ "automatic": false, "reached": false }));
    }

    #[test]
    fn only_a_time_is_a_time() {
        assert!(is_time("2026-12-25 14:30:00"));
        for text in ["", "tomorrow", "2026-12-25", "2026-12-25T14:30:00", "1999-01-01 00:00:00", "2026-12-25 14:30:0x", "--help 12345678901"] {
            assert!(!is_time(text), "{text}");
        }
    }

    #[test]
    fn a_strange_answer_is_no_place() {
        for text in ["", "{}", "[]", r#"{"time_zone":"../../etc/passwd"}"#, r#"{"time_zone":"Nowhere/Town"}"#, r#"{"time_zone":7}"#] {
            assert_eq!(zone_in(text), None, "{text}");
        }
    }
}
