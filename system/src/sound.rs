//! Where sound comes out and goes in, and how loud. PipeWire does the work: "pw-dump" tells
//! what there is, and "wpctl" changes it. WirePlumber remembers every choice by itself.

use crate::run::{run, Answer};
use serde_json::{json, Value};

pub const OUTPUT: &str = "@DEFAULT_AUDIO_SINK@";
pub const INPUT: &str = "@DEFAULT_AUDIO_SOURCE@";
/// Stands in when there is no sound card, and plays into nothing.
const NOTHING: &str = "auto_null";

/* ---------- How loud ---------- */

/// "Volume: 0.40 [MUTED]"
fn parse_volume(text: &str) -> Option<(u32, bool)> {
    let value: f32 = text.trim().strip_prefix("Volume: ")?.split(' ').next()?.parse().ok()?;
    Some(((value * 100.0).round() as u32, text.contains("[MUTED]")))
}

pub fn volume(of: &str) -> Value {
    let text = run("wpctl", &["get-volume", of], 3).ok();
    match text.as_deref().and_then(parse_volume) {
        Some((volume, muted)) => json!({ "volume": volume, "muted": muted }),
        None => Value::Null,
    }
}

pub fn change_volume(of: &str, percent: u64) -> Answer<Value> {
    let volume = format!("{}%", percent.min(100));
    run("wpctl", &["set-mute", of, if percent == 0 { "1" } else { "0" }], 5)?;
    run("wpctl", &["set-volume", of, &volume], 5).map(|_| Value::Null)
}

/// For the menu bar and Control Center.
pub fn state() -> Value {
    let about = run("wpctl", &["inspect", OUTPUT], 3).unwrap_or_default();
    if about.contains(&format!("\"{NOTHING}\"")) { Value::Null } else { volume(OUTPUT) }
}

pub fn set_volume(percent: u64) -> Answer<Value> {
    change_volume(OUTPUT, percent)
}

pub fn set_input(percent: u64) -> Answer<Value> {
    change_volume(INPUT, percent)
}

/* ---------- Which device ---------- */

pub fn dump() -> Answer<Vec<Value>> {
    let text = run("pw-dump", &["--no-colors"], 8).map_err(|_| "The sound system of this computer does not respond")?;
    serde_json::from_str(&text).map_err(|_| "The sound system of this computer does not respond".into())
}

pub fn objects<'a>(dump: &'a [Value], kind: &'a str) -> impl Iterator<Item = &'a Value> {
    dump.iter().filter(move |object| object["type"].as_str().is_some_and(|name| name.strip_prefix("PipeWire:Interface:") == Some(kind)))
}

pub fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// The part of a profile such as "output:hdmi-stereo+input:analog-stereo" for sound that goes out.
fn output_part(name: &str) -> Option<&str> {
    name.split('+').find(|part| part.starts_with("output:"))
}

/// Outputs or inputs, as Settings shows them. `key` is what `choose` takes.
pub fn devices(dump: &[Value], inputs: bool) -> Vec<Value> {
    let (class, direction, default) = if inputs {
        ("Audio/Source", "Input", "default.audio.source")
    } else {
        ("Audio/Sink", "Output", "default.audio.sink")
    };
    let used = objects(dump, "Metadata").flat_map(|object| items(&object["metadata"])).find(|entry| entry["key"] == default);
    let used = used.map_or(&Value::Null, |entry| &entry["value"]["name"]);
    let mut list = Vec::new();
    for node in objects(dump, "Node") {
        let props = &node["info"]["props"];
        // "wpctl" cannot choose virtual ones.
        if props["media.class"] != class || props["node.name"] == NOTHING || props["node.name"] == crate::access::MONO {
            continue;
        }
        let name = ["node.description", "node.nick", "node.name"].iter().find_map(|key| props[key].as_str());
        // The plug that is in use, such as "Headphones".
        let card = objects(dump, "Device").find(|card| !props["device.id"].is_null() && card["id"] == props["device.id"]);
        let route = card.and_then(|card| {
            items(&card["info"]["params"]["Route"])
                .find(|route| route["direction"] == direction && route["device"] == props["card.profile.device"])
        });
        list.push(json!({
            "key": format!("node {}", node["id"]), "name": name, "used": props["node.name"] == *used,
            "plug": route.map(|route| &route["description"]),
            // Some plugs tell when nothing is in them.
            "empty": route.is_some_and(|route| route["available"] == "no"), "node": props["node.name"],
        }));
    }
    if !inputs {
        list.extend(objects(dump, "Device").flat_map(other_outputs));
    }
    list
}

