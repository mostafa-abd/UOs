//! Who uses the camera and the microphone right now, for the signs in the menu bar. The kernel
//! says when one of these devices is opened, so nothing looks again and again while none is.

use crate::{processes, sound};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::ffi::CString;
use std::fs::{self, File};
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// While something is in use, another app can join in without opening the device again.
const EVERY: i32 = 3000;
/// PipeWire opens every device for a moment when it finds it.
const SETTLE: Duration = Duration::from_millis(700);

static NOW: Mutex<Value> = Mutex::new(Value::Null);

fn is_device(folder: &str, name: &str) -> bool {
    match folder {
        "/dev" => name.strip_prefix("video").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|digit| digit.is_ascii_digit())),
        // "pcmC0D0c" takes sound in, and "pcmC0D0p" plays.
        _ => name.starts_with("pcm") && name.ends_with('c'),
    }
}

fn devices() -> Vec<PathBuf> {
    let list = |folder: &'static str| {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        entries.filter(move |entry| entry.file_name().to_str().is_some_and(|name| is_device(folder, name))).map(|entry| entry.path())
    };
    list("/dev").chain(list("/dev/snd")).collect()
}

/// The processes of the user that hold a camera.
fn cameras() -> Vec<u32> {
    let is_camera = |place: PathBuf| place.parent() == Some(Path::new("/dev")) && place.file_name().and_then(|name| name.to_str()).is_some_and(|name| is_device("/dev", name));
    let all = fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok());
    all.filter(|number| {
        let open = fs::read_dir(format!("/proc/{number}/fd")).into_iter().flatten().flatten();
        open.filter_map(|entry| fs::read_link(entry.path()).ok()).any(is_camera)
    }).collect()
}

/// Streams that PipeWire brings to an app: the class, the process, and the app for the portals.
fn streams<'a>(dump: &'a [Value], class: &'a str) -> impl Iterator<Item = &'a Value> {
    dump.iter().map(|object| &object["info"]).filter(move |info| {
        let props = &info["props"];
        // What the speakers play is no microphone.
        let takes_speakers = props["stream.capture.sink"] == "true" || props["stream.capture.sink"] == true || props["stream.monitor"] == true || props["stream.monitor"] == "true";
        info["state"] == "running" && props["media.class"] == class && !takes_speakers
    }).map(|info| &info["props"])
}

/// PipeWire writes numbers as text at times.
fn process(props: &Value) -> Option<u32> {
    let value = &props["application.process.id"];
    value.as_u64().map(|number| number as u32).or_else(|| value.as_str()?.parse().ok())
}

fn names(numbers: &[u32], portals: impl Iterator<Item = String>) -> Vec<String> {
    let mut all: BTreeSet<String> = processes::groups(numbers).into_iter().collect();
    all.extend(portals);
    all.into_iter().collect()
}

fn users(dump: &[Value], class: &str, others: &[u32]) -> Vec<String> {
    // A process number of an app from Flathub counts only inside its own sandbox.
    let portal = |props: &Value| props["pipewire.access.portal.app_id"].as_str().filter(|id| !id.is_empty()).map(|id| format!("flatpak:{id}"));
    let numbers: Vec<u32> = streams(dump, class).filter(|props| portal(props).is_none()).filter_map(process).chain(others.iter().copied()).collect();
    names(&numbers, streams(dump, class).filter_map(portal))
}

/// Every app with a stream that runs: sound in or out, a camera, a picture of the screen. None when
/// one of them belongs to nobody that is known here.
pub fn streaming(dump: &[Value]) -> Option<BTreeSet<String>> {
    let text = |props: &Value, key: &str| props[key].as_str().filter(|id| !id.is_empty()).map(|id| format!("flatpak:{id}"));
    let running = dump.iter().map(|object| &object["info"]).filter(|info| info["state"] == "running" && info["props"]["media.class"].as_str().is_some_and(|class| class.starts_with("Stream/")));
    let streams: Vec<_> = running.map(|info| (text(&info["props"], "pipewire.access.portal.app_id"), process(&info["props"]))).collect();
    if streams.is_empty() {
        return Some(BTreeSet::new());
    }
    let all: HashMap<u32, String> = processes::all().into_iter().map(|one| (one.number, one.group)).collect();
    owners(&streams, |number| all.get(&number).cloned())
}

/// Who each of these streams belongs to: an app of a portal, or a process.
fn owners(streams: &[(Option<String>, Option<u32>)], group: impl Fn(u32) -> Option<String>) -> Option<BTreeSet<String>> {
    // Inside a sandbox the numbers are others, so one of the system is a wrong one.
    let of_process = |number: &Option<u32>| group((*number)?).filter(|group| group != "system");
    streams.iter().map(|(portal, number)| portal.clone().or_else(|| of_process(number))).collect()
}

