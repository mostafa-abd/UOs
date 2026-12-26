//! Calls of a phone, taken with the microphone and the speakers of this computer. The phone sees
//! this computer as a hands-free set, like the one of a car. PipeWire speaks that language and
//! carries the sound. It is asked over D-Bus who calls, and told what to do.

use super::bus::{Bus, Message};
use super::hub::{Hub, Notice};
use super::packet::text;
use super::store::Linked;
use crate::run::Answer;
use serde_json::{json, Value};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

const TELEPHONY: &str = "org.pipewire.Telephony";
const TOP: &str = "/org/pipewire/Telephony";
const GATEWAY: &str = "org.pipewire.Telephony.AudioGateway1";
const CALL: &str = "org.pipewire.Telephony.Call1";
/// The key of the message about a call.
const KEY: &str = "hands:call";

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    path: String,
    /// The Bluetooth address of the phone.
    address: String,
    number: String,
    name: String,
    /// active, held, dialing, alerting, incoming or waiting
    state: String,
    /// When somebody answered.
    since: Option<Instant>,
}

/// One phone that can make calls here: its place, its address and its calls.
type Gateway = (String, String, Vec<Call>);

fn read(bus: &Bus) -> Vec<Gateway> {
    let Ok(gateways) = bus.objects(TELEPHONY, TOP) else { return Vec::new() };
    let list = gateways.as_object().into_iter().flatten().filter_map(|(path, about)| Some((path, about.get(GATEWAY)?["Address"].as_str()?.to_uppercase())));
    list.map(|(path, address)| {
        let calls = bus.objects(TELEPHONY, path).unwrap_or_default();
        let calls = calls.as_object().into_iter().flatten().filter_map(|(path, about)| read_call(path, &address, about.get(CALL)?)).collect();
        (path.clone(), address, calls)
    }).collect()
}

fn read_call(path: &str, address: &str, about: &Value) -> Option<Call> {
    let state = about["State"].as_str().filter(|state| *state != "disconnected")?;
    Some(Call {
        path: path.to_owned(), address: address.to_owned(), number: text(&about["LineIdentification"], 60), name: text(&about["Name"], 120), state: state.to_owned(),
        since: None,
    })
}

fn is_ringing(call: &Call) -> bool {
    matches!(call.state.as_str(), "incoming" | "waiting")
}

/// Only what a phone can dial.
fn good_number(number: &str) -> Answer<String> {
    let plain: String = number.chars().filter(|letter| !matches!(letter, ' ' | '-' | '/' | '(' | ')' | '.' | '\u{a0}')).collect();
    let good = (1..=40).contains(&plain.len()) && plain.char_indices().all(|(at, letter)| letter.is_ascii_digit() || matches!(letter, '*' | '#') || (at == 0 && letter == '+'));
    if good { Ok(plain) } else { Err("This is not a number that can be called".into()) }
}

