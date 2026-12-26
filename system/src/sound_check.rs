//! What the Sound Check in Settings needs beyond sound.rs: everything that can keep the computer
//! silent, at one look, and small changes that can be undone. Looking changes nothing.

use crate::access::MONO;
use crate::run::{run, Answer};
use crate::{mixer, sound};
use serde_json::{json, Value};
use std::time::Duration;

const STREAM: &str = "Stream/Output/Audio";

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let number = |at: usize| args.get(at).and_then(Value::as_u64).ok_or("Unknown request");
    match name {
        "sound-check.look" => look(),
        "sound-check.level" => {
            let of = match args.first().and_then(Value::as_str) {
                Some("output") => sound::OUTPUT,
                Some("input") => sound::INPUT,
                _ => return Err("Unknown request".into()),
            };
            let muted = args.get(2).and_then(Value::as_bool).ok_or("Unknown request")?;
            run("wpctl", &["set-volume", of, &format!("{}%", number(1)?.min(100))], 5)?;
            run("wpctl", &["set-mute", of, if muted { "1" } else { "0" }], 5).map(|_| Value::Null)
        }
        "sound-check.profile" => profile(&sound::dump()?, number(0)?, number(1)?),
        "sound-check.move" => {
            let target = args.get(1).filter(|target| target.is_null() || target.is_u64()).ok_or("Unknown request")?;
            move_stream(&sound::dump()?, number(0)?, target.as_u64())
        }
        "sound-check.again" => {
            sound::start_again()?;
            // The devices come one after the other.
            for _ in 0..10 {
                std::thread::sleep(Duration::from_millis(500));
                if sound::dump().is_ok_and(|dump| !sound::devices(&dump, false).is_empty()) {
                    break;
                }
            }
            Ok(Value::Null)
        }
        _ => Err("Unknown request".into()),
    }
}

/// { answers, outputs, inputs, output, input, elsewhere, headsets, cards }
fn look() -> Answer<Value> {
    let Ok(dump) = sound::dump() else { return Ok(json!({ "answers": false })) };
    let mut found = facts(&dump);
    let has_used = |list: &Value| list.as_array().is_some_and(|list| list.iter().any(|one| one["used"] == true));
    // Without a device there is a stand-in, whose volume says nothing.
    found["output"] = if has_used(&found["outputs"]) { sound::volume(sound::OUTPUT) } else { Value::Null };
    found["input"] = if has_used(&found["inputs"]) { sound::volume(sound::INPUT) } else { Value::Null };
    Ok(found)
}

fn facts(dump: &[Value]) -> Value {
    json!({
        "answers": true, "outputs": sound::devices(dump, false), "inputs": sound::devices(dump, true),
        "elsewhere": elsewhere(dump), "headsets": headsets(dump), "cards": cards(dump),
    })
}

/// The way that each sound card works now, so that another one can be taken back.
fn cards(dump: &[Value]) -> Vec<Value> {
    let audio = sound::objects(dump, "Device").filter(|card| card["info"]["props"]["media.class"] == "Audio/Device");
    audio.map(|card| json!({ "card": card["id"], "now": sound::items(&card["info"]["params"]["Profile"]).next().map(|profile| &profile["index"]) })).collect()
}

fn node<'a>(dump: &'a [Value], id: &Value) -> Option<&'a Value> {
    dump.iter().find(|object| object["id"] == *id && object["type"] == "PipeWire:Interface:Node")
}

fn number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

/// Apps that play to another device than the chosen one. `serial` brings them back there.
fn elsewhere(dump: &[Value]) -> Vec<Value> {
    let entries = sound::objects(dump, "Metadata").flat_map(|object| sound::items(&object["metadata"]));
    let Some(used) = entries.filter(|entry| entry["key"] == "default.audio.sink").find_map(|entry| entry["value"]["name"].as_str()) else { return Vec::new() };
    let mut found: Vec<Value> = Vec::new();
    for link in sound::objects(dump, "Link") {
        let (Some(from), Some(to)) = (node(dump, &link["info"]["output-node-id"]), node(dump, &link["info"]["input-node-id"])) else { continue };
        let props = &to["info"]["props"];
        // The mixer for one channel stands between the apps and the device.
        let is_ours = |props: &Value| props["node.name"].as_str().is_some_and(|name| name.starts_with(MONO));
        if props["media.class"] != "Audio/Sink" || props["node.name"] == used || is_ours(props) || is_ours(&from["info"]["props"]) {
            continue;
        }
        // Each channel has a link of its own.
        if found.iter().any(|one| one["id"] == from["id"]) {
            continue;
        }
        let Some(mut stream) = mixer::stream(from).filter(|stream| stream["playing"] == true) else { continue };
        stream["device"] = props["node.description"].clone();
        stream["serial"] = json!(number(&props["object.serial"]));
        found.push(stream);
    }
    found
}

/// Headphones with a microphone over Bluetooth know two ways: good sound without the microphone, and
/// the sound of a phone call with it.
fn headsets(dump: &[Value]) -> Vec<Value> {
    sound::objects(dump, "Device").filter(|card| card["info"]["props"]["device.api"] == "bluez5").map(|card| {
        let (props, params) = (&card["info"]["props"], &card["info"]["params"]);
        let best = |start: &str| {
            let fitting = sound::items(&params["EnumProfile"]).filter(|profile| profile["available"] != "no" && profile["name"].as_str().is_some_and(|name| name.starts_with(start)));
            fitting.max_by_key(|profile| profile["priority"].as_i64()).map(|profile| profile["index"].clone())
        };
        let now = sound::items(&params["Profile"]).next().unwrap_or(&Value::Null);
        json!({
            "card": card["id"], "name": props["device.description"], "now": now["index"], "music": best("a2dp-sink"), "talk": best("headset-head-unit"),
            "talks": now["name"].as_str().is_some_and(|name| name.starts_with("headset-head-unit")),
        })
    }).collect()
}

