//! Installs Universal OS on a disk. Runs as root, only in the live system, and is started by
//! systemd when the shell asks for something. See docs/architecture.md.
//!
//! { "ask": "disks" }  the disks of this computer. Changes nothing.
//! { "ask": "key" }    a new recovery key, which the user writes down before anything starts.
//! { "ask": "start" }  installs, with the answers of the user. See request.rs.
//! { "ask": "watch" }  follows an installation that runs already.
//! { "ask": "skip" }   ends the download of updates. They come after the first start instead.

mod disks;
mod install;
#[allow(dead_code)]
#[path = "../../luks.rs"]
mod luks;
mod networks;
#[allow(dead_code)]
#[path = "../../people.rs"]
mod people;
mod plan;
#[path = "../../recovery_key.rs"]
mod recovery_key;
mod request;
#[allow(dead_code)]
#[path = "../../run.rs"]
mod run;
#[allow(dead_code)]
#[path = "../../socket.rs"]
mod socket;
mod target;
mod updates;

use request::Request;
use run::Answer;
use serde_json::{json, Value};
use socket::Caller;
use std::fs;
use std::process::exit;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Progress {
    running: bool,
    step: &'static str,
    percent: u8,
    /// How it ended, until another one starts.
    /// What became of the updates is in it, see updates.rs.
    result: Option<Answer<&'static str>>,
}

#[derive(Default)]
struct Job {
    progress: Mutex<Progress>,
    changed: Condvar,
}

impl Job {
    fn set(&self, change: impl FnOnce(&mut Progress)) {
        change(&mut self.progress.lock().unwrap());
        self.changed.notify_all();
    }

    fn start(self: &Arc<Self>, request: Request) -> Answer<()> {
        let mut progress = self.progress.lock().unwrap();
        if progress.running {
            return Err("An installation is already running".into());
        }
        *progress = Progress { running: true, step: "check", ..Progress::default() };
        let job = Arc::clone(self);
        // It goes on when the desktop is restarted. Half a system would help nobody.
        std::thread::spawn(move || {
            let tell = |step, percent| job.set(|progress| (progress.step, progress.percent) = (step, percent));
            let result = install::install(&request, &tell);
            job.set(|progress| {
                progress.running = false;
                progress.result = Some(result);
            });
        });
        Ok(())
    }

    /// Tells every step, and answers when the installation has ended.
    fn follow(&self, caller: &mut Caller) -> Answer<Value> {
        let mut progress = self.progress.lock().unwrap();
        if !progress.running && progress.result.is_none() {
            return Ok(json!({ "state": "none" }));
        }
        let mut last = None;
        while progress.running {
            let now = (progress.step, progress.percent);
            if last != Some(now) {
                last = Some(now);
                drop(progress);
                if !caller.tell(json!({ "step": now.0, "percent": now.1 })) {
                    return Err("Nobody listens".into());
                }
                progress = self.progress.lock().unwrap();
                continue;
            }
            progress = self.changed.wait(progress).unwrap();
        }
        match &progress.result {
            Some(Err(reason)) => Err(reason.clone()),
            Some(Ok(updates)) => Ok(json!({ "state": "done", "updates": updates })),
            None => Ok(json!({ "state": "none" })),
        }
    }
}

fn answer(job: &Arc<Job>, request: &Value, caller: &mut Caller) -> Answer<Value> {
    match request["ask"].as_str() {
        Some("disks") => Ok(disks::now()?.iter().map(disks::describe).collect()),
        Some("key") => recovery_key::Key::new().map(|key| key.shown().into()),
        Some("start") => {
            let read = |path| fs::read_to_string(path).unwrap_or_default();
            let taken = [read("/etc/passwd"), read("/etc/group")].map(|text| request::names_in(&text)).concat();
            job.start(Request::read(request, &taken)?)?;
            job.follow(caller)
        }
        Some("watch") => job.follow(caller),
        Some("skip") => {
            let step = job.progress.lock().unwrap().step;
            if step == "updates" {
                updates::skip();
            }
            Ok(Value::Null)
        }
        _ => Err("Unknown request".into()),
    }
}

fn is_live() -> bool {
    fs::read_to_string("/proc/cmdline").is_ok_and(|line| line.split_whitespace().any(|word| word == "boot=live"))
}

fn main() {
    if unsafe { libc::geteuid() } != 0 || !is_live() {
        eprintln!("The installer runs only in the live system, started by systemd.");
        exit(1);
    }
    let job = Arc::new(Job::default());
    let resting = Arc::clone(&job);
    // After an installation it stays, so the shell can still ask how it ended.
    let may_leave = move || {
        let progress = resting.progress.lock().unwrap();
        !progress.running && progress.result.is_none()
    };
    let served = socket::serve(Duration::from_secs(60), may_leave, move |request, caller| answer(&job, request, caller));
    if let Err(error) = served {
        eprintln!("{error}");
        exit(1);
    }
}