impl Hub {
    pub fn start_calls(self: &Arc<Self>) {
        let Ok(session) = self.session_bus() else { return };
        let (sender, news) = channel();
        let rules = ["type='signal',sender='org.pipewire.Telephony'", "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.pipewire.Telephony'"];
        let heard = session.listen(&rules, move |message: &Message| {
            if message.path.starts_with(TOP) || message.text(0) == TELEPHONY {
                let _ = sender.send(());
            }
        });
        if let Err(reason) = heard {
            return eprintln!("Calls are not followed: {reason}");
        }
        let hub = Arc::clone(self);
        std::thread::spawn(move || loop {
            hub.refresh_calls(&session);
            match news.recv() {
                Ok(()) => while !matches!(news.recv_timeout(Duration::from_millis(60)), Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected)) {},
                Err(_) => return,
            }
        });
    }

    fn refresh_calls(self: &Arc<Self>, bus: &Bus) {
        let gateways = if bus.has(TELEPHONY) { read(bus) } else { Vec::new() };
        let allowed = |address: &str| self.linked(&super::bluetooth::id_of(address)).filter(|device| device.may("calls"));
        let before = self.radio.calls.lock().unwrap().clone();
        let mut calls: Vec<Call> = gateways.iter().filter(|(_, address, _)| allowed(address).is_some()).flat_map(|(_, _, calls)| calls.clone()).collect();
        for call in &mut calls {
            let old = before.iter().find(|old| old.path == call.path);
            call.since = old.and_then(|old| old.since).or_else(|| (call.state == "active").then(Instant::now));
            if let Some(name) = self.name_of_caller(&call.number) {
                call.name = name;
            }
        }
        *self.radio.calls.lock().unwrap() = calls.clone();
        let phones: Vec<String> = gateways.iter().filter_map(|(_, address, _)| allowed(address)).map(|device| device.id).collect();
        self.show("hands", json!({ "phones": phones, "calls": calls.iter().map(|call| self.view_call(call)).collect::<Vec<_>>() }));

        let name = |call: &Call| [&call.name, &call.number].into_iter().find(|text| !text.is_empty()).cloned().unwrap_or_else(|| "Unknown number".into());
        let ringing = calls.iter().find(|call| is_ringing(call));
        let rang = before.iter().find(|call| is_ringing(call));
        match (rang, ringing) {
            (old, Some(call)) if old.is_none_or(|old| old.path != call.path || old.name != call.name || old.number != call.number) => {
                let phone = allowed(&call.address).map(|device| device.name).unwrap_or_default();
                let second = calls.iter().any(|other| other.state == "active");
                let answer = if second { "Hold and answer" } else { "Answer" };
                self.desk.tell(Notice::new(KEY, format!("{} is calling", name(call)), format!("On {phone}")).with("answer", answer).with("decline", "Decline").urgent());
            }
            (Some(old), None) => {
                self.desk.untell(KEY);
                if !calls.iter().any(|call| call.path == old.path) {
                    let is_missed = !std::mem::take(&mut *self.declined.lock().unwrap());
                    if is_missed {
                        self.desk.tell(Notice::new(format!("missed:{}", super::bluetooth::id_of(&old.address)), format!("Missed call from {}", name(old)), "").with("open", "Show"));
                    }
                }
            }
            _ => {}
        }
        // While somebody talks, the app shows how to end it.
        if calls.iter().any(|call| call.state == "active") && !before.iter().any(|call| call.state == "active") {
            self.desk.event(json!({ "talking": true }));
        }
    }

    fn view_call(&self, call: &Call) -> Value {
        json!({
            "id": call.path, "device": super::bluetooth::id_of(&call.address), "name": call.name, "number": call.number, "state": call.state,
            "seconds": call.since.map(|since| since.elapsed().as_secs()),
        })
    }

    /// Whether calls of this device can be taken here, because it is connected over Bluetooth too.
    pub fn answers_calls(&self, device: &Linked) -> bool {
        let phones = self.radio.phones.lock().unwrap();
        let blue = self.store().devices.into_iter().filter(|other| other.bluetooth.is_some() && (other.id == device.id || other.name.eq_ignore_ascii_case(&device.name)));
        let mut blue = blue.filter(|other| other.may("calls")).filter_map(|other| other.bluetooth);
        blue.any(|address| phones.get(&address).is_some_and(|phone| phone.connected && phone.can().contains(&"calls")))
    }

    /// Answer or decline, from the message of the system.
    pub fn answer_call(&self, action: &str) -> Answer<Value> {
        let call = self.radio.calls.lock().unwrap().iter().find(|call| is_ringing(call)).cloned().ok_or("The call has ended")?;
        match action {
            "answer" => self.do_call(&call.path, "answer"),
            "decline" => self.do_call(&call.path, "end"),
            _ => {
                self.desk.event(json!({ "open": { "what": "hands", "device": super::bluetooth::id_of(&call.address), "action": "open" } }));
                Ok(Value::Null)
            }
        }
    }

    pub fn do_call(&self, path: &str, what: &str) -> Answer<Value> {
        let calls = self.radio.calls.lock().unwrap().clone();
        let call = calls.iter().find(|call| call.path == path).ok_or("The call has ended")?;
        let gateway = path.rsplit_once('/').map_or(path, |(gateway, _)| gateway);
        let bus = self.session_bus()?;
        let result = match (what, call.state.as_str()) {
            // The first call waits until the second one is over.
            ("answer", "waiting") => bus.call(TELEPHONY, gateway, GATEWAY, "HoldAndAnswer", &[], 20),
            ("answer", _) => bus.call(TELEPHONY, path, CALL, "Answer", &[], 20),
            ("swap", _) => bus.call(TELEPHONY, gateway, GATEWAY, "SwapCalls", &[], 20),
            ("end", _) => {
                *self.declined.lock().unwrap() = is_ringing(call);
                bus.call(TELEPHONY, path, CALL, "Hangup", &[], 20)
            }
            _ => return Err("Unknown request".into()),
        };
        result.map(|_| Value::Null).map_err(|error| super::bluetooth::reason(&error))
    }

    fn gateway(&self, id: &str) -> Answer<String> {
        let (_, address) = self.blue_partner(id, "calls")?;
        let gateways = read(&*self.session_bus()?);
        gateways.into_iter().find(|(_, other, _)| *other == address).map(|(path, ..)| path).ok_or_else(|| "The phone is not connected for calls".into())
    }

    pub fn dial(&self, id: &str, number: &str) -> Answer<Value> {
        let number = good_number(number)?;
        self.session_bus()?.call(TELEPHONY, &self.gateway(id)?, GATEWAY, "Dial", &[number.as_str().into()], 30).map(|_| Value::Null).map_err(|error| super::bluetooth::reason(&error))
    }

    /// A key that is pressed during a call.
    pub fn tone(&self, id: &str, key: &str) -> Answer<Value> {
        if key.len() != 1 || !key.bytes().all(|key| key.is_ascii_digit() || b"*#".contains(&key)) {
            return Err("This is not a key of a phone".into());
        }
        self.session_bus()?.call(TELEPHONY, &self.gateway(id)?, GATEWAY, "SendTones", &[key.into()], 10).map(|_| Value::Null).map_err(|error| super::bluetooth::reason(&error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_numbers_are_dialled() {
        assert_eq!(good_number(" +49 (171) 234-567 "), Ok("+49171234567".into()));
        assert_eq!(good_number("*100#"), Ok("*100#".into()));
        for number in ["", "Ana", "1;2", "12+3", "1,2", &"1".repeat(41)] {
            assert!(good_number(number).is_err(), "{number}");
        }
    }

    #[test]
    fn calls_that_are_over_are_no_calls() {
        let about = |state: &str| json!({ "LineIdentification": "+49171", "Name": "", "State": state });
        assert_eq!(read_call("/a", "X", &about("disconnected")), None);
        assert!(is_ringing(&read_call("/a", "X", &about("incoming")).unwrap()));
        assert!(!is_ringing(&read_call("/a", "X", &about("active")).unwrap()));
    }
}
