//! Messages, contacts and the last calls of a phone over Bluetooth. The phone has to allow it: an
//! iPhone with "Show Notifications" and "Sync Contacts" in its Bluetooth settings, and Android
//! with a question.
//!
//! An iPhone only passes on what comes while it is connected, and nothing of groups.

use super::bus::Arg;
use super::hub::Hub;
use super::keys::sha256;
use super::packet::now;
use super::people::{self, is_same_number, plain_number};
use super::store::Linked;
use crate::run::Answer;
use serde_json::{json, Value};
use std::sync::Arc;

const OBEX: &str = "org.bluez.obex";
const ACCESS: &str = "org.bluez.obex.MessageAccess1";
const MESSAGE: &str = "org.bluez.obex.Message1";
const BOOK: &str = "org.bluez.obex.PhonebookAccess1";
/// The list of a phone has at most this much of a message. The rest is fetched when it is longer.
const SHORT: u8 = 255;

/// The connection is being made, or the phone did not allow it.
const OPENING: &str = "";
const FAILED: &str = "-";

/// All messages with one person belong together, however the number is written.
fn thread_of(number: &str) -> u64 {
    let plain = plain_number(number);
    let key = if plain.len() < 7 { number.trim().to_lowercase() } else { plain[plain.len().saturating_sub(9)..].to_owned() };
    // Few enough bits that every language can hold the number.
    sha256(&[key.as_bytes()]).iter().take(6).fold(0, |sum, byte| sum << 8 | u64::from(*byte))
}

/// "20261224T101500", in the time of this place, as milliseconds since 1970.
fn time_of(text: &str) -> Option<u64> {
    let part = |from: usize, size: usize| text.get(from..from + size)?.parse::<i32>().ok();
    let mut time = unsafe { std::mem::zeroed::<libc::tm>() };
    (time.tm_year, time.tm_mon, time.tm_mday) = (part(0, 4)? - 1900, part(4, 2)? - 1, part(6, 2)?);
    (time.tm_hour, time.tm_min, time.tm_sec) = (part(9, 2)?, part(11, 2)?, part(13, 2)?);
    time.tm_isdst = -1;
    u64::try_from(unsafe { libc::mktime(&mut time) }).ok().map(|seconds| seconds * 1000)
}

/// The number at the end of the path of a message.
fn number_of(path: &str) -> u64 {
    path.rsplit("message").next().and_then(|number| number.parse().ok()).unwrap_or(1).max(1)
}

/// Turns what the phone lists into the form that talk.rs reads.
fn entry(path: &str, about: &Value, out: bool) -> Option<Value> {
    let text = |key: &str| about[key].as_str().unwrap_or_default();
    let (address, name) = if out { ("RecipientAddress", "Recipient") } else { ("SenderAddress", "Sender") };
    let number = [text(address), text(name)].into_iter().find(|text| !text.is_empty())?;
    if text("Type").eq_ignore_ascii_case("email") {
        return None;
    }
    Some(json!({
        "thread_id": thread_of(number), "date": time_of(text("Timestamp"))?, "type": if out { 2 } else { 1 }, "read": if out || about["Read"] == true { 1 } else { 0 },
        "_id": number_of(path), "body": text("Subject"), "addresses": [{ "address": number }],
    }))
}

/// The words of a message and who wrote it, from the form in which phones hand it out.
fn read_message(text: &str) -> Option<(String, String)> {
    let (head, rest) = text.split_once("BEGIN:MSG")?;
    let words = rest.split_once('\n')?.1;
    let end = words.rfind("END:MSG")?;
    let words = words[..end].trim_end_matches(['\r', '\n']).replace("\r\n", "\n");
    // The first card is who wrote it.
    let sender = people::read(head.split_once("BEGIN:BENV").map_or(head, |(head, _)| head)).into_iter().next();
    Some((words, sender.and_then(|person| person.numbers.into_iter().next()).unwrap_or_default()))
}

/// The same form, for a message that is sent.
fn write_message(number: &str, words: &str) -> String {
    // Its end is found by these words, so they cannot be part of it.
    let words = words.replace("END:MSG", "END :MSG").replace("\r\n", "\n").replace('\n', "\r\n");
    let body = format!("BEGIN:MSG\r\n{words}\r\nEND:MSG\r\n");
    let card = |number: &str| format!("BEGIN:VCARD\r\nVERSION:2.1\r\nN:\r\nTEL:{number}\r\nEND:VCARD\r\n");
    format!(
        "BEGIN:BMSG\r\nVERSION:1.0\r\nSTATUS:READ\r\nTYPE:SMS_GSM\r\nFOLDER:telecom/msg/outbox\r\n{}BEGIN:BENV\r\n{}BEGIN:BBODY\r\nCHARSET:UTF-8\r\nLENGTH:{}\r\n{body}END:BBODY\r\nEND:BENV\r\nEND:BMSG\r\n",
        card(""), card(number), body.len()
    )
}

