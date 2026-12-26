//! Reads text aloud with eSpeak NG, which knows more than a hundred languages. The voices are
//! downloaded when they are used for the first time, see extras.rs, and nothing leaves this
//! computer when something is read.

use crate::extras::{self, SPEECH};
use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

const MOST: usize = 40_000;

/// What speaks now.
static SPEAKER: Mutex<Option<Child>> = Mutex::new(None);

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let text = |at: usize| args.get(at).and_then(Value::as_str).unwrap_or_default();
    let number = |at: usize| args.get(at).and_then(Value::as_u64).unwrap_or(0);
    match name {
        "speech.state" => Ok(json!({ "there": extras::is_there(&SPEECH), "speaking": is_speaking() })),
        "speech.get" => extras::get(&SPEECH).map(|_| Value::Null),
        "speech.say" => say(text(0), text(1), number(2), number(3)),
        "speech.stop" => {
            stop();
            Ok(Value::Null)
        }
        "speech.chosen" => chosen(),
        _ => Err("Unknown request".into()),
    }
}

/// The text that is marked in any app.
fn chosen() -> Answer<Value> {
    let text = run("wl-paste", &["--primary", "--no-newline", "--type", "text"], 3).unwrap_or_default();
    Ok(text.chars().take(MOST).collect::<String>().into())
}

fn is_speaking() -> bool {
    SPEAKER.lock().unwrap().as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)))
}

pub fn stop() {
    if let Some(mut child) = SPEAKER.lock().unwrap().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// The name of a voice, such as "ar" or "en-gb+f3".
fn is_voice(name: &str) -> bool {
    (2..=24).contains(&name.len())
        && name.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'-' || letter == b'+')
        && !name.starts_with('-')
}

/// `rate` is in words a minute. What was spoken before stops.
pub fn say(text: &str, voice: &str, rate: u64, pitch: u64) -> Answer<Value> {
    if !is_voice(voice) || !(80..=450).contains(&rate) || pitch > 99 {
        return Err("Unknown request".into());
    }
    stop();
    if !extras::is_there(&SPEECH) {
        return Err("The voices have not been downloaded yet".into());
    }
    let text: String = text.chars().take(MOST).collect();
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    let place = extras::folder(&SPEECH);
    let library = place.join("lib/x86_64-linux-gnu");
    let mut child = Command::new(place.join("bin/espeak-ng"))
        .args(["-v", voice, "-s", &rate.to_string(), "-p", &pitch.to_string(), "--stdin"])
        .env("LD_LIBRARY_PATH", &library)
        .env("ESPEAK_DATA_PATH", &library)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Nothing was read: {error}"))?;
    if let Some(mut pipe) = child.stdin.take() {
        std::thread::spawn(move || pipe.write_all(text.as_bytes()));
    }
    *SPEAKER.lock().unwrap() = Some(child);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_of_voices_are_taken() {
        assert!(is_voice("ar") && is_voice("en-gb+f3"));
        for name in ["", "a", "-f", "../x", "en gb", "en;ls"] {
            assert!(!is_voice(name), "{name}");
        }
        assert!(say("hello", "en", 5, 50).is_err() && say("hello", "en", 170, 500).is_err());
    }
}
