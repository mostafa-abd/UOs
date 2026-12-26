//! Phones and other computers: files, messages, calls. The bridge itself never talks to them: it
//! starts a second process of itself for that (service.rs), passes requests on, and carries files
//! between the folder of that process and those of the user. See docs/phone.md.

mod bluetooth;
mod bus;
mod calls;
pub mod clipboard;
mod desk;
mod doors;
mod http;
mod hotspot;
mod hub;
mod keys;
mod link;
mod nearby;
mod networks;
mod packet;
mod page;
mod people;
pub mod places;
mod secure;
pub mod service;
mod store;
mod talk;
mod texts;
mod transfer;
#[cfg(test)]
mod tests;

pub use bus::{Arg, Bus, Message};

use crate::files;
use crate::run::Answer;
use crate::save_places;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

type Waiting = Arc<Mutex<HashMap<u64, Sender<Answer<Value>>>>>;

struct Service {
    door: ChildStdin,
    waiting: Waiting,
}

static SERVICE: Mutex<Option<Service>> = Mutex::new(None);
static NEWS: Mutex<Option<Sender<Value>>> = Mutex::new(None);
static LAST: AtomicU64 = AtomicU64::new(0);

/// Files that are sent at once.
const MOST_FILES: usize = 500;
const STOPPED: &str = "The connection to devices stopped. Try again";

/// Keys, linked devices, and files on their way. Only this user can read it, and no app of the page.
pub fn folder() -> PathBuf {
    files::home().join(".config/universal-os/phone")
}

fn is_needed() -> bool {
    store::Store::load(&folder()).is_needed()
}

/// Tells what devices do, for as long as the desktop runs.
pub fn listen(mut on_news: impl FnMut(Value)) {
    let (sender, news) = channel();
    *NEWS.lock().unwrap() = Some(sender);
    tidy();
    std::thread::spawn(places::listen);
    if is_needed() {
        let _ = with_service(|_| Ok(()));
    }
    for mut event in news {
        match event.as_object().and_then(|event| event.keys().next()).map(String::as_str) {
            Some("take") => {
                let about = event["take"].take();
                std::thread::spawn(move || take_in(&about));
            }
            Some("place") => {
                let about = event["place"].take();
                let sender = NEWS.lock().unwrap().clone();
                std::thread::spawn(move || {
                    let place = match places::open_wifi(&about) {
                        Ok(id) => json!({ "disk": id }),
                        Err(reason) => json!({ "error": reason, "name": about["name"] }),
                    };
                    if let Some(sender) = sender {
                        let _ = sender.send(json!({ "opened": place }));
                    }
                });
            }
            Some("clip") => {
                if let Err(reason) = clipboard::put(event["clip"]["text"].as_str().unwrap_or_default()) {
                    eprintln!("{reason}");
                }
            }
            Some("left") => places::close_wifi(event["left"].as_str().unwrap_or_default()),
            _ => on_news(event),
        }
    }
}

fn start() -> Answer<Service> {
    let mut child = Command::new("/proc/self/exe")
        .arg("--phone")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("The connection to devices did not start: {error}"))?;
    let (Some(door), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return Err(STOPPED.into()) };
    let waiting = Waiting::default();
    let answers = Arc::clone(&waiting);
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let Ok(mut message) = serde_json::from_str::<Value>(&line) else { continue };
            if let Some(event) = message.get_mut("event") {
                if let Some(news) = NEWS.lock().unwrap().as_ref() {
                    let _ = news.send(event.take());
                }
            } else if let Some(sender) = message["id"].as_u64().and_then(|id| answers.lock().unwrap().remove(&id)) {
                let _ = sender.send(match message["error"].as_str() {
                    Some(reason) => Err(reason.to_owned()),
                    None => Ok(message["answer"].take()),
                });
            }
        }
        let _ = child.wait();
        // Another one may have been started already.
        SERVICE.lock().unwrap().take_if(|service| Arc::ptr_eq(&service.waiting, &answers));
        answers.lock().unwrap().clear();
        std::thread::sleep(Duration::from_secs(20));
        if is_needed() {
            let _ = with_service(|_| Ok(()));
        }
    });
    Ok(Service { door, waiting })
}

fn with_service<T>(work: impl FnOnce(&mut Service) -> Answer<T>) -> Answer<T> {
    let mut service = SERVICE.lock().unwrap();
    if service.is_none() {
        *service = Some(start()?);
    }
    work(service.as_mut().expect("it was started above"))
}

fn ask(name: &str, about: &Value) -> Answer<Value> {
    let id = LAST.fetch_add(1, Ordering::Relaxed);
    let (sender, answer) = channel();
    with_service(|service| {
        service.waiting.lock().unwrap().insert(id, sender);
        let line = format!("{}\n", json!({ "id": id, "ask": name, "about": about }));
        service.door.write_all(line.as_bytes()).map_err(|_| STOPPED.into())
    })?;
    answer.recv().unwrap_or_else(|_| Err(STOPPED.into()))
}