impl Hub {
    /// Begins once for every time that a phone comes near.
    pub fn begin_texts(self: &Arc<Self>, device: &Linked, address: &str) {
        {
            let mut sessions = self.radio.sessions.lock().unwrap();
            if sessions.contains_key(address) {
                return;
            }
            sessions.insert(address.to_owned(), OPENING.to_owned());
        }
        let can = self.blue(device).map(|blue| blue.can()).unwrap_or_default();
        let may = |ability: &str| device.may(ability) && can.contains(&ability);
        let (files, contacts, messages) = (device.may("files"), may("contacts"), may("messages"));
        let (hub, device, address) = (Arc::clone(self), device.clone(), address.to_owned());
        std::thread::spawn(move || {
            if files {
                if let Err(reason) = hub.take_files_over_bluetooth() {
                    eprintln!("Files over Bluetooth do not come in: {reason}");
                }
            }
            let mut trouble = None;
            if contacts {
                trouble = hub.fetch_people(&device.id, &address).err().map(|reason| format!("The contacts did not come: {reason}"));
            }
            let session = if messages { hub.open_texts(&device, &address) } else { Ok(FAILED.to_owned()) };
            trouble = session.as_ref().err().map(|reason| format!("The messages did not come: {reason}")).or(trouble);
            hub.with_talk(&device.id, |talk| talk.trouble = trouble);
            if let Some(place) = hub.radio.sessions.lock().unwrap().get_mut(&address) {
                *place = session.unwrap_or_else(|_| FAILED.to_owned());
            }
            hub.changed();
        });
    }

    /// Closes the connection, and the next look at the phones opens it again.
    pub fn end_texts(&self, address: &str) {
        let session = self.radio.sessions.lock().unwrap().remove(address);
        if let Some(session) = session.filter(|session| session.starts_with('/')) {
            self.end_obex(&session);
        }
    }

    fn texts_session(&self, address: &str) -> Option<String> {
        self.radio.sessions.lock().unwrap().get(address).filter(|session| session.starts_with('/')).cloned()
    }

    pub fn has_texts(&self, id: &str) -> bool {
        self.linked(id).and_then(|device| device.bluetooth).is_some_and(|address| self.texts_session(&address).is_some())
    }

    /// The page wants to see the messages now.
    pub fn refresh_texts(self: &Arc<Self>, device: &Linked, address: &str) {
        let state = self.radio.sessions.lock().unwrap().get(address).cloned();
        match state.as_deref() {
            Some(OPENING) | None => {}
            // The user may have allowed it on the phone in the meantime.
            Some(FAILED) => self.end_texts(address),
            Some(session) => {
                let (hub, device, session) = (Arc::clone(self), device.clone(), session.to_owned());
                std::thread::spawn(move || hub.list_texts(&device, &session, 40, false));
            }
        }
    }

    /// Asks for one file of the phone and reads it.
    fn fetch_text(&self, path: &str, interface: &str, method: &str, args: impl FnOnce(String) -> Vec<Arg>) -> Answer<String> {
        let (_, place, file) = self.new_file()?;
        drop(file);
        let answer = self.session_bus()?.call(OBEX, path, interface, method, &args(place.to_string_lossy().into_owned()), 60);
        let result = answer.map_err(|error| super::bluetooth::reason(&error)).and_then(|answer| {
            let transfer = answer.first().and_then(Value::as_str).ok_or("The phone did not answer")?;
            self.wait_transfer(transfer, 30, |_| true)?;
            let bytes = std::fs::read(&place).map_err(|error| error.to_string())?;
            Ok(String::from_utf8_lossy(&bytes[..bytes.len().min(64 << 20)]).into_owned())
        });
        let _ = std::fs::remove_file(place);
        result
    }

    /* ---------- Contacts and the last calls ---------- */

    fn fetch_people(&self, id: &str, address: &str) -> Answer<()> {
        let session = self.obex(address, "pbap")?;
        let result = self.fetch_book(&session, "pb", &["VERSION", "FN", "N", "TEL"], u16::MAX).map(|text| {
            let mut found = people::read(&text);
            found.retain(|person| !person.name.is_empty());
            found.sort_by_key(|person| person.name.to_lowercase());
            self.with_talk(id, |talk| talk.people = found);
        });
        // Not every phone has a list of calls for others.
        if let Ok(text) = self.fetch_book(&session, "cch", &["VERSION", "FN", "N", "TEL", "X-IRMC-CALL-DATETIME"], 100) {
            let calls: Vec<Value> = people::read(&text).iter().map(|call| {
                json!({ "name": call.name, "number": call.numbers.first(), "date": call.time.as_deref().and_then(time_of), "way": call.way })
            }).collect();
            self.with_talk(id, |talk| talk.history = calls);
        }
        self.end_obex(&session);
        self.changed();
        result
    }