fn look() -> Value {
    let dump = sound::dump().unwrap_or_default();
    // PipeWire holds the camera for apps that asked the portal. The apps are who counts.
    let holders: Vec<u32> = cameras().into_iter().filter(|number| !fs::read_to_string(format!("/proc/{number}/comm")).is_ok_and(|name| name.starts_with("pipewire") || name.starts_with("wireplumber"))).collect();
    json!({ "camera": users(&dump, "Stream/Input/Video", &holders), "microphone": users(&dump, "Stream/Input/Audio", &[]) })
}

fn is_used(state: &Value) -> bool {
    ["camera", "microphone"].iter().any(|key| state[key].as_array().is_some_and(|list| !list.is_empty()))
}

pub fn now() -> Value {
    NOW.lock().unwrap().clone()
}

/// Waits for news from the devices, or for the time when it looks again.
fn wait(news: &mut File, limit: i32) -> bool {
    let mut one = libc::pollfd { fd: news.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    if unsafe { libc::poll(&mut one, 1, limit) } > 0 {
        std::thread::sleep(SETTLE);
        let _ = news.read(&mut [0; 8192]);
        return true;
    }
    limit >= 0
}

pub fn listen(tell: impl Fn(Value)) {
    let number = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if number < 0 {
        return;
    }
    let mut news = unsafe { File::from_raw_fd(number) };
    let watch = |path: &Path, signs: u32| {
        let path = CString::new(path.as_os_str().as_bytes()).unwrap_or_default();
        unsafe { libc::inotify_add_watch(number, path.as_ptr(), signs) };
    };
    let mut known = Vec::new();
    let mut told = json!({ "camera": [], "microphone": [] });
    loop {
        let there = devices();
        if there != known {
            for folder in ["/dev/snd", "/dev"] {
                watch(Path::new(folder), libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB);
            }
            for device in &there {
                watch(device, libc::IN_OPEN | libc::IN_CLOSE);
            }
            known = there;
        }
        let state = look();
        if state != told {
            *NOW.lock().unwrap() = state.clone();
            tell(state.clone());
            told = state;
        }
        if !wait(&mut news, if is_used(&told) { EVERY } else { -1 }) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_of_nobody_is_told() {
        let group = |number: u32| match number {
            5 => Some("player".to_owned()),
            1 => Some("system".to_owned()),
            _ => None,
        };
        let app = Some("flatpak:a.b".to_owned());
        assert_eq!(owners(&[(app, Some(2)), (None, Some(5))], group).unwrap().into_iter().collect::<Vec<_>>(), ["flatpak:a.b", "player"]);
        for stream in [(None, Some(1)), (None, Some(9)), (None, None)] {
            assert!(owners(&[stream], group).is_none());
        }
        let dump = [json!({ "info": { "state": "running", "props": { "media.class": "Audio/Sink" } } }), json!({ "info": { "state": "idle", "props": { "media.class": "Stream/Output/Audio" } } })];
        assert_eq!(streaming(&dump), Some(BTreeSet::new()));
        let dump = [json!({ "info": { "state": "running", "props": { "media.class": "Stream/Output/Audio", "pipewire.access.portal.app_id": "org.videolan.VLC" } } })];
        assert!(streaming(&dump).unwrap().contains("flatpak:org.videolan.VLC"));
    }

    #[test]
    fn only_cameras_and_microphones_are_watched() {
        assert!(is_device("/dev", "video0") && !is_device("/dev", "videos") && !is_device("/dev", "vga_arbiter"));
        assert!(is_device("/dev/snd", "pcmC0D0c") && !is_device("/dev/snd", "pcmC0D0p") && !is_device("/dev/snd", "controlC0"));
    }

    #[test]
    fn what_the_speakers_play_is_no_microphone() {
        let node = |class: &str, state: &str, more: Value| {
            let mut props = json!({ "media.class": class });
            props.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            json!({ "info": { "state": state, "props": props } })
        };
        let dump = [
            node("Stream/Input/Audio", "running", json!({ "application.process.id": "41" })),
            node("Stream/Input/Audio", "idle", json!({ "application.process.id": 42 })),
            node("Stream/Input/Audio", "running", json!({ "application.process.id": 43, "stream.capture.sink": "true" })),
            node("Stream/Input/Video", "running", json!({ "pipewire.access.portal.app_id": "org.x.Cheese", "application.process.id": 2 })),
        ];
        assert_eq!(streams(&dump, "Stream/Input/Audio").filter_map(process).collect::<Vec<_>>(), [41]);
        assert_eq!(users(&dump, "Stream/Input/Video", &[]), ["flatpak:org.x.Cheese"]);
    }
}
