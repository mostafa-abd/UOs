//! The notes of the person in an account that is there already, so that a phone can show them. There
//! are two ways, and both are open to every program:
//!
//! - **mail**: the folder "Notes" of a mail account (IMAP), as iPhone, iPad and Mac keep notes there.
//!   Each note is a message with a type of its own and a name that stays (X-Uniform-Type-Identifier
//!   and X-Universally-Unique-Identifier). A message cannot be changed, so a changed note is a new
//!   message with the same name, and the old one goes.
//! - **cloud**: the app Notes of a Nextcloud, through its API in version 1. Android and iPhone have an
//!   app for it. A note is Markdown there.
//!
//! The page owns the notes and decides which of them go out. Here is only what the server has, in one
//! book as with calendars (store.rs), with the changes that wait.

use super::accounts::{Account, Place};
use super::http::{Client, Reply, Url};
use super::store::{self, Book, LONGEST};
use super::random;
use crate::mail::accounts as mail;
use crate::mail::imap::{Imap, Mailbox, Message};
use crate::mail::letter;
use crate::run::Answer;
use mail_builder::headers::{address::Address, date::Date, raw::Raw};
use mail_builder::MessageBuilder;
use mail_parser::MessageParser;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub const WHAT: &str = "notes";
/// The page saw an older state. It reads again and decides then.
pub const CHANGED: &str = "changed";
/// The type that Apple gives to a message that is a note.
const TYPE: &str = "com.apple.mail-note";
const HEADERS: &str = "BODY.PEEK[HEADER.FIELDS (X-UNIFORM-TYPE-IDENTIFIER X-UNIVERSALLY-UNIQUE-IDENTIFIER X-MAIL-CREATED-DATE DATE SUBJECT)]";
const MOST: usize = 5000;
/// So many are read with one request.
const AT_ONCE: usize = 50;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// The name of the only book of an account.
pub fn name() -> String {
    store::name_of(WHAT)
}

fn text<'a>(about: &'a Value, key: &str) -> &'a str {
    about[key].as_str().unwrap_or_default()
}

fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 100 && name.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"-_.".contains(&letter))
}

/* ---------- What the two ways have in common ---------- */

