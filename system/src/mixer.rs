//! How loud each app is. Every app that plays has a stream of its own in PipeWire, and WirePlumber
//! remembers the volume of each for the next time.

use crate::run::{run, Answer};
use crate::sound;
use serde_json::{json, Value};
use std::fs;

const STREAM: &str = "Stream/Output/Audio";
/// The browser that shows the shell has its things here.
const SHELL: &str = "/.config/universal-os/shell";

fn number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

/// The volume that is shown is the third root of the one that is used, as everywhere in PipeWire.
fn loudness(props: &Value) -> Option<u64> {
    let channels = props["channelVolumes"].as_array()?;
    let most = channels.iter().filter_map(Value::as_f64).fold(0.0, f64::max);
    Some((most.cbrt() * 100.0).round().min(100.0) as u64)
}

/// The sound of a browser comes from a child of its process.
fn is_shell(pid: u64) -> bool {
    let read = |pid: &str, file: &str| fs::read_to_string(format!("/proc/{pid}/{file}")).unwrap_or_default();
    let status = read(&pid.to_string(), "status");
    let parent = status.lines().find_map(|line| line.strip_prefix("PPid:")).unwrap_or("0").trim();
    [&pid.to_string(), parent].iter().any(|pid| read(pid, "cmdline").contains(SHELL))
}

pub fn stream(node: &Value) -> Option<Value> {
    let info = &node["info"];
    let props = &info["props"];
    if props["media.class"] != STREAM {
        return None;
    }
    let state = info["params"]["Props"].as_array().into_iter().flatten().find(|state| state["channelVolumes"].is_array())?;
    let keys = ["pipewire.access.portal.app_id", "application.id", "application.process.binary", "application.name", "node.name"];
    let names: Vec<&str> = keys.iter().filter_map(|key| props[key].as_str()).filter(|name| !name.is_empty()).collect();
    Some(json!({
        "id": node["id"], "names": names, "title": props["media.name"], "volume": loudness(state),
        "muted": state["mute"] == true, "playing": info["state"] == "running",
        "shell": number(&props["application.process.id"]).is_some_and(is_shell),
    }))
}

/// Every app that plays something or is about to: { id, names, title, volume, muted, playing, shell }.
pub fn list() -> Answer<Value> {
    Ok(sound::dump()?.iter().filter_map(stream).collect())
}

/// Changes the stream of an app and nothing else.
pub fn set(id: u64, percent: u64) -> Answer<Value> {
    let id = id.to_string();
    let about = run("wpctl", &["inspect", &id], 3).unwrap_or_default();
    if !about.contains(&format!("\"{STREAM}\"")) {
        return Err("This app does not play any more".into());
    }
    sound::change_volume(&id, percent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_that_plays_is_listed() {
        let node = |class: &str| {
            json!({ "id": 71, "type": "PipeWire:Interface:Node", "info": {
                "state": "running",
                "props": { "media.class": class, "application.name": "Firefox", "application.process.binary": "firefox", "media.name": "A film" },
                "params": { "Props": [{ "volume": 1.0, "mute": false, "channelVolumes": [0.125, 0.064] }, { "params": [] }] },
            } })
        };
        let found = stream(&node(STREAM)).unwrap();
        assert_eq!((&found["id"], &found["volume"], &found["shell"]), (&json!(71), &json!(50), &json!(false)));
        assert_eq!(found["names"], json!(["firefox", "Firefox"]));
        assert!(stream(&node("Audio/Sink")).is_none());
        assert_eq!(loudness(&json!({})), None);
    }
}
