//! Connecting a Bluetooth device for the first time. Keyboards want a code typed on them, some older
//! devices have a code that is typed here, and others show one that has to be the same on both.
//! BlueZ asks for all of it, and the page shows it.

use crate::phone::{Arg, Bus, Message};
use crate::run::Answer;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const BLUEZ: &str = "org.bluez";
const DEVICE: &str = "org.bluez.Device1";
const AGENTS: &str = "org.bluez.AgentManager1";
const AGENT: &str = "/org/universalos/pairing";
/// BlueZ gives up after a minute.
const PATIENCE: Duration = Duration::from_secs(58);

/// Where the answer of the person goes. Nothing in it means no.
static ANSWERS: Mutex<Option<(String, Sender<Option<String>>)>> = Mutex::new(None);

/// What somebody typed for this device, or null when they do not want to connect it any more.
pub fn answer(address: &str, words: Option<&str>) -> Answer<Value> {
    let answers = ANSWERS.lock().unwrap();
    let (_, sender) = answers.as_ref().filter(|(other, _)| other == address).ok_or("This device no longer asks")?;
    let _ = sender.send(words.map(str::to_owned));
    Ok(Value::Null)
}

/// What the page shows for a question of BlueZ, and whether it waits for an answer.
fn question(message: &Message) -> Option<(Value, bool)> {
    let number = |at: usize| message.body.get(at).and_then(Value::as_u64);
    let code = || number(1).map(|code| format!("{code:06}"));
    Some(match message.member.as_str() {
        "DisplayPasskey" => (json!({ "type": code()?, "typed": number(2).unwrap_or(0) }), false),
        "DisplayPinCode" => (json!({ "type": message.text(1), "typed": 0 }), false),
        "RequestConfirmation" => (json!({ "same": code()? }), true),
        "RequestAuthorization" => (json!({ "allow": true }), true),
        "RequestPinCode" => (json!({ "ask": "code" }), true),
        "RequestPasskey" => (json!({ "ask": "number" }), true),
        _ => return None,
    })
}

/// The answer in the form that BlueZ wants for this question.
fn words_for(member: &str, given: Option<String>) -> Answer<Vec<Arg>> {
    let refused = || "org.bluez.Error.Rejected".to_owned();
    let given = given.ok_or_else(refused)?;
    match member {
        "RequestPinCode" if (1..=16).contains(&given.len()) && given.bytes().all(|letter| letter.is_ascii_graphic()) => Ok(vec![Arg::Text(given)]),
        "RequestPasskey" => given.parse().ok().filter(|code| *code <= 999_999).map(|code| vec![Arg::U32(code)]).ok_or_else(refused),
        "RequestConfirmation" | "RequestAuthorization" => Ok(Vec::new()),
        _ => Err(refused()),
    }
}

/// One question after the other, and only about the device that is being connected.
fn asked(message: &Message, path: &str, answers: &Mutex<Receiver<Option<String>>>, tell: &impl Fn(Value)) -> Answer<Vec<Arg>> {
    if message.member == "Release" || message.member == "Cancel" {
        return Ok(Vec::new());
    }
    if message.text(0) != path {
        return Err("org.bluez.Error.Rejected".into());
    }
    // The device is one that the person has just chosen here.
    if message.member == "AuthorizeService" {
        return Ok(Vec::new());
    }
    let (about, waits) = question(message).ok_or("org.bluez.Error.Rejected")?;
    tell(about);
    if !waits {
        return Ok(Vec::new());
    }
    let given = answers.lock().unwrap().recv_timeout(PATIENCE).unwrap_or(None);
    words_for(&message.member, given)
}

fn path_of(system: &Bus, address: &str) -> Answer<String> {
    let objects = system.objects(BLUEZ, "/")?;
    let mut devices = objects.as_object().into_iter().flatten();
    let found = devices.find(|(_, about)| about[DEVICE]["Address"].as_str().is_some_and(|other| other.eq_ignore_ascii_case(address)));
    found.map(|(path, _)| path.clone()).ok_or_else(|| "The device is no longer near".into())
}

/// Connects the device for the first time. `tell` hands on what the person has to see.
pub fn pair(address: &str, tell: impl Fn(Value)) -> Answer<()> {
    let system = Bus::of_system()?;
    let path = path_of(&system, address)?;
    let (sender, answers) = channel();
    {
        let mut open = ANSWERS.lock().unwrap();
        if open.is_some() {
            return Err("Another device is being connected. Try again afterwards".into());
        }
        *open = Some((address.to_owned(), sender));
    }
    let (show, shown) = channel();
    let work = {
        let (system, show) = (Arc::clone(&system), show.clone());
        std::thread::spawn(move || {
            let result = pair_now(&system, &path, answers, show.clone());
            // Nothing in it means that it is over.
            let _ = show.send(Value::Null);
            result
        })
    };
    for mut about in shown.iter().take_while(|about| !about.is_null()) {
        about["address"] = address.into();
        tell(about);
    }
    let result = work.join().unwrap_or_else(|_| Err("The device could not be connected".into()));
    *ANSWERS.lock().unwrap() = None;
    system.end();
    tell(json!({ "address": address, "end": true }));
    result
}

