//! The details for the app Activity: the disk, the network and the graphics card for each app, and
//! each core of the processor. What has to run for that begins with the first look and ends when
//! the window closes, or by itself when nobody looked for a while.

use crate::monitor::Drawing;
use crate::processes::{self, Process};
use crate::run::Answer;
use crate::{cgroup, socket};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const WARDEN: &str = "/run/universal-os-warden.sock";
/// The page looks every three seconds. After this time it is gone, and has not said so.
const GONE: Duration = Duration::from_secs(12);
/// A page can ask again at once, so the counting does not begin anew each time it is refused.
const AGAIN: Duration = Duration::from_secs(30);

/// Bytes that came in and went out, for each group of processes, or why nobody knows.
#[derive(Default)]
struct Traffic {
    is_wanted: bool,
    /// Whether the way to the warden is open.
    is_open: bool,
    tried: Option<Instant>,
    sums: Option<Map<String, Value>>,
    problem: String,
}

struct Watch {
    looked: Instant,
    drawing: Drawing,
}

static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
static TRAFFIC: Mutex<Option<Arc<Mutex<Traffic>>>> = Mutex::new(None);

fn traffic() -> Arc<Mutex<Traffic>> {
    Arc::clone(TRAFFIC.lock().unwrap().get_or_insert_with(Arc::default))
}

/// Hears from the warden until nobody wants it any more. The warden stops counting with that.
fn count_traffic() {
    let traffic = traffic();
    {
        let mut now = traffic.lock().unwrap();
        now.is_wanted = true;
        if now.is_open || now.tried.is_some_and(|tried| tried.elapsed() < AGAIN) {
            return;
        }
        (now.is_open, now.tried) = (true, Some(Instant::now()));
    }
    std::thread::spawn(move || {
        let ended = socket::follow(WARDEN, &json!({ "ask": "traffic" }), |sums| {
            let mut now = traffic.lock().unwrap();
            now.sums = sums.as_object().cloned();
            now.problem.clear();
            now.is_wanted
        });
        let mut now = traffic.lock().unwrap();
        (now.is_open, now.sums) = (false, None);
        match ended {
            Err(reason) => now.problem = reason,
            Ok(()) => now.tried = None,
        }
    });
}

/// Ends everything that runs only for the window.
pub fn done() -> Answer<Value> {
    // The program of a graphics card is ended here too.
    drop(WATCH.lock().unwrap().take());
    traffic().lock().unwrap().is_wanted = false;
    Ok(Value::Null)
}

fn begin() -> Watch {
    std::thread::spawn(|| loop {
        std::thread::sleep(GONE / 2);
        let looked = WATCH.lock().unwrap().as_ref().map(|watch| watch.looked);
        match looked {
            Some(looked) if looked.elapsed() < GONE => {}
            Some(_) => return drop(done()),
            None => return,
        }
    });
    Watch { looked: Instant::now(), drawing: Drawing::begin() }
}

/// Busy and all time of each core since the start.
fn cores(stat: &str) -> Vec<(u64, u64)> {
    let is_core = |line: &&str| line.strip_prefix("cpu").is_some_and(|rest| rest.starts_with(|letter: char| letter.is_ascii_digit()));
    stat.lines().filter(is_core).map(processes::processor).collect()
}

/// What a process has really read from a disk and written to one. Only its own user may know.
fn moved_by(number: u32) -> Option<(u64, u64)> {
    let text = fs::read_to_string(format!("/proc/{number}/io")).ok()?;
    let bytes = |key: &str| text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(": ")?.parse::<u64>().ok());
    Some((bytes("read_bytes")?, bytes("write_bytes")?.saturating_sub(bytes("cancelled_write_bytes")?)))
}

/// The app that a group of processes stands for. One with several apps in it stands for none.
fn owners(places: &[(String, &str)]) -> BTreeMap<String, Option<String>> {
    let mut owners: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (path, group) in places {
        let owner = owners.entry(path.clone()).or_insert_with(|| Some((*group).to_owned()));
        // The program that opens a Windows app belongs to that app.
        let is_same = owner.as_deref() == Some(*group) || (*group == "wine" && owner.as_deref().is_some_and(|owner| owner.starts_with("wine:")));
        if owner.as_deref() == Some("wine") && group.starts_with("wine:") {
            *owner = Some((*group).to_owned());
        } else if !is_same {
            *owner = None;
        }
    }
    owners
}