    fn fetch_book(&self, session: &str, book: &str, fields: &[&str], most: u16) -> Answer<String> {
        self.session_bus()?.call(OBEX, session, BOOK, "Select", &["int".into(), book.into()], 30).map_err(|error| super::bluetooth::reason(&error))?;
        let fields = fields.iter().map(|field| (*field).to_owned()).collect();
        let filter = Arg::Map(vec![("Format", "vcard30".into()), ("MaxCount", Arg::U16(most)), ("Fields", Arg::Texts(fields))]);
        self.fetch_text(session, BOOK, "PullAll", |place| vec![Arg::Text(place), filter])
    }

    pub fn call_history(&self, id: &str) -> Answer<Value> {
        self.linked(id).ok_or("This device is not linked")?;
        Ok(self.with_talk(id, |talk| {
            let name = |call: &Value| call["number"].as_str().map(|number| talk.name(number));
            talk.history.iter().map(|call| {
                let mut call = call.clone();
                if call["name"] == "" {
                    call["name"] = name(&call).into();
                }
                call
            }).collect()
        }))
    }

    /* ---------- Messages ---------- */

    fn open_texts(self: &Arc<Self>, device: &Linked, address: &str) -> Answer<String> {
        let session = self.obex(address, "map")?;
        let result = self.session_bus()?.call(OBEX, &session, ACCESS, "SetFolder", &["/telecom/msg".into()], 30);
        if let Err(error) = result {
            self.end_obex(&session);
            return Err(super::bluetooth::reason(&error));
        }
        self.list_texts(device, &session, 200, false);
        Ok(session)
    }

    fn list_texts(self: &Arc<Self>, device: &Linked, session: &str, most: u16, tell: bool) -> bool {
        let Ok(bus) = self.session_bus() else { return false };
        let mut messages = Vec::new();
        for (folder, out) in [("inbox", false), ("sent", true)] {
            let filter = Arg::Map(vec![("MaxCount", Arg::U16(most)), ("SubjectLength", Arg::Byte(SHORT))]);
            let Ok(answer) = bus.call(OBEX, session, ACCESS, "ListMessages", &[folder.into(), filter], 40) else { continue };
            for (path, about) in answer.first().and_then(Value::as_object).into_iter().flatten() {
                let Some(mut entry) = entry(path, about, out) else { continue };
                // The list cuts long ones off.
                if entry["body"].as_str().is_some_and(|body| body.len() + 4 >= usize::from(SHORT)) {
                    if let Some((words, _)) = self.whole_text(path) {
                        entry["body"] = words.into();
                    }
                }
                messages.push(entry);
            }
        }
        eprintln!("DEBUG list {tell} {messages:?}");
        self.take_texts(device, &messages, tell);
        !messages.is_empty()
    }

    fn whole_text(&self, path: &str) -> Option<(String, String)> {
        read_message(&self.fetch_text(path, MESSAGE, "Get", |place| vec![Arg::Text(place), Arg::Bool(false)]).ok()?)
    }

    fn take_texts(self: &Arc<Self>, device: &Linked, messages: &[Value], tell: bool) {
        let new = self.with_talk(&device.id, |talk| {
            for message in messages.iter().filter(|message| message["type"] == 2) {
                talk.forget_own(message["thread_id"].as_u64().unwrap_or(0), message["body"].as_str().unwrap_or_default(), message["date"].as_u64().unwrap_or(0));
            }
            talk.add_messages(&messages.into())
        });
        let threads: Vec<String> = messages.iter().map(|message| message["thread_id"].to_string()).collect();
        self.desk.event(json!({ "messages": { "device": device.id, "threads": threads } }));
        for message in new.into_iter().filter(|_| tell) {
            self.tell_message(device, message);
        }
        self.changed();
    }

    /// The phone got a message and says where it is.
    pub fn hear_text(self: &Arc<Self>, path: &str) {
        eprintln!("DEBUG heard {path} {:?}", self.radio.sessions.lock().unwrap());
        let Some(session) = path.rsplit_once("/message").map(|(session, _)| session.to_owned()) else { return };
        let address = self.radio.sessions.lock().unwrap().iter().find(|(_, open)| **open == session).map(|(address, _)| address.clone());
        let Some(device) = address.and_then(|address| self.linked(&super::bluetooth::id_of(&address))).filter(|device| device.may("messages")) else { return };
        let (hub, path) = (Arc::clone(self), path.to_owned());
        std::thread::spawn(move || {
            // What is found in a list appears in the same way, and has more than its place then.
            eprintln!("DEBUG about {:?}", hub.session_bus().and_then(|bus| bus.all(OBEX, &path, MESSAGE)));
            let Ok(about) = hub.session_bus().and_then(|bus| bus.all(OBEX, &path, MESSAGE)) else { return };
            if about["Timestamp"].as_str().is_some_and(|time| !time.is_empty()) {
                return;
            }
            hub.list_texts(&device, &session, 10, true);
            let id = number_of(&path);
            let is_known = hub.with_talk(&device.id, |talk| talk.has(id));
            if is_known {
                return;
            }
            // Some phones only hand the message itself out.
            let Some((words, number)) = hub.whole_text(&path).filter(|(_, number)| !number.is_empty()) else { return };
            let message = json!({
                "thread_id": thread_of(&number), "date": now().as_millis() as u64, "type": 1, "read": 0, "_id": id, "body": words, "addresses": [{ "address": number }],
            });
            hub.take_texts(&device, &[message], true);
        });
    }