fn pair_now(system: &Arc<Bus>, path: &str, answers: Receiver<Option<String>>, show: Sender<Value>) -> Answer<()> {
    let answers = Arc::new(Mutex::new(answers));
    let (inside, place) = (Arc::clone(&answers), path.to_owned());
    system.serve(AGENT, move |message| asked(message, &place, &inside, &|about| drop(show.send(about))));
    system.call(BLUEZ, "/org/bluez", AGENTS, "RegisterAgent", &[Arg::path(AGENT), "KeyboardDisplay".into()], 10)?;
    let is_over = Arc::new(AtomicBool::new(false));
    // Somebody can also stop while a code is typed on the device. No question waits for an answer
    // then, so it is looked for here.
    let watcher = {
        let (system, is_over, path) = (Arc::clone(system), Arc::clone(&is_over), path.to_owned());
        std::thread::spawn(move || {
            while !is_over.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(200));
                // While a question waits, it has the lock and gets the answer itself.
                if answers.try_lock().is_ok_and(|answers| matches!(answers.try_recv(), Ok(None))) {
                    let _ = system.call(BLUEZ, &path, DEVICE, "CancelPairing", &[], 10);
                }
            }
        })
    };
    let result = system.call(BLUEZ, path, DEVICE, "Pair", &[], 70).map(drop);
    is_over.store(true, Ordering::Relaxed);
    let _ = watcher.join();
    let _ = system.call(BLUEZ, "/org/bluez", AGENTS, "UnregisterAgent", &[Arg::path(AGENT)], 10);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(member: &str, body: Value) -> Message {
        let mut message = Message::default();
        (message.member, message.body) = (member.into(), body.as_array().unwrap().clone());
        message
    }

    fn ask(member: &str, body: Value, given: Option<&str>) -> (Answer<Vec<Arg>>, Vec<Value>) {
        let (sender, answers) = channel();
        sender.send(given.map(str::to_owned)).unwrap();
        let told = Mutex::new(Vec::new());
        let result = asked(&message(member, body), "/dev", &Mutex::new(answers), &|about| told.lock().unwrap().push(about));
        (result, told.into_inner().unwrap())
    }

    #[test]
    fn each_question_has_its_answer() {
        let (result, told) = ask("DisplayPasskey", json!(["/dev", 4711, 2]), None);
        assert!(result.unwrap().is_empty());
        assert_eq!(told, [json!({ "type": "004711", "typed": 2 })]);
        assert_eq!(ask("DisplayPinCode", json!(["/dev", "0420"]), None).1, [json!({ "type": "0420", "typed": 0 })]);
        assert!(matches!(&ask("RequestPinCode", json!(["/dev"]), Some("0000")).0.unwrap()[..], [Arg::Text(code)] if code == "0000"));
        assert!(matches!(ask("RequestPasskey", json!(["/dev"]), Some("004711")).0.unwrap()[..], [Arg::U32(4711)]));
        assert_eq!(ask("RequestConfirmation", json!(["/dev", 7]), Some("")).1, [json!({ "same": "000007" })]);
    }

    #[test]
    fn everything_else_is_refused() {
        for (member, body, given) in [
            ("RequestPinCode", json!(["/dev"]), Some("12345678901234567")),
            ("RequestPinCode", json!(["/dev"]), Some("")),
            ("RequestPinCode", json!(["/dev"]), None),
            ("RequestPasskey", json!(["/dev"]), Some("1000000")),
            ("RequestPasskey", json!(["/dev"]), Some("x")),
            ("RequestConfirmation", json!(["/dev", 7]), None),
            ("RequestConfirmation", json!(["/other", 7]), Some("")),
            ("AuthorizeService", json!(["/other", "uuid"]), Some("")),
            ("Something", json!(["/dev"]), Some("")),
        ] {
            assert!(ask(member, body.clone(), given).0.is_err(), "{member} {body} {given:?}");
        }
    }

    #[test]
    fn nobody_answers_for_a_device_that_does_not_ask() {
        assert!(answer("AA:BB:CC:00:11:99", Some("1")).is_err());
    }

    /// Against tests/phone/pretend_phone.py, which answers in place of BlueZ.
    #[test]
    #[ignore = "needs the pretend phone"]
    fn it_connects_a_keyboard_with_a_code() {
        let told = Mutex::new(Vec::new());
        pair("AA:BB:CC:00:11:33", |about| told.lock().unwrap().push(about)).unwrap();
        let mine = |mut about: Value| {
            about["address"] = "AA:BB:CC:00:11:33".into();
            about
        };
        let steps = [json!({ "type": "004711", "typed": 0 }), json!({ "type": "004711", "typed": 6 }), json!({ "end": true })];
        assert_eq!(told.into_inner().unwrap(), steps.map(mine));

        // An old one with a code of its own, and somebody who does not want to go on.
        let old = "AA:BB:CC:00:11:44";
        pair(old, |about| drop((about["ask"] == "code").then(|| answer(old, Some("0000")).unwrap()))).unwrap();
        assert!(pair(old, |about| drop((about["ask"] == "code").then(|| answer(old, Some("1111")).unwrap()))).unwrap_err().contains("AuthenticationFailed"));
        assert!(pair(old, |about| drop((about["ask"] == "code").then(|| answer(old, None).unwrap()))).is_err());
        let slow = "AA:BB:CC:00:11:55";
        let error = pair(slow, |about| drop((about["type"] == "123456").then(|| answer(slow, None).unwrap()))).unwrap_err();
        assert!(error.contains("AuthenticationCanceled"), "{error}");
        assert!(answer(slow, None).is_err());
    }
}