/* ---------- Files ---------- */

/// Files that a crash left behind.
fn tidy() {
    for entry in std::fs::read_dir(folder()).into_iter().flatten().flatten() {
        if entry.file_name().to_str().is_some_and(|name| name.starts_with("in-") || name.starts_with("out-")) {
            transfer::drop_lent(&entry.path());
        }
    }
}

/// Puts a file that arrived into the folder for such files.
fn take_in(about: &Value) {
    let file = about["file"].as_str().filter(|file| file.starts_with("in-") && !file.contains('/')).unwrap_or("in-");
    let wanted = about["name"].as_str().unwrap_or("File");
    let place = save_places::kind_from_phone(wanted);
    let taken = save_places::folder(place).and_then(|_| {
        let place = save_places::path(place)?;
        Ok((files::take_in(&folder().join(file), &place, wanted)?, place))
    });
    let mut answer = json!({ "move": about["move"] });
    match taken {
        Ok((name, place)) => (answer["name"], answer["place"]) = (name, place.into()),
        Err(reason) => {
            let _ = std::fs::remove_file(folder().join(file));
            answer["error"] = reason.into();
        }
    }
    let _ = ask("phone.taken", &answer);
}

/// All files that belong to what the user chose, with their names. A folder brings its own name.
fn collect(path: &Path, name: &str, found: &mut Vec<(PathBuf, String)>) -> Answer<()> {
    if found.len() >= MOST_FILES {
        return Err(format!("At most {MOST_FILES} files can be sent at once"));
    }
    if !path.is_dir() {
        found.push((path.to_owned(), name.to_owned()));
        return Ok(());
    }
    for entry in std::fs::read_dir(path).map_err(files::why)?.flatten() {
        let inner = entry.file_name().to_string_lossy().into_owned();
        // Links could lead anywhere, and hidden files are not what somebody means to send.
        if !inner.starts_with('.') && entry.file_type().is_ok_and(|kind| !kind.is_symlink()) {
            collect(&entry.path(), &format!("{name}/{inner}"), found)?;
        }
    }
    Ok(())
}

/// Gives files of the user to the other process. In the same disk that takes no space.
fn lend(paths: &Value) -> Answer<Vec<Value>> {
    let mut found = Vec::new();
    for path in paths.as_array().into_iter().flatten().filter_map(Value::as_str) {
        let full = PathBuf::from(files::full_path(path)?);
        let name = full.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        collect(&full, &name, &mut found)?;
    }
    keys::prepare(&folder())?;
    let mut lent = Vec::new();
    for (path, name) in found {
        let file = format!("out-{}", LAST.fetch_add(1, Ordering::Relaxed));
        // Alone in a folder it keeps its own name, which Bluetooth passes on.
        let place = folder().join(&file);
        let inside = place.join(path.file_name().unwrap_or_default());
        let result = std::fs::create_dir(&place)
            .and_then(|()| std::fs::hard_link(&path, &inside).or_else(|_| std::fs::copy(&path, &inside).map(drop)))
            .and_then(|()| inside.metadata());
        match result {
            Ok(about) => {
                let modified = about.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map(|time| time.as_millis() as u64);
                lent.push(json!({ "file": file, "name": name, "size": about.len(), "modified": modified }));
            }
            Err(error) => {
                transfer::drop_lent(&place);
                give_back(&lent);
                return Err(files::why(error));
            }
        }
    }
    if lent.is_empty() { Err("There is nothing to send".into()) } else { Ok(lent) }
}

fn give_back(lent: &[Value]) {
    for file in lent {
        transfer::drop_lent(&folder().join(file["file"].as_str().unwrap_or("out-")));
    }
}

/// Does what the page asked. The request is one object, for example { device, text }.
pub fn call(name: &str, about: &Value) -> Answer<Value> {
    match name {
        "phone.send" | "phone.near" | "phone.share" if !about["files"].is_null() => {
            let mut about = about.clone();
            let lent = lend(&about["files"])?;
            about["files"] = lent.clone().into();
            // The other process removes them when it is done.
            ask(name, &about).inspect_err(|_| give_back(&lent))
        }
        // At the start of the desktop. Without any device nothing has to run for it.
        "phone.known" => if is_needed() { ask("phone.state", about) } else { Ok(Value::Null) },
        "phone.clip" => ask(name, &json!({ "device": about["device"], "text": clipboard::get()? })),
        "phone.taken" => Err("Unknown request".into()),
        "phone.hotspot" => match about["on"].as_bool() {
            None => Ok(hotspot::state()),
            Some(true) => {
                // The other process opens the firewall for it, and stays for as long as it is on.
                let state = ask("phone.look", &Value::Null)?;
                hotspot::start(state["name"].as_str().unwrap_or_default())
            }
            Some(false) => hotspot::stop(),
        },
        _ => ask(name, about),
    }
}