/// Everything that `processes::list` tells, and these details. Bytes only grow, so the page
/// compares two looks. Each source of bytes has a "key", because groups come and go.
pub fn look() -> Answer<Value> {
    count_traffic();
    let all = processes::all();
    let (graphics, shares) = {
        let mut watch = WATCH.lock().unwrap();
        let watch = watch.get_or_insert_with(begin);
        watch.looked = Instant::now();
        watch.drawing.read()
    };
    let mut answer = processes::whole(&all);
    answer["cores"] = json!(cores(&fs::read_to_string("/proc/stat").unwrap_or_default()));
    answer["graphics"] = graphics;
    answer["graphics"]["apps"] = drawn_by(&all, &shares);

    let places: Vec<(String, &str)> = all.iter().map(|one| (cgroup::path_of(one.number), one.group.as_str())).collect();
    let owners = owners(&places);
    let mut sources = Vec::new();
    // The kernel also counts for programs of an app that have ended meanwhile.
    let mut counted: BTreeMap<&str, bool> = BTreeMap::new();
    for (path, owner) in &owners {
        let moved = owner.as_ref().filter(|owner| *owner != "system").and_then(|_| cgroup::moved(path));
        if let (Some(owner), Some((read, written))) = (owner, moved) {
            counted.insert(path, true);
            sources.push(json!({ "key": path, "group": owner, "read": read, "written": written }));
        }
    }
    if let Some((read, written)) = cgroup::moved("/system.slice") {
        sources.push(json!({ "key": "system", "group": "system", "read": read, "written": written }));
    }
    for (at, one) in answer["processes"].as_array_mut().into_iter().flatten().enumerate() {
        if let Some((read, written)) = moved_by(all[at].number) {
            one["read"] = read.into();
            one["written"] = written.into();
        }
        // Its bytes are in a source above already.
        one["counted"] = (counted.contains_key(places[at].0.as_str()) || all[at].group == "system").into();
    }
    let traffic = traffic();
    let traffic = traffic.lock().unwrap();
    for (path, sums) in traffic.sums.iter().flatten() {
        let fixed = ["system", "android"].iter().find(|name| *name == path).map(|name| (*name).to_owned());
        // A session holds the desktop and what others have left there.
        let owner = fixed.or_else(|| owners.get(path).cloned().map(|owner| owner.unwrap_or_else(|| if path.contains("/session-") { "desktop" } else { "other" }.into())));
        if let Some(owner) = owner {
            sources.push(json!({ "key": format!("net {path}"), "group": owner, "come": sums[0], "gone": sums[1] }));
        }
    }
    answer["network"] = json!({ "each": traffic.sums.is_some(), "problem": traffic.problem });
    answer["sources"] = sources.into();
    Ok(answer)
}

fn drawn_by(all: &[Process], shares: &HashMap<u32, f64>) -> Value {
    let mut groups: HashMap<&str, f64> = HashMap::new();
    for one in all {
        if let Some(share) = shares.get(&one.number) {
            *groups.entry(&one.group).or_default() += share;
        }
    }
    groups.into_iter().map(|(group, share)| (group.to_owned(), json!(share.min(100.0)))).collect::<Map<_, _>>().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_core_counts_for_itself() {
        let stat = "cpu  20 0 0 180 0 0 0 0 0 0\ncpu0 15 0 0 85 0 0 0 0 0 0\ncpu1 5 0 0 95 0 0 0 0 0 0\nintr 5\ncpufreq 1\n";
        assert_eq!(cores(stat), [(15, 100), (5, 100)]);
    }

    #[test]
    fn a_group_stands_for_one_app_or_for_none() {
        let places = [("/a", "browser"), ("/a", "browser"), ("/s", "desktop"), ("/s", "other"), ("/w", "wine"), ("/w", "wine:npp"), ("/w", "wine"), ("/x", "wine:a"), ("/x", "wine:b")];
        let owners = owners(&places.map(|(path, group)| (path.to_owned(), group)));
        let of = |path: &str| owners[path].as_deref();
        assert_eq!((of("/a"), of("/s"), of("/w"), of("/x")), (Some("browser"), None, Some("wine:npp"), None));
    }

    #[test]
    fn nothing_goes_on_without_the_window() {
        let first = look().unwrap();
        let me = u64::from(std::process::id());
        let mine = first["processes"].as_array().unwrap().iter().find(|one| one["id"] == me).unwrap();
        assert!(mine["read"].is_u64() && mine["counted"].is_boolean());
        assert!(!first["cores"].as_array().unwrap().is_empty() && first["graphics"]["each"].is_boolean());
        assert!(WATCH.lock().unwrap().is_some());
        done().unwrap();
        assert!(WATCH.lock().unwrap().is_none() && !traffic().lock().unwrap().is_wanted);
        // There is no warden here. That has to be a sentence, and not a wrong zero.
        std::thread::sleep(Duration::from_millis(200));
        assert!(!traffic().lock().unwrap().problem.is_empty());
    }
}
