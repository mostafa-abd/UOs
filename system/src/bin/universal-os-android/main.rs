//! Does the parts of Android support that need root. Android itself runs in Waydroid, and
//! everything else, like opening an app, is done by the bridge without rights.
//!
//! { "ask": "setup", "google": true }  gets Android ready, changes its kind or updates it
//! { "ask": "prepare" }                before each start: draws in the way that the desktop does
//! { "ask": "start" }                  starts Android for the user of the desktop
//! { "ask": "wake" }                   wakes Android up if it sleeps
//! { "ask": "rest" }                   lets it sleep, while nobody sees its windows
//! { "ask": "install" }                installs the app that waits at a fixed place, and tells
//!                                     which one it was if Android says so
//! { "ask": "icons" }                  copies the icons of apps to where the desktop can read them
//! { "ask": "number" }                 the number under which Google knows this Android
//! { "ask": "stop" }                   stops Android and all it started
//! { "ask": "remove" }                 deletes Android with all its apps and their data
//!
//! No request carries a name, a path or a command. Only root may talk to the service of Waydroid
//! (see dbus-1/system.d/universal-os-android.conf), so this is the only way to it.

#[allow(dead_code)]
#[path = "../../android_facts.rs"]
mod android_facts;
#[allow(dead_code)]
#[path = "../../folder.rs"]
mod folder;
mod frames;
mod icons;
mod inside;
#[allow(dead_code)]
#[path = "../../run.rs"]
mod run;
mod session;
mod setup;
#[allow(dead_code)]
#[path = "../../socket.rs"]
mod socket;

use run::Answer;
use serde_json::Value;
use socket::Caller;
use std::process::exit;
use std::sync::Mutex;
use std::time::Duration;

fn answer(request: &Value, caller: &mut Caller) -> Answer<Value> {
    static CHANGES: Mutex<()> = Mutex::new(());
    let done = |()| Value::Null;
    let ask = request["ask"].as_str().unwrap_or_default();
    match ask {
        // While Android is being set up nothing runs that could be stopped.
        "stop" => return session::stop().map(done),
        // An app can be opened while another one is being installed.
        "wake" => return session::wake().map(done),
        "rest" => return session::rest().map(done),
        "icons" => return icons::copy().map(done),
        _ => {}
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
        "start" => session::start().map(done),
        "install" => inside::install().map(Value::from),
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