fn profile(dump: &[Value], card: u64, index: u64) -> Answer<Value> {
    let found = sound::objects(dump, "Device").find(|object| object["id"] == card).ok_or("This device is not connected any more")?;
    if !sound::items(&found["info"]["params"]["EnumProfile"]).any(|profile| profile["index"] == index) {
        return Err("Unknown request".into());
    }
    run("wpctl", &["set-profile", &card.to_string(), &index.to_string()], 5).map(|_| Value::Null)
}

/// Sends an app to a device, or with none to the one that is chosen for everything.
fn move_stream(dump: &[Value], id: u64, serial: Option<u64>) -> Answer<Value> {
    let class_of = |object: &Value| object["info"]["props"]["media.class"].as_str().map(str::to_owned);
    if !node(dump, &json!(id)).is_some_and(|node| class_of(node).as_deref() == Some(STREAM)) {
        return Err("This app does not play any more".into());
    }
    let is_there = |serial| sound::objects(dump, "Node").any(|node| class_of(node).as_deref() == Some("Audio/Sink") && number(&node["info"]["props"]["object.serial"]) == Some(serial));
    if serial.is_some_and(|serial| !is_there(serial)) {
        return Err("This device is not connected any more".into());
    }
    let target = serial.map_or_else(|| "-1".to_owned(), |serial| serial.to_string());
    run("pw-metadata", &["-n", "default", "--", &id.to_string(), "target.object", &target, "Spa:Id"], 5).map(|_| Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: u32, kind: &str, info: Value) -> Value {
        json!({ "id": id, "type": format!("PipeWire:Interface:{kind}"), "info": info })
    }

    fn sink(id: u32, name: &str, serial: u32) -> Value {
        part(id, "Node", json!({ "state": "running", "props": { "media.class": "Audio/Sink", "node.name": name, "node.description": name.to_uppercase(), "object.serial": serial } }))
    }

    fn app(id: u32, name: &str) -> Value {
        part(id, "Node", json!({
            "state": "running", "props": { "media.class": STREAM, "application.name": name, "node.name": name },
            "params": { "Props": [{ "mute": false, "channelVolumes": [1.0, 1.0] }] },
        }))
    }

    fn link(id: u32, from: u32, to: u32) -> Value {
        part(id, "Link", json!({ "output-node-id": from, "input-node-id": to }))
    }

    fn desk() -> Vec<Value> {
        let mono = format!("{MONO}-out");
        vec![
            sink(50, "speakers", 150), sink(51, "television", 151), sink(52, MONO, 152),
            app(60, "Firefox"), app(61, "VLC"), app(62, "Music"), app(63, &mono),
            link(70, 60, 50), link(71, 61, 51), link(72, 61, 51), link(73, 62, 52), link(74, 63, 51),
            json!({ "id": 30, "type": "PipeWire:Interface:Metadata", "metadata": [{ "key": "default.audio.sink", "value": { "name": "speakers" } }] }),
        ]
    }

    #[test]
    fn an_app_that_plays_somewhere_else_is_found_once() {
        let found = elsewhere(&desk());
        assert_eq!(found.len(), 1);
        assert_eq!((&found[0]["id"], &found[0]["device"], &found[0]["serial"]), (&json!(61), &json!("TELEVISION"), &json!(151)));
        assert!(elsewhere(&[]).is_empty());
    }

    #[test]
    fn a_headset_knows_its_two_ways() {
        let profile = |index: u32, name: &str, priority: u32, available: &str| json!({ "index": index, "name": name, "priority": priority, "available": available });
        let card = |now: &str| part(80, "Device", json!({
            "props": { "device.api": "bluez5", "device.description": "Buds" },
            "params": { "Profile": [profile(131, now, 1, "yes")], "EnumProfile": [
                profile(0, "off", 0, "yes"), profile(130, "a2dp-sink-sbc", 18, "yes"), profile(133, "a2dp-sink", 20, "yes"),
                profile(134, "a2dp-sink-ldac", 30, "no"), profile(131, "headset-head-unit", 7, "yes"),
            ] },
        }));
        let found = headsets(&[card("headset-head-unit")]);
        assert_eq!((&found[0]["music"], &found[0]["talk"], &found[0]["talks"]), (&json!(133), &json!(131), &json!(true)));
        assert_eq!(headsets(&[card("a2dp-sink")])[0]["talks"], false);
        assert!(headsets(&[part(81, "Device", json!({ "props": { "device.api": "alsa" } }))]).is_empty());
    }

    #[test]
    fn only_what_is_there_can_be_changed() {
        assert!(move_stream(&desk(), 50, None).is_err() && move_stream(&desk(), 61, Some(999)).is_err());
        assert!(profile(&desk(), 80, 1).is_err());
        for (name, args) in [("sound-check.level", json!(["speakers", 10, false])), ("sound-check.move", json!([1, "x"])), ("sound-check.other", json!([]))] {
            assert!(call(name, args.as_array().unwrap()).is_err(), "{name}");
        }
    }
}