/// Outputs that a sound card has only after it changes its profile, such as those of a television.
fn other_outputs(card: &Value) -> Vec<Value> {
    let params = &card["info"]["params"];
    let mut seen: Vec<&str> = items(&params["Profile"]).filter_map(|profile| output_part(profile["name"].as_str()?)).collect();
    let mut profiles: Vec<&Value> = items(&params["EnumProfile"]).filter(|profile| profile["available"] == "yes").collect();
    profiles.sort_by_key(|profile| std::cmp::Reverse(profile["priority"].as_i64()));
    let mut list = Vec::new();
    for profile in profiles {
        let Some(part) = profile["name"].as_str().and_then(output_part).filter(|part| !seen.contains(part)) else { continue };
        seen.push(part);
        list.push(json!({
            "key": format!("card {} {}", card["id"], profile["index"]), "name": profile["description"], "used": false, "plug": null,
        }));
    }
    list
}

pub fn list() -> Answer<Value> {
    let dump = dump()?;
    let (outputs, inputs) = (devices(&dump, false), devices(&dump, true));
    // Without a microphone the input is what the speakers play, and its volume is theirs.
    let input = if inputs.iter().any(|input| input["used"] == true) { volume(INPUT) } else { Value::Null };
    Ok(json!({ "outputs": outputs, "inputs": inputs, "input": input }))
}

/// Takes a `key` of the list. What is not in the list now is refused.
pub fn choose(key: &str) -> Answer<Value> {
    let dump = dump()?;
    let is_there = devices(&dump, false).into_iter().chain(devices(&dump, true)).any(|device| device["key"] == key);
    if !is_there {
        return Err("This device is not connected any more".into());
    }
    match key.split(' ').collect::<Vec<_>>()[..] {
        ["node", id] => run("wpctl", &["set-default", id], 5),
        ["card", id, profile] => run("wpctl", &["set-profile", id, profile], 5),
        _ => return Err("Unknown request".into()),
    }
    .map(|_| Value::Null)
}

/// Starts the programs for sound anew. Apps that play go on by themselves, most of them.
pub fn start_again() -> Answer<()> {
    let parts = ["wireplumber.service", "pipewire.service", "pipewire-pulse.service"];
    // After too many starts in a short time systemd would refuse another one.
    let _ = run("systemctl", &[&["--user", "reset-failed"][..], &parts].concat(), 5);
    run("systemctl", &[&["--user", "restart"][..], &parts].concat(), 20).map(drop)
}

/// True while an app plays sound.
pub fn is_playing() -> bool {
    let is_stream = |node: &Value| node["info"]["state"] == "running" && node["info"]["props"]["media.class"] == "Stream/Output/Audio";
    dump().is_ok_and(|dump| objects(&dump, "Node").any(is_stream))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_is_read() {
        assert_eq!(parse_volume("Volume: 0.40\n"), Some((40, false)));
        assert_eq!(parse_volume("Volume: 1.00 [MUTED]"), Some((100, true)));
        assert_eq!(parse_volume("nothing"), None);
    }

    fn laptop() -> Vec<Value> {
        let node = |id: u32, class: &str, name: &str, device: u32| {
            json!({ "id": id, "type": "PipeWire:Interface:Node", "info": { "state": "running", "props": {
                "media.class": class, "node.name": name, "node.description": "Built-in Audio", "device.id": 40, "card.profile.device": device } } })
        };
        let profile = |index: u32, name: &str, priority: u32, available: &str| {
            json!({ "index": index, "name": name, "description": name, "priority": priority, "available": available })
        };
        vec![
            node(50, "Audio/Sink", "analog", 4),
            node(51, "Audio/Source", "microphone", 1),
            node(52, "Audio/Sink", NOTHING, 9),
            json!({ "id": 40, "type": "PipeWire:Interface:Device", "info": { "params": {
                "Route": [
                    { "direction": "Input", "device": 4, "description": "Wrong" },
                    { "direction": "Output", "device": 4, "description": "Headphones" },
                ],
                "Profile": [{ "name": "output:analog-stereo+input:analog-stereo" }],
                "EnumProfile": [
                    profile(0, "off", 0, "yes"),
                    profile(1, "output:analog-stereo", 6500, "yes"),
                    profile(2, "output:hdmi-stereo", 5900, "yes"),
                    profile(3, "output:hdmi-stereo+input:analog-stereo", 5965, "yes"),
                    profile(4, "output:hdmi-stereo-extra1", 5700, "no"),
                ],
            } } }),
            json!({ "id": 30, "type": "PipeWire:Interface:Metadata", "metadata": [{ "key": "default.audio.sink", "value": { "name": "analog" } }] }),
        ]
    }

    #[test]
    fn a_laptop_offers_its_plugs_and_a_television() {
        let outputs = devices(&laptop(), false);
        let keys: Vec<_> = outputs.iter().map(|output| output["key"].as_str().unwrap()).collect();
        assert_eq!(keys, ["node 50", "card 40 3"]);
        assert_eq!((&outputs[0]["plug"], &outputs[0]["used"]), (&json!("Headphones"), &json!(true)));
        assert_eq!(outputs[1]["used"], false);
        assert_eq!(devices(&laptop(), true).len(), 1);
    }
}
