//! The process that talks to phones and other computers. It runs only while a device is linked or
//! the app is open. The system lets it reach no files but its own, so whatever a strange device
//! sends cannot touch those of the user.
//!
//! It gets requests as lines of JSON, { id, ask, about }, and answers with { id, answer } or
//! { id, error }. News are { event }.

use super::bus::Bus;
use super::desk::Post;
use super::hub::Hub;
use super::{doors, folder, networks, transfer};
use crate::mail::service::confine;
use crate::run::Answer;
use serde_json::{json, Value};
use std::io::BufRead;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The name of this computer in its network.
fn host_name() -> String {
    let mut name = [0u8; 65];
    unsafe { libc::gethostname(name.as_mut_ptr().cast(), 64) };
    let end = name.iter().position(|byte| *byte == 0).unwrap_or(0);
    let name = super::packet::good_name(&String::from_utf8_lossy(&name[..end]));
    if name.is_empty() || name == "universal-os" || name == "localhost" { "Universal OS".into() } else { name }
}

fn is_laptop() -> bool {
    let supplies = std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten();
    supplies.into_iter().any(|supply| supply.file_name().to_string_lossy().starts_with("BAT"))
}

pub fn answer(hub: &Arc<Hub>, ask: &str, about: &Value) -> Answer<Value> {
    let text = |key: &str| about[key].as_str().unwrap_or_default();
    let device = text("device");
    let on = about["on"].as_bool().unwrap_or(false);
    let done = |()| Value::Null;
    match ask {
        "phone.state" => Ok(hub.view()),
        "phone.look" => {
            hub.look();
            Ok(hub.view())
        }
        "phone.name" => hub.rename(text("name")),
        "phone.trust" => hub.trust_network(text("network"), on),
        "phone.link" => hub.link(device),
        "phone.unlink" => hub.unlink(device),
        "phone.allow" => hub.allow(device, text("ability"), on),
        "phone.answer" => hub.answer(text("key"), on),
        "phone.ring" => hub.send(device, "find", "findmyphone.request", json!({})),
        "phone.ping" => hub.send(device, "", "ping", json!({})),
        "phone.clip" => {
            let words = Some(text("text")).filter(|words| !words.is_empty() && words.len() < 1 << 20).ok_or("There is no text to send")?;
            hub.send(device, "clipboard", "clipboard", json!({ "content": words }))
        }
        "phone.address" => {
            let address = Some(text("address")).filter(|address| address.starts_with("https://") || address.starts_with("http://"));
            hub.send(device, "files", "share.request", json!({ "url": address.ok_or("This is not a page of the web")? }))
        }
        "phone.send" => hub.send_files(device, transfer::outgoing(about)?),
        "phone.near" => hub.send_nearby(device, about),
        "phone.share" => hub.open_page(about),
        "phone.unshare" => {
            hub.close_page();
            Ok(Value::Null)
        }
        "phone.stop" => hub.stop_move(about["move"].as_u64().unwrap_or(0)),
        "phone.clear" => hub.clear_moves(),
        "phone.taken" => {
            let result = about["name"].as_str().map(|name| (name.to_owned(), text("place").to_owned())).ok_or_else(|| text("error").to_owned());
            hub.taken(about["move"].as_u64().unwrap_or(0), &result)
        }
        "phone.threads" => hub.threads(device),
        "phone.thread" => hub.thread(device, &about["thread"], about["before"].as_u64()),
        "phone.find" => hub.find_texts(device, text("text")),
        "phone.see" => hub.see_thread(device, &about["thread"]),
        "phone.text" => hub.text(device, &about["to"], text("text")),
        "phone.attached" => hub.attached(device, &about["part"], text("name")),
        "phone.notices" => hub.notices(device),
        "phone.dismiss" => hub.dismiss(device, text("notice")),
        "phone.reply" => hub.reply(device, text("notice"), text("text")),
        "phone.press" => hub.press(device, text("notice"), text("action")),
        "phone.people" => hub.people(device),
        "phone.media" => hub.media(device, text("player"), text("action")),
        "phone.calls" => hub.call_history(device),
        "phone.dial" => hub.dial(device, text("number")),
        "phone.tone" => hub.tone(device, text("key")),
        "phone.call" => hub.do_call(text("call"), text("what")),
        "phone.bluetooth" => {
            if on {
                return hub.look_for_phones();
            }
            hub.end_look_for_phones();
            Ok(Value::Null)
        }
        "phone.pair" => hub.link_phone(text("address")),
        "phone.connect" => hub.connect_phone(device),
        "phone.mute" => hub.send(device, "calls", "telephony.request_mute", json!({})),
        "phone.browse" => hub.send(device, "browse", "sftp.request", json!({ "startBrowsing": true })),
        "phone.nearby" => hub.with_store(|store| {
            store.nearby = on;
            ((), true)
        }).map(done),
        _ => Err("Unknown request".into()),
    }
}

/// Runs until the bridge closes the door, or until nobody needs it any more.
pub fn main() {
    let folder = folder();
    let (name, laptop) = (host_name(), is_laptop());
    if let Err(reason) = super::keys::prepare(&folder).and_then(|()| confine(std::slice::from_ref(&folder), Vec::new())) {
        eprintln!("Phone runs without its limits for files: {reason}");
    }
    let session = Bus::of_session().map_err(|reason| eprintln!("{reason}")).ok();
    let post = Post::new(session.clone());
    let hub = match Hub::new(folder, name, laptop, Arc::clone(&post) as Arc<dyn super::hub::Desk>) {
        Ok(hub) => hub,
        Err(reason) => return eprintln!("Phone did not start: {reason}"),
    };
    post.follow(&hub);
    if let Err(reason) = hub.start_nearby() {
        hub.show("noNearby", reason.into());
    }
    if let Err(reason) = hub.start() {
        hub.show("problem", reason.into());
    }
    match Bus::of_system() {
        Ok(system) => {
            hub.start_bluetooth(Arc::clone(&system), session);
            let hub = Arc::clone(&hub);
            std::thread::spawn(move || networks::follow(&system, |networks| hub.set_networks(networks)));
        }
        Err(reason) => eprintln!("The networks are not known: {reason}"),
    }
    doors::follow(&hub);

    let busy = Arc::new(AtomicUsize::new(0));
    let (watcher, working) = (Arc::clone(&hub), Arc::clone(&busy));
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(20));
        if working.load(Ordering::SeqCst) == 0 && !watcher.is_needed() {
            doors::close_all();
            std::process::exit(0);
        }
    });
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(request) = serde_json::from_str::<Value>(&line) else { continue };
        busy.fetch_add(1, Ordering::SeqCst);
        let (hub, post, busy) = (Arc::clone(&hub), Arc::clone(&post), Arc::clone(&busy));
        std::thread::spawn(move || {
            let result = answer(&hub, request["ask"].as_str().unwrap_or_default(), &request["about"]);
            post.say(&match result {
                Ok(answer) => json!({ "id": request["id"], "answer": answer }),
                Err(reason) => json!({ "id": request["id"], "error": reason }),
            });
            busy.fetch_sub(1, Ordering::SeqCst);
        });
    }
    doors::close_all();
}