    pub fn send_text(self: &Arc<Self>, id: &str, number: &str, words: &str) -> Answer<Value> {
        let (device, address) = self.blue_partner(id, "messages")?;
        let session = self.texts_session(&address).ok_or("The phone does not pass its messages on. Allow it in the Bluetooth settings of the phone.")?;
        let (_, place, mut file) = self.new_file()?;
        let result = std::io::Write::write_all(&mut file, write_message(number, words).as_bytes()).map_err(|error| error.to_string()).and_then(|()| {
            let args = [Arg::Text(place.to_string_lossy().into_owned()), "outbox".into(), Arg::Map(Vec::new())];
            let answer = self.session_bus()?.call(OBEX, &session, ACCESS, "PushMessage", &args, 60).map_err(|error| super::bluetooth::reason(&error))?;
            self.wait_transfer(answer.first().and_then(Value::as_str).ok_or("The phone did not answer")?, 30, |_| true)
        });
        let _ = std::fs::remove_file(place);
        result?;
        let message = json!({
            "thread_id": thread_of(number), "date": now().as_millis() as u64, "type": 2, "read": 1, "_id": 0, "body": words, "addresses": [{ "address": number }],
        });
        self.take_texts(&device, &[message], false);
        Ok(Value::Null)
    }

    /// The name of somebody who calls, from the contacts of any linked device.
    pub fn name_of_caller(&self, number: &str) -> Option<String> {
        let talks = self.talks.lock().unwrap();
        let mut people = talks.values().flat_map(|talk| &talk.people);
        people.find(|person| person.numbers.iter().any(|other| is_same_number(other, number))).map(|person| person.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_of_one_person_belong_together() {
        assert_eq!(thread_of("+49 171 2345678"), thread_of("0171/2345678"));
        assert_ne!(thread_of("0171 2345678"), thread_of("0171 2345679"));
        assert_eq!(thread_of("My Bank "), thread_of("my bank"));
        assert!(thread_of("x") < 1 << 53);
    }

    #[test]
    fn a_list_is_read() {
        let about = json!({ "Subject": "Hi", "Timestamp": "20261224T101500", "Sender": "Ana", "SenderAddress": "+491712345678", "Type": "sms-gsm", "Read": false });
        let message = entry("/org/bluez/obex/client/session2/message1125899906842625", &about, false).unwrap();
        assert_eq!((&message["_id"], &message["body"], &message["read"], &message["addresses"][0]["address"]), (&json!(1125899906842625u64), &json!("Hi"), &json!(0), &json!("+491712345678")));
        assert_eq!(time_of("20261224T101501").unwrap() - message["date"].as_u64().unwrap(), 1000);
        assert_eq!(entry("/message1", &json!({ "Subject": "x", "Timestamp": "20261224T101500", "Sender": "a", "Type": "email" }), false), None);
        assert_eq!(entry("/message1", &json!({ "Subject": "x", "Timestamp": "soon", "Sender": "a" }), false), None);
    }

    #[test]
    fn whole_messages_are_written_and_read() {
        let text = write_message("+491712345678", "Hello,\nEND:MSG\nBye ü");
        assert!(text.contains("LENGTH:46\r\n"), "{text}");
        let (words, _) = read_message(&text).unwrap();
        assert_eq!(words, "Hello,\nEND :MSG\nBye ü");
        let theirs = "BEGIN:BMSG\r\nVERSION:1.0\r\nBEGIN:VCARD\r\nVERSION:3.0\r\nN:Ana\r\nFN:Ana\r\nTEL:+49171\r\nEND:VCARD\r\nBEGIN:BENV\r\nBEGIN:BBODY\r\nBEGIN:MSG\r\nHi\r\nEND:MSG\r\nEND:BBODY\r\nEND:BENV\r\nEND:BMSG\r\n";
        assert_eq!(read_message(theirs), Some(("Hi".into(), "+49171".into())));
        assert_eq!(read_message("nothing"), None);
    }
}
