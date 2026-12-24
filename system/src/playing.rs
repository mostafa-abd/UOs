//! What plays in other apps: a page of the browser, Spotify and so on. They tell it over D-Bus, in
//! the way MPRIS that all desktops of Linux use. Our own player is in player.rs.

use crate::player;
use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

const START: &str = "org.mpris.MediaPlayer2.";
const OBJECT: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

/// The app that played last. Keys go to it.
static LAST: Mutex<Option<String>> = Mutex::new(None);

/// Names of players that are open, without our own.
fn players() -> Vec<String> {
    let answer = run("busctl", &["--user", "--json=short", "call", "org.freedesktop.DBus", "/", "org.freedesktop.DBus", "ListNames"], 5);
    answer.map(|text| names_in(&text)).unwrap_or_default()
}

fn names_in(text: &str) -> Vec<String> {
    let value: Value = serde_json::from_str(text).unwrap_or_default();
    let good = |name: &&str| {
        name.strip_prefix(START).is_some_and(|rest| {
            rest != "mpv" && !rest.starts_with("mpv.") && rest.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"._-".contains(&letter))
        })
    };
    value["data"][0].as_array().into_iter().flatten().filter_map(Value::as_str).filter(good).map(str::to_owned).collect()
}

fn look(name: &str) -> Option<Value> {
    let text = run("busctl", &["--user", "--json=short", "call", name, OBJECT, "org.freedesktop.DBus.Properties", "GetAll", "s", PLAYER], 5).ok()?;
    read(name, &serde_json::from_str(&text).ok()?)
}

/// The few things that the page shows, out of the many words of D-Bus.
fn read(name: &str, answer: &Value) -> Option<Value> {
    let all = &answer["data"][0];
    let status = all["PlaybackStatus"]["data"].as_str()?;
    let about = &all["Metadata"]["data"];
    let word = |key: &str| match &about[key]["data"] {
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
        value => value.as_str().unwrap_or_default().to_owned(),
    };
    let app = name.strip_prefix(START)?.split('.').next()?;
    let title = word("xesam:title");
    if status == "Stopped" || title.is_empty() {
        return None;
    }
    Some(json!({
        "app": app, "title": title, "artist": word("xesam:artist"), "album": word("xesam:album"), "paused": status != "Playing",
        "duration": about["mpris:length"]["data"].as_f64().unwrap_or(0.0) / 1e6,
        "next": all["CanGoNext"]["data"] == true, "previous": all["CanGoPrevious"]["data"] == true,
    }))
}

/// The one that plays, else the one that played last, else any that is open.
fn now() -> Value {
    let mut found: Vec<(String, Value)> = players().into_iter().filter_map(|name| look(&name).map(|state| (name, state))).collect();
    let mut last = LAST.lock().unwrap();
    let rank = |(name, state): &(String, Value)| (state["paused"] == true, last.as_ref() != Some(name));
    found.sort_by_key(rank);
    let first = found.into_iter().next();
    *last = first.as_ref().map(|(name, _)| name.clone());
    first.map_or(Value::Null, |(_, state)| state)
}

/// "play-pause", "next", "previous" or "stop", for the app that plays. Our own player comes first.
pub fn act(what: &str) -> Answer<Value> {
    let method = match what {
        "play-pause" => "PlayPause",
        "next" => "Next",
        "previous" => "Previous",
        "stop" => "Stop",
        _ => return Err("This cannot be done".into()),
    };
    if player::has_something() {
        return player::act(what);
    }
    let last = LAST.lock().unwrap().clone();
    let name = last.or_else(|| players().into_iter().next()).ok_or("Nothing is playing")?;
    run("busctl", &["--user", "call", &name, OBJECT, PLAYER, method], 5)?;
    Ok(Value::Null)
}

/// What a key for music asks for.
pub fn key(name: &str) -> Option<&'static str> {
    Some(match name {
        "play" => "play-pause",
        "next-track" => "next",
        "last-track" => "previous",
        "stop-track" => "stop",
        _ => return None,
    })
}

/// Tells about each change. A player that comes, plays, pauses or goes sends a message for it.
pub fn listen(tell: impl Fn(Value)) {
    let matches = [
        format!("--match=type='signal',path='{OBJECT}',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'"),
        "--match=type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0namespace='org.mpris.MediaPlayer2'".to_owned(),
    ];
    let mut told = Value::Null;
    loop {
        let child = Command::new("busctl").args(["--user", "--json=short", "monitor"]).args(&matches)
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        if let Ok(mut child) = child {
            if let Some(output) = child.stdout.take() {
                let mut lines = BufReader::new(output).lines().map_while(Result::ok);
                while lines.next().is_some() {
                    // Several messages belong to one change.
                    std::thread::sleep(Duration::from_millis(120));
                    let new = now();
                    if new != told {
                        told.clone_from(&new);
                        tell(new);
                    }
                }
            }
            let _ = child.wait();
        }
        std::thread::sleep(Duration::from_secs(30));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_players_are_found_by_their_names() {
        let text = r#"{"type":"as","data":[["org.freedesktop.DBus",":1.5","org.mpris.MediaPlayer2.chromium.instance42","org.mpris.MediaPlayer2.mpv","org.mpris.MediaPlayer2.mpv.instance3","org.mpris.MediaPlayer2.a b"]]}"#;
        assert_eq!(names_in(text), ["org.mpris.MediaPlayer2.chromium.instance42"]);
        assert!(names_in("nothing").is_empty());
    }

    #[test]
    fn what_plays_is_read_from_the_answer() {
        let answer = json!({ "type": "a{sv}", "data": [{
            "PlaybackStatus": { "type": "s", "data": "Playing" }, "CanGoNext": { "type": "b", "data": true },
            "Metadata": { "type": "a{sv}", "data": {
                "xesam:title": { "type": "s", "data": "Song" }, "xesam:artist": { "type": "as", "data": ["A", "B"] }, "mpris:length": { "type": "x", "data": 90500000 },
            } },
        }] });
        let state = read("org.mpris.MediaPlayer2.chromium.instance42", &answer).unwrap();
        assert_eq!((&state["app"], &state["title"], &state["artist"]), (&json!("chromium"), &json!("Song"), &json!("A, B")));
        assert_eq!((&state["duration"], &state["paused"], &state["next"], &state["previous"]), (&json!(90.5), &json!(false), &json!(true), &json!(false)));
        assert!(read("org.mpris.MediaPlayer2.x", &json!({ "data": [{ "PlaybackStatus": { "data": "Stopped" } }] })).is_none());
        assert!(act("erase").is_err());
        assert_eq!((key("play"), key("louder")), (Some("play-pause"), None));
    }
}
