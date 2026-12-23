//! Does the parts of Android support that need root. Android itself runs in Waydroid, and
//! everything else, like opening an app, is done by the bridge without rights.
//!
//! { "ask": "setup", "google": true }  gets Android ready, changes its kind or updates it
//! { "ask": "prepare" }                before each start: draws in the way that the desktop does
//! { "ask": "install" }                installs the app that waits at a fixed place
//! { "ask": "number" }                 the number under which Google knows this Android
//! { "ask": "stop" }                   stops Android and all it started
//! { "ask": "remove" }                 deletes Android with all its apps and their data
//!
//! No request carries a name, a path or a command.

#[allow(dead_code)]
#[path = "../../android_facts.rs"]
mod android_facts;
mod inside;
#[allow(dead_code)]
#[path = "../../run.rs"]
mod run;
mod setup;
#[allow(dead_code)]
#[path = "../../socket.rs"]
mod socket;

use run::{run, Answer};
use serde_json::Value;
use socket::Caller;
use std::process::exit;
use std::sync::Mutex;
use std::time::Duration;

/// Also takes the network of Android away, and tells what the user started to end.
fn stop() -> Answer<()> {
    run("systemctl", &["stop", "waydroid-container.service"], 100).map(|_| ())
}

fn answer(request: &Value, caller: &mut Caller) -> Answer<Value> {
    static CHANGES: Mutex<()> = Mutex::new(());
    let done = |()| Value::Null;
    let ask = request["ask"].as_str().unwrap_or_default();
    if ask == "stop" {
        // While Android is being set up nothing runs that could be stopped.
        return stop().map(done);
    }
    let Ok(_one) = CHANGES.try_lock() else { return Err("Android is busy with something else. Try again in a moment".into()) };
    match ask {
        "setup" => setup::setup(request["google"] == true, |step| {
            caller.tell(step);
        })
        .map(done),
        "remove" => setup::remove().map(done),
        _ if android_facts::installed().is_none() => Err("Android is not set up".into()),
        "prepare" => setup::prepare().map(done),
        "install" => inside::install().map(done),
        "number" => inside::number().map(Value::from),
        _ => Err("Unknown request".into()),
    }
}

fn main() {
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("This is started by systemd when an Android app needs it.");
        exit(1);
    }
    if let Err(error) = socket::serve(Duration::from_secs(60), || true, answer) {
        eprintln!("{error}");
        exit(1);
    }
}