/// A note that is on the server: its own name here if it has one, its place there, and a mark that is
/// another one after each change.
#[derive(Clone, Debug, PartialEq)]
struct Found {
    name: Option<String>,
    there: String,
    mark: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Note {
    title: String,
    text: String,
    changed: u64,
    made: u64,
    /// It has something that cannot be carried, such as a picture, so nothing is written over it.
    more: bool,
}

enum Sent {
    Done { there: String, mark: String },
    Conflict(Found, Note),
    /// It is not there any more.
    Gone,
    Refused(String),
}

/// The notes that are on the server. Only a whole list tells that a note is missing there.
struct Listing {
    notes: Vec<Found>,
    whole: bool,
}

trait Shelf {
    fn list(&mut self) -> Answer<Listing>;
    fn read(&mut self, wanted: &[Found], take: &mut dyn FnMut(&Found, Note) -> Answer<()>) -> Answer<()>;
    /// Without `old` the note is new.
    fn put(&mut self, name: &str, old: Option<(&str, &str)>, note: &Note) -> Answer<Sent>;
    /// `Gone` is what is wanted here. `for_good` is for a note that nobody may read any more.
    fn delete(&mut self, name: &str, there: &str, mark: &str, for_good: bool) -> Answer<Sent>;
}

/* ---------- A mail account ---------- */

struct Letters {
    line: Imap,
    name: String,
    address: String,
    folder: Option<String>,
    trash: Option<String>,
    validity: u32,
    /// The notes that are there: the name and the uid of each.
    there: Vec<(String, u32)>,
}

/// "Notes" at the top, or below the inbox where everything is there.
fn folder_of(boxes: &[Mailbox]) -> Option<String> {
    boxes.iter().find(|place| place.title.eq_ignore_ascii_case("notes")).map(|place| place.name.clone())
}

struct Head {
    name: String,
    title: String,
    changed: u64,
    made: u64,
}

fn head(headers: &[u8]) -> Option<Head> {
    let letter = MessageParser::default().parse_headers(headers)?;
    let raw = |name: &str| letter.header_raw(name).unwrap_or_default().trim().to_owned();
    if !raw("X-Uniform-Type-Identifier").eq_ignore_ascii_case(TYPE) {
        return None;
    }
    let changed = letter.date().filter(|date| date.is_valid()).map_or(0, |date| date.to_timestamp().max(0) as u64);
    let made = mail_parser::DateTime::parse_rfc822(&raw("X-Mail-Created-Date")).filter(|date| date.is_valid()).map_or(changed, |date| date.to_timestamp().max(0) as u64);
    Some(Head { name: raw("X-Universally-Unique-Identifier"), title: letter::clean(letter.subject().unwrap_or_default(), 500), changed, made })
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The text of one message, always as HTML.
fn note_of(message: &Message, head: &Head) -> Option<Note> {
    let parts = message.parts();
    let part = parts.iter().find(|part| !part.attached && ["text/html", "text/plain"].contains(&part.kind.as_str()))?;
    let own = format!("BODY[{}]", part.path);
    let mut html = letter::html_of(part, message.bytes(&own));
    let mut more = parts.len() > 1 || html.chars().count() >= letter::LONGEST_HTML;
    if part.kind == "text/plain" {
        html = html.replace('\r', "").lines().map(|line| format!("<div>{}</div>", if line.is_empty() { "<br>".to_owned() } else { escape(line) })).collect();
    } else {
        let small = html.to_ascii_lowercase();
        more |= ["<object", "<img", "<table", "<video", "<audio"].iter().any(|tag| small.contains(tag));
    }
    Some(Note { title: head.title.clone(), text: html, changed: head.changed, made: head.made, more })
}

impl Letters {
    fn open(account: &mail::Account) -> Answer<Letters> {
        let mut line = Imap::open(account)?;
        let boxes = line.boxes()?;
        let trash = boxes.iter().find(|place| place.role == Some("trash")).map(|place| place.name.clone());
        Ok(Letters { line, name: account.name.clone(), address: account.address.clone(), folder: folder_of(&boxes), trash, validity: 0, there: Vec::new() })
    }

    fn mark(&self, uid: u32) -> String {
        format!("{}.{uid}", self.validity)
    }

    fn uid(&self, mark: &str) -> Option<u32> {
        let (validity, uid) = mark.split_once('.')?;
        (validity == self.validity.to_string()).then(|| uid.parse().ok()).flatten()
    }

    /// Looks at the folder as it is now and remembers which notes there are from `first` on.
    fn look(&mut self, first: u32) -> Answer<()> {
        let Some(folder) = self.folder.clone() else { return Ok(()) };
        let selected = self.line.select(&folder)?;
        let is_new = self.validity != selected.validity;
        self.validity = selected.validity;
        // All numbers mean something else now.
        let first = if is_new { 1 } else { first };
        self.there.retain(|(_, uid)| *uid < first);
        if selected.count == 0 {
            return Ok(());
        }
        let mut found = Vec::new();
        self.line.read(&format!("{first}:*"), &format!("UID FLAGS {HEADERS}"), &mut |message| {
            let (Some(uid), false) = (message.uid(), message.has("\\Deleted")) else { return };
            // The last message answers also when all of them are older.
            if let Some(head) = head(message.header()).filter(|_| uid >= first) {
                found.push((head.name, uid));
            }
        })?;
        self.there.extend(found);
        self.there.sort_by_key(|(_, uid)| *uid);
        Ok(())
    }

    fn newest(&self, name: &str) -> Option<u32> {
        self.there.iter().rev().find(|(own, _)| own == name).map(|(_, uid)| *uid)
    }

    /// Takes one message away. Where a message without a folder is still in "All Mail", as at Gmail,
    /// and where a person deleted it, it goes to the trash.
    fn take_away(&mut self, uid: u32, is_deleted: bool) -> Answer<()> {
        match self.trash.clone().filter(|_| is_deleted || self.line.can("X-GM-EXT-1")) {
            Some(trash) => self.line.move_to(uid, &trash)?,
            None => self.line.erase(uid)?,
        }
        self.there.retain(|(_, own)| *own != uid);
        Ok(())
    }

    fn read_one(&mut self, name: &str, uid: u32) -> Answer<Option<(Found, Note)>> {
        let found = Found { name: Some(name.to_owned()), there: uid.to_string(), mark: self.mark(uid) };
        let mut result = None;
        self.read(std::slice::from_ref(&found), &mut |found, note| {
            result = Some((found.clone(), note));
            Ok(())
        })?;
        Ok(result)
    }

    fn message(&self, name: &str, note: &Note) -> Answer<Vec<u8>> {
        let me = Address::new_address(Some(self.name.as_str()).filter(|name| !name.is_empty()), self.address.as_str());
        let host = self.address.split_once('@').map_or("localhost", |(_, host)| host);
        let letter = MessageBuilder::new()
            .header("X-Uniform-Type-Identifier", Raw::new(TYPE))
            .header("X-Universally-Unique-Identifier", Raw::new(name))
            .header("X-Mail-Created-Date", Raw::new(Date::new(if note.made > 0 { note.made } else { note.changed } as i64).to_rfc822()))
            .from(me)
            .date(note.changed as i64)
            .message_id(format!("{}@{host}", random()))
            .subject(note.title.as_str())
            .html_body(note.text.as_str());
        letter.write_to_vec().map_err(|error| error.to_string())
    }
}

impl Shelf for Letters {
    fn list(&mut self) -> Answer<Listing> {
        self.look(1)?;
        let mut seen = HashSet::new();
        let mut list: Vec<Found> = Vec::new();
        for (name, uid) in self.there.iter().rev().take(MOST) {
            // The newest message of a name is the note. Another one with the same name was written
            // somewhere else at the same time, so it is a note too.
            let is_first = is_name(name) && seen.insert(name.clone());
            let own = if is_first { name.clone() } else { format!("other.{}.{uid}", self.validity) };
            list.push(Found { name: Some(own), there: uid.to_string(), mark: self.mark(*uid) });
        }
        Ok(Listing { notes: list, whole: self.there.len() <= MOST })
    }

    fn read(&mut self, wanted: &[Found], take: &mut dyn FnMut(&Found, Note) -> Answer<()>) -> Answer<()> {
        for some in wanted.chunks(AT_ONCE) {
            let by_uid: HashMap<u32, &Found> = some.iter().filter_map(|found| Some((self.uid(&found.mark)?, found))).collect();
            let mut uids: Vec<u32> = by_uid.keys().copied().collect();
            uids.sort_unstable();
            if uids.is_empty() {
                continue;
            }
            let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            let (mut read, mut deeper) = (Vec::new(), Vec::new());
            self.line.read(&set, &format!("UID FLAGS BODYSTRUCTURE {HEADERS} BODY.PEEK[1]"), &mut |message| {
                let (Some(uid), Some(head)) = (message.uid(), head(message.header())) else { return };
                let Some(found) = by_uid.get(&uid) else { return };
                let path = message.parts().into_iter().find(|part| !part.attached && part.kind.starts_with("text/")).map(|part| part.path);
                match path {
                    Some(path) if path != "1" => deeper.push((uid, path)),
                    _ => read.extend(note_of(message, &head).map(|note| ((*found).clone(), note))),
                }
            })?;
            for (uid, path) in deeper {
                self.line.read(&uid.to_string(), &format!("UID FLAGS BODYSTRUCTURE {HEADERS} BODY.PEEK[{path}]"), &mut |message| {
                    let note = head(message.header()).and_then(|head| note_of(message, &head));
                    read.extend(note.map(|note| (by_uid[&uid].clone(), note)));
                })?;
            }
            for (found, note) in read {
                take(&found, note)?;
            }
        }
        Ok(())
    }

    fn put(&mut self, name: &str, old: Option<(&str, &str)>, note: &Note) -> Answer<Sent> {
        if self.folder.is_none() {
            self.folder = Some(self.line.make("Notes")?);
            self.look(1)?;
        }
        let old = old.and_then(|(_, mark)| self.uid(mark)).filter(|uid| self.there.iter().any(|(_, own)| own == uid));
        if let Some(newest) = self.newest(name).filter(|newest| Some(*newest) != old) {
            let theirs = self.read_one(name, newest)?;
            if let Some((found, theirs)) = theirs {
                if theirs.text != note.text {
                    return Ok(Sent::Conflict(found, theirs));
                }
                // It went out before, and only the answer was lost.
                if let Some(old) = old {
                    self.take_away(old, false)?;
                }
                return Ok(Sent::Done { there: found.there, mark: found.mark });
            }
        }
        let folder = self.folder.clone().ok_or("The folder for notes does not exist")?;
        let last = self.there.iter().map(|(_, uid)| *uid).max().unwrap_or(0);
        let message = self.message(name, note)?;
        self.line.add(&folder, "\\Seen", &message)?;
        self.look(last + 1)?;
        let new = self.newest(name).filter(|uid| Some(*uid) != old).ok_or("The mail server did not save the note")?;
        // The old one goes only when the new one is there.
        if let Some(old) = old {
            self.take_away(old, false)?;
        }
        Ok(Sent::Done { there: new.to_string(), mark: self.mark(new) })
    }

    fn delete(&mut self, name: &str, _there: &str, mark: &str, for_good: bool) -> Answer<Sent> {
        let own = self.uid(mark).filter(|uid| self.there.iter().any(|(_, own)| own == uid));
        if let Some(newest) = self.newest(name).filter(|newest| Some(*newest) != own) {
            if let Some((found, theirs)) = self.read_one(name, newest)? {
                if let Some(own) = own {
                    self.take_away(own, !for_good)?;
                }
                return Ok(Sent::Conflict(found, theirs));
            }
        }
        if let Some(own) = own {
            self.take_away(own, !for_good)?;
        }
        Ok(Sent::Gone)
    }
}

/* ---------- A Nextcloud ---------- */

struct Cloud {
    client: Client,
    base: Url,
}

const JSON: (&str, &str) = ("Accept", "application/json");

/// Whether Markdown has something that a note here does not know, and that would be lost.
fn has_more(text: &str) -> bool {
    let line = |line: &str| {
        let start = line.trim_start();
        start.starts_with("```") || start.starts_with("~~~") || start.starts_with('>') || start.starts_with('|') || start.starts_with("[^")
    };
    // A sign after a backslash is only a sign.
    let has = |sign: &str| text.match_indices(sign).any(|(at, _)| !text[..at].ends_with('\\'));
    has("![") || has("](") || text.lines().any(line)
}

impl Cloud {
    fn url(&self, rest: &str) -> Answer<Url> {
        self.base.join(&format!("{}/index.php/apps/notes/api/v1/notes{rest}", self.base.path.trim_end_matches('/')))
    }

    fn found(value: &Value) -> Answer<Found> {
        let id = value["id"].as_u64().ok_or("The answer of the server was not understood")?;
        let mark = value["etag"].as_str().filter(|mark| !mark.is_empty() && mark.len() < 200 && !mark.contains(['"', ',', '\r', '\n']));
        let mark = mark.ok_or("The app Notes on this Nextcloud is too old. Version 4.1 or newer is required")?;
        Ok(Found { name: None, there: id.to_string(), mark: mark.to_owned() })
    }

    /// None when the server could not read its own file.
    fn note(value: &Value) -> Option<Note> {
        let text = value["content"].as_str().filter(|_| value["error"] != true)?.replace("\r\n", "\n");
        let changed = value["modified"].as_u64().unwrap_or(0);
        Some(Note { title: letter::clean(text_or_empty(&value["title"]), 500), more: value["readonly"] == true || has_more(&text), text, changed, made: changed })
    }

    fn json(reply: &Reply) -> Answer<Value> {
        serde_json::from_slice(&reply.body).map_err(|_| "The answer of the server was not understood".to_owned())
    }

    fn get(&mut self, id: &str) -> Answer<Option<(Found, Note)>> {
        let url = self.url(&format!("/{id}"))?;
        let reply = self.client.ask("GET", &url, &[JSON], "")?;
        if reply.status == 404 {
            return Ok(None);
        }
        if !reply.is_good() {
            return Err(reply.trouble());
        }
        let value = Cloud::json(&reply)?;
        let found = Cloud::found(&value)?;
        Ok(Cloud::note(&value).map(|note| (found, note)))
    }

    fn list_from(&mut self) -> Answer<Vec<Value>> {
        let url = self.url("?exclude=content")?;
        let reply = self.client.ask("GET", &url, &[JSON], "")?;
        match reply.status {
            404 | 405 => Err("The app Notes is not installed on this Nextcloud. Its administrator can add it".into()),
            _ if !reply.is_good() => Err(reply.trouble()),
            _ => match Cloud::json(&reply)? {
                Value::Array(list) => Ok(list),
                _ => Err("The answer of the server was not understood".into()),
            },
        }
    }
}

fn text_or_empty(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

impl Shelf for Cloud {
    fn list(&mut self) -> Answer<Listing> {
        let list = self.list_from()?;
        Ok(Listing { notes: list.iter().take(MOST).map(Cloud::found).collect::<Answer<_>>()?, whole: list.len() <= MOST })
    }

    fn read(&mut self, wanted: &[Found], take: &mut dyn FnMut(&Found, Note) -> Answer<()>) -> Answer<()> {
        for found in wanted {
            // One that was deleted a moment ago is missing the next time.
            if let Some((now, note)) = self.get(&found.there)? {
                take(&Found { name: found.name.clone(), ..now }, note)?;
            }
        }
        Ok(())
    }

    fn put(&mut self, _name: &str, old: Option<(&str, &str)>, note: &Note) -> Answer<Sent> {
        let mut body = json!({ "content": note.text, "modified": note.changed });
        let reply = match old {
            Some((id, mark)) => {
                let mark = format!("\"{mark}\"");
                let url = self.url(&format!("/{id}"))?;
                self.client.ask("PUT", &url, &[JSON, ("Content-Type", "application/json"), ("If-Match", &mark)], &body.to_string())?
            }
            None => {
                // The title is the name of the file there. The person can give it another one later.
                body["title"] = note.title.as_str().into();
                let url = self.url("")?;
                self.client.ask("POST", &url, &[JSON, ("Content-Type", "application/json")], &body.to_string())?
            }
        };
        match reply.status {
            404 if old.is_some() => Ok(Sent::Gone),
            412 => {
                let value = Cloud::json(&reply)?;
                let theirs = Cloud::note(&value).ok_or("The server could not read this note")?;
                let found = Cloud::found(&value)?;
                Ok(if theirs.text == note.text { Sent::Done { there: found.there, mark: found.mark } } else { Sent::Conflict(found, theirs) })
            }
            400 | 403 | 413 | 507 => Ok(Sent::Refused(reply.trouble())),
            _ if !reply.is_good() => Err(reply.trouble()),
            _ => {
                let found = Cloud::found(&Cloud::json(&reply)?)?;
                Ok(Sent::Done { there: found.there, mark: found.mark })
            }
        }
    }

    fn delete(&mut self, _name: &str, there: &str, mark: &str, _for_good: bool) -> Answer<Sent> {
        // The server does not compare the mark when something is deleted, so it is done here.
        let Some((found, theirs)) = self.get(there)? else { return Ok(Sent::Gone) };
        if found.mark != mark {
            return Ok(Sent::Conflict(found, theirs));
        }
        let url = self.url(&format!("/{there}"))?;
        let reply = self.client.ask("DELETE", &url, &[JSON], "")?;
        match reply.status {
            404 => Ok(Sent::Gone),
            400 | 403 => Ok(Sent::Refused(reply.trouble())),
            _ if reply.is_good() => Ok(Sent::Gone),
            _ => Err(reply.trouble()),
        }
    }
}

/* ---------- Which way ---------- */

/// The address of the Nextcloud behind a server for calendars: all before "/remote.php/".
fn cloud_of(place: &Place) -> Option<Url> {
    std::iter::once(&place.server).chain(&place.homes).find_map(|text| {
        let mut url = Url::parse(text).ok()?;
        let end = url.path.find("/remote.php/")?;
        url.path = format!("{}/", &url.path[..end]);
        Some(url)
    })
}

fn cloud(account: &Account) -> Option<Url> {
    [&account.calendar, &account.contacts].into_iter().flatten().find_map(cloud_of)
}

/// The ways that an account has. iPhones show no notes of the mail of iCloud, because Apple moved
/// those to a place of its own, and Outlook keeps its notes out of IMAP.
pub fn ways(account: &Account) -> Vec<&'static str> {
    let has_mail = account.mail.is_some() && !["apple", "microsoft"].contains(&account.kind.as_str());
    [("mail", has_mail), ("cloud", cloud(account).is_some())].into_iter().filter(|(_, can)| *can).map(|(way, _)| way).collect()
}

fn shelf(account: &Account, way: &str) -> Answer<Box<dyn Shelf>> {
    if !ways(account).contains(&way) {
        return Err("Notes cannot go through this account".into());
    }
    if way == "mail" {
        return Ok(Box::new(Letters::open(&account.for_mail().ok_or("Unknown account")?)?));
    }
    let base = cloud(account).ok_or("Unknown account")?;
    Ok(Box::new(Cloud { client: Client::new(super::service::pass(account)?), base }))
}

/// Whether notes can really go this way, before it is switched on. Nothing is written.
pub fn check(account: &Account, way: &str) -> Answer<()> {
    shelf(account, way)?.list().map(drop)
}

/* ---------- The book ---------- */

fn items(book: &mut Book) -> &mut serde_json::Map<String, Value> {
    book.items()
}

/// Makes the book of an account when it is switched on.
pub fn prepare(account: &str, way: &str) -> Answer<()> {
    let known = store::load(account, &name()).is_some_and(|book| book.0["way"] == way);
    if known {
        return Ok(());
    }
    // `born` says to the page that this is not the book that it knew before.
    store::keep(account, &name(), &Book(json!({ "what": WHAT, "url": "", "name": "Notes", "way": way, "born": random(), "whole": false, "items": {} })))
}

/// What the page gets: { account, address, way, book, whole, items }.
pub fn show(account: &Account) -> Option<Value> {
    let mut book = store::load(&account.id, &name())?;
    let list: Vec<Value> = items(&mut book).iter().filter(|(_, item)| item["change"] != "delete").map(|(name, item)| {
        json!({
            "uid": name, "there": item["there"], "mark": item["mark"], "title": item["title"], "text": item["text"],
            "changed": item["changed"], "made": item["made"], "more": item["more"], "conflict": item["conflict"],
        })
    }).collect();
    let address = if account.address.is_empty() { &account.id } else { &account.address };
    Some(json!({ "account": account.id, "address": address, "way": book.0["way"], "book": book.0["born"], "whole": book.0["whole"], "items": list }))
}

/// Keeps a change of the page until it is sent. `about` has the mark that the page saw.
pub fn put(account: &str, about: &Value) -> Answer<()> {
    let (own, body) = (text(about, "uid"), text(about, "text"));
    if !is_name(own) || body.len() > LONGEST || body.contains('\0') {
        return Err("This note cannot be sent".into());
    }
    store::change(account, &name(), |book| {
        check_mark(book, own, about)?;
        let items = items(book);
        let old = items.get(own).cloned().unwrap_or(json!({}));
        if old["more"] == true {
            return Err("This note contains something that would be lost".into());
        }
        let turn = old["turn"].as_u64().unwrap_or(0) + 1;
        let time = |key: &str| about[key].as_u64().filter(|time| *time < 1 << 40).unwrap_or_else(now);
        items.insert(own.to_owned(), json!({
            "there": old["there"], "mark": old["mark"], "title": letter::clean(text(about, "title"), 200), "text": body,
            "changed": time("changed"), "made": time("made"), "more": false, "change": "put", "turn": turn,
        }));
        Ok(())
    })
}

pub fn delete(account: &str, about: &Value) -> Answer<()> {
    let own = text(about, "uid");
    store::change(account, &name(), |book| {
        check_mark(book, own, about)?;
        let items = items(book);
        let Some(item) = items.get_mut(own) else { return Ok(()) };
        if item["there"].is_null() {
            // It was never sent, or it is on the way right now. Then settle() sees the new turn.
            item["text"] = "".into();
        }
        item["turn"] = (item["turn"].as_u64().unwrap_or(0) + 1).into();
        item["change"] = "delete".into();
        item["forGood"] = (about["forGood"] == true).into();
        Ok(())
    })
}

fn check_mark(book: &mut Book, own: &str, about: &Value) -> Answer<()> {
    let known = items(book).get(own).map_or(Value::Null, |item| item["mark"].clone());
    if known == about["mark"] { Ok(()) } else { Err(CHANGED.into()) }
}

/* ---------- Sending and bringing ---------- */

/// What there is to tell after an exchange.
#[derive(Default)]
pub struct Done {
    pub changed: bool,
    /// The titles of notes that were to be deleted here, and that somebody changed there.
    pub conflicts: Vec<String>,
    pub refused: Option<String>,
}

pub fn exchange(account: &Account) -> Answer<Done> {
    let id = &account.id;
    let way = account.notes.as_deref().ok_or("This account does not have that")?;
    prepare(id, way)?;
    let mut shelf = shelf(account, way)?;
    let mut done = Done::default();
    bring(shelf.as_mut(), id, &mut done)?;
    send(shelf.as_mut(), id, &mut done)?;
    Ok(done)
}

fn write(item: &mut Value, found: &Found, note: &Note) {
    *item = json!({
        "there": found.there, "mark": found.mark, "title": note.title, "text": note.text,
        "changed": note.changed, "made": note.made, "more": note.more, "turn": item["turn"],
    });
}

fn name_there(items: &serde_json::Map<String, Value>, found: &Found) -> Option<String> {
    match &found.name {
        Some(name) => items.contains_key(name).then(|| name.clone()),
        None => items.iter().find(|(_, item)| item["there"] == *found.there).map(|(name, _)| name.clone()),
    }
}

/// Takes away what is not on the server any more. Answers with what has to be read from there.
fn compare(items: &mut serde_json::Map<String, Value>, there: &Listing) -> Vec<Found> {
    let mut seen = HashSet::new();
    let mut wanted = Vec::new();
    for found in &there.notes {
        let own = name_there(items, found);
        let item = own.as_ref().map(|own| &items[own]);
        if item.is_none_or(|item| item["change"].is_null() && item["mark"] != *found.mark) {
            wanted.push(Found { name: own.clone().or_else(|| found.name.clone()), ..found.clone() });
        }
        seen.extend(own);
    }
    // What waits stays: a change counts more than somebody who deleted it.
    items.retain(|name, item| !there.whole || seen.contains(name) || item["change"].is_string());
    wanted
}

fn bring(shelf: &mut dyn Shelf, id: &str, done: &mut Done) -> Answer<()> {
    let there = shelf.list()?;
    let wanted = store::change(id, &name(), |book| {
        let items = items(book);
        let before = items.len();
        let wanted = compare(items, &there);
        done.changed |= items.len() != before;
        Ok(wanted)
    })?;
    let mut read = Vec::new();
    let keep = |read: &mut Vec<(Found, Note)>| {
        store::change(id, &name(), |book| {
            let items = items(book);
            for (found, note) in read.drain(..) {
                // A new note went out before, and only the answer was lost.
                let lost = items.iter().find(|(_, item)| found.name.is_none() && item["change"] == "put" && item["there"].is_null() && item["text"] == *note.text);
                let own = name_there(items, &found).or_else(|| lost.map(|(name, _)| name.clone())).or_else(|| found.name.clone()).unwrap_or_else(|| format!("there-{}", found.there));
                let item = items.entry(own).or_insert(json!({}));
                if item["change"].is_null() || item["there"].is_null() && item["text"] == *note.text && item["change"] == "put" {
                    write(item, &found, &note);
                }
            }
            Ok(())
        })
    };
    if !wanted.is_empty() {
        done.changed = true;
        shelf.read(&wanted, &mut |found, note| {
            read.push((found.clone(), note));
            if read.len() >= AT_ONCE { keep(&mut read) } else { Ok(()) }
        })?;
        keep(&mut read)?;
    }
    if store::load(id, &name()).is_some_and(|book| book.0["whole"] != true) {
        done.changed = true;
        store::change(id, &name(), |book| {
            book.0["whole"] = true.into();
            Ok(())
        })?;
    }
    Ok(())
}

fn send(shelf: &mut dyn Shelf, id: &str, done: &mut Done) -> Answer<()> {
    let mut book = store::load(id, &name()).ok_or("This no longer exists here")?;
    let waiting: Vec<(String, Value)> = items(&mut book).iter().filter(|(_, item)| item["change"].is_string()).map(|(name, item)| (name.clone(), item.clone())).collect();
    drop(book);
    for (own, item) in waiting {
        let is_put = item["change"] == "put";
        let old = item["there"].as_str().zip(item["mark"].as_str());
        let sent = if is_put {
            let time = |key: &str| item[key].as_u64().unwrap_or(0);
            let note = Note { title: text(&item, "title").to_owned(), text: text(&item, "text").to_owned(), changed: time("changed"), made: time("made"), more: false };
            match shelf.put(&own, old, &note)? {
                // Somebody deleted what was changed here. The change counts more.
                Sent::Gone => shelf.put(&own, None, &note)?,
                sent => sent,
            }
        } else {
            match old {
                Some((there, mark)) => shelf.delete(&own, there, mark, item["forGood"] == true)?,
                None => Sent::Gone,
            }
        };
        match &sent {
            Sent::Conflict(..) => {
                done.changed = true;
                // The page tells of the other ones when it keeps both.
                if !is_put {
                    done.conflicts.push(text(&item, "title").to_owned());
                }
            }
            Sent::Refused(reason) => done.refused = Some(reason.clone()),
            _ => done.changed = true,
        }
        store::change(id, &name(), |book| {
            settle(items(book), &own, &item, sent);
            Ok(())
        })?;
    }
    Ok(())
}

/// Writes down what came of sending a note. It can have been changed again since then.
fn settle(items: &mut serde_json::Map<String, Value>, own: &str, sent_item: &Value, sent: Sent) {
    let Some(item) = items.get_mut(own) else { return };
    let is_newer = item["turn"] != sent_item["turn"];
    match sent {
        Sent::Done { there, mark } => {
            item["there"] = there.into();
            item["mark"] = mark.into();
            item["refused"] = Value::Null;
            if !is_newer {
                item["change"] = Value::Null;
            }
        }
        Sent::Gone if is_newer && item["change"] == "put" => {
            item["there"] = Value::Null;
            item["mark"] = Value::Null;
        }
        Sent::Gone => drop(items.remove(own)),
        Sent::Refused(reason) => item["refused"] = reason.into(),
        Sent::Conflict(found, theirs) => {
            // Ours is still among the notes of the page, which makes a note of its own out of it.
            let is_put = sent_item["change"] == "put";
            write(item, &found, &theirs);
            item["conflict"] = is_put.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_note_cannot_carry_is_seen() {
        for text in ["![x](a.png)", "a [link](https://a.b)", "```\ncode", "> said", "| a | b |"] {
            assert!(has_more(text), "{text}");
        }
        assert!(!has_more("1 \\[a\\](b)"));
        assert!(!has_more("# Title\n\n- [x] one\n- two\n\n**bold** https://a.b\n"));
    }

    #[test]
    fn only_a_whole_list_takes_notes_away() {
        let found = |name: &str, mark: &str| Found { name: Some(name.into()), there: name.into(), mark: mark.into() };
        let book = json!({ "a": { "mark": "1" }, "b": { "mark": "1" }, "c": { "mark": "1", "change": "put" }, "d": { "mark": "1" } });
        let look = |whole| {
            let mut items = book.as_object().unwrap().clone();
            let wanted = compare(&mut items, &Listing { notes: vec![found("a", "1"), found("b", "2"), found("e", "1")], whole });
            (wanted.into_iter().filter_map(|found| found.name).collect::<Vec<_>>().join(""), items.keys().cloned().collect::<Vec<_>>().join(""))
        };
        assert_eq!(look(true), ("be".into(), "abc".into()));
        assert_eq!(look(false), ("be".into(), "abcd".into()));
    }

    #[test]
    fn a_cloud_is_found_behind_its_calendars() {
        let place = |server: &str, homes: &[&str]| Place { server: server.into(), homes: homes.iter().map(|home| (*home).to_owned()).collect() };
        let base = |place: Place| cloud_of(&place).map(|url| url.show());
        assert_eq!(base(place("https://a.org/", &["https://a.org/remote.php/dav/calendars/sam/"])), Some("https://a.org/".into()));
        assert_eq!(base(place("https://a.org/", &["https://a.org/cloud/remote.php/dav/calendars/sam/"])), Some("https://a.org/cloud/".into()));
        assert_eq!(base(place("https://caldav.fastmail.com/", &["https://caldav.fastmail.com/dav/"])), None);
    }

    #[test]
    fn only_notes_are_taken_from_the_folder() {
        assert!(head(b"Subject: A letter\r\nX-Universally-Unique-Identifier: A\r\n\r\n").is_none());
        let head = head(b"Subject: =?utf-8?B?2YXYsdit2KjYpw==?=\r\nDate: Wed, 23 Dec 2026 10:00:00 +0200\r\nX-Mail-Created-Date: Tue, 22 Dec 2026 10:00:00 +0200\r\nX-Uniform-Type-Identifier: com.apple.mail-note\r\nX-Universally-Unique-Identifier: 43433028-0184-4885\r\n\r\n").unwrap();
        assert_eq!((head.title.as_str(), head.name.as_str(), head.changed - head.made), ("مرحبا", "43433028-0184-4885", 86400));
        assert!(is_name("43433028-0184") && !is_name("") && !is_name("a\r\nb") && !is_name("a b"));
    }
}
