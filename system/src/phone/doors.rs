//! The firewall lets nobody in. For the time that this process runs, a helper with more rights
//! opens a few doors in it, only for the networks that the user called their own. They close by
//! themselves when this process does not ask again.

use super::hub::Hub;
use crate::run::Answer;
use crate::socket::ask;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const HELPER: &str = "/run/universal-os-doors.sock";
/// The helper opens them for two minutes.
const AGAIN: Duration = Duration::from_secs(50);

/// Doors that are open: the plug or antenna, and what for.
static OPEN: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

fn request(what: &str, device: &str, door: &str) -> Answer<Value> {
    ask(HELPER, &json!({ "ask": what, "device": device, "door": door }), |_| ())
}

/// What has to be open now.
fn wanted(hub: &Hub) -> Vec<(String, String)> {
    let store = hub.store();
    let mut doors = Vec::new();
    for network in hub.own_networks() {
        let device = |door: &str| (network.device.clone(), door.to_owned());
        doors.push(device("link"));
        if store.nearby || hub.is_watched() {
            doors.push(device("nearby"));
        }
        if hub.has_page() {
            doors.push(device("page"));
        }
        if network.kind == "hotspot" {
            doors.push(device("hotspot"));
        }
    }
    doors
}

/// Opens what is needed and closes the rest.
pub fn settle(hub: &Hub, again: bool) {
    let mut open = OPEN.lock().unwrap();
    let wanted = wanted(hub);
    for (device, door) in open.iter().filter(|door| !wanted.contains(door)) {
        let _ = request("close", device, door);
    }
    let mut problem = None;
    for (device, door) in wanted.iter().filter(|door| again || !open.contains(door)) {
        problem = request("open", device, door).err().or(problem);
    }
    hub.show("closed", problem.map(Value::from).unwrap_or_default());
    *open = wanted;
}

pub fn follow(hub: &Arc<Hub>) {
    let hub = Arc::clone(hub);
    std::thread::spawn(move || loop {
        settle(&hub, true);
        for _ in 0..AGAIN.as_secs() / 2 {
            std::thread::sleep(Duration::from_secs(2));
            settle(&hub, false);
        }
    });
}

pub fn close_all() {
    for (device, door) in OPEN.lock().unwrap().drain(..) {
        let _ = request("close", &device, &door);
    }
}
