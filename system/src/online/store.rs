//! What was brought from the servers, one file for each calendar and each address book, and the
//! changes that wait until they can be sent. Nothing of it stays in the memory.

use super::dav::{Collection, Mark, What};
use crate::files::home;
use crate::run::Answer;
use ring::digest::{digest, SHA256};
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// One text, such as an event with a picture in it.
pub const LONGEST: usize = 4 << 20;
/// The files are changed by one at a time.
static ONE: Mutex<()> = Mutex::new(());

pub fn folder() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("uos-sync-{}", std::process::id()));
    }
    home().join(".local/share/universal-os/sync")
}

fn say(error: std::io::Error) -> String {
    format!("The change was not saved: {error}")
}

/// A name for a file or a new thing: it says nothing about what it stands for.
pub fn name_of(text: &str) -> String {
    digest(&SHA256, text.as_bytes()).as_ref()[..12].iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn write_private(path: &Path, text: &str) -> Answer<()> {
    let part = path.with_extension("new");
    let _ = fs::remove_file(&part);
    let write = || {
        let mut out = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&part)?;
        out.write_all(text.as_bytes())?;
        out.sync_all()?;
        fs::rename(&part, path)
    };
    write().map_err(say)
}

pub fn prepare(folder: &Path) -> Answer<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(say)
}

/// One calendar or address book:
/// { what, url, name, color, readOnly, invites, token, ctag, items: { place: { mark, text, change, turn, refused } } }.
/// `change` is "put" or "delete" while it waits, and `turn` counts the changes from here.
pub struct Book(pub Value);

impl Book {
    fn new(what: What, collection: &Collection) -> Book {
        let mut book = collection.show();
        book["what"] = what.name().into();
        book["items"] = json!({});
        Book(book)
    }

    pub fn items(&mut self) -> &mut Map<String, Value> {
        if !self.0["items"].is_object() {
            self.0["items"] = json!({});
        }
        self.0["items"].as_object_mut().expect("it was made above")
    }

    pub fn waiting(&self) -> usize {
        self.0["items"].as_object().map_or(0, |items| items.values().filter(|item| item["change"].is_string()).count())
    }
}

fn place(account: &str) -> PathBuf {
    folder().join(name_of(account))
}

fn is_name(name: &str) -> bool {
    name.len() == 24 && name.bytes().all(|letter| letter.is_ascii_hexdigit())
}

fn read(path: &Path) -> Option<Book> {
    let value: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    (value["url"].is_string() && value["what"].is_string()).then_some(Book(value))
}

/// The names of all books of an account.
pub fn names(account: &str) -> Vec<String> {
    let files = fs::read_dir(place(account)).into_iter().flatten().flatten();
    let mut names: Vec<String> = files.filter_map(|file| file.file_name().to_str()?.strip_suffix(".json").map(str::to_owned)).filter(|name| is_name(name)).collect();
    names.sort();
    names
}

pub fn load(account: &str, name: &str) -> Option<Book> {
    is_name(name).then(|| read(&place(account).join(format!("{name}.json")))).flatten()
}

/// Changes one book. Nobody else can write to it in between.
pub fn change<T>(account: &str, name: &str, work: impl FnOnce(&mut Book) -> Answer<T>) -> Answer<T> {
    let _one = ONE.lock().unwrap_or_else(|broken| broken.into_inner());
    let mut book = load(account, name).ok_or("This is not here any more")?;
    let result = work(&mut book)?;
    write_private(&place(account).join(format!("{name}.json")), &book.0.to_string())?;
    Ok(result)
}

/// Keeps what the server says about a collection. Answers with its name here.
pub fn know(account: &str, what: What, collection: &Collection) -> Answer<String> {
    let name = name_of(&format!("{} {}", what.name(), collection.url));
    let _one = ONE.lock().unwrap_or_else(|broken| broken.into_inner());
    prepare(&place(account))?;
    let old = load(account, &name);
    let mut book = old.unwrap_or_else(|| Book::new(what, collection));
    let before = book.0.to_string();
    for (key, value) in collection.show().as_object().into_iter().flatten() {
        book.0[key] = value.clone();
    }
    let after = book.0.to_string();
    let file = place(account).join(format!("{name}.json"));
    if after != before || !file.exists() {
        write_private(&file, &after)?;
    }
    Ok(name)
}

/// Writes a book that is made here and not by a server.
pub fn keep(account: &str, name: &str, book: &Book) -> Answer<()> {
    let _one = ONE.lock().unwrap_or_else(|broken| broken.into_inner());
    prepare(&place(account))?;
    write_private(&place(account).join(format!("{name}.json")), &book.0.to_string())
}

pub fn forget(account: &str, name: &str) {
    if is_name(name) {
        let _ = fs::remove_file(place(account).join(format!("{name}.json")));
    }
}

/// Takes away what came from an account, or only one kind of it.
pub fn forget_all(account: &str, what: Option<&str>) {
    let _one = ONE.lock().unwrap_or_else(|broken| broken.into_inner());
    for name in names(account) {
        if what.is_none_or(|what| load(account, &name).is_none_or(|book| book.0["what"] == what)) {
            forget(account, &name);
        }
    }
    let _ = fs::remove_dir(place(account));
}

/// Takes away what belongs to no account any more, as after a reset that kept the files. Changes
/// that were never sent stay: they go out when the same account is added again.
pub fn tidy(accounts: &[&str]) {
    let known: Vec<String> = accounts.iter().map(|account| name_of(account)).collect();
    for entry in fs::read_dir(folder()).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_name(&name) || known.contains(&name) {
            continue;
        }
        let files = fs::read_dir(entry.path()).into_iter().flatten().flatten();
        let waits = files.filter_map(|file| read(&file.path())).any(|book| book.waiting() > 0);
        if !waits {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/* ---------- Changes from here ---------- */

/// A text that belongs to one kind, so that no other file can be put on a server.
fn is_whole(what: &str, text: &str) -> bool {
    let start = if what == "calendar" { "BEGIN:VCALENDAR" } else { "BEGIN:VCARD" };
    text.len() <= LONGEST && !text.contains('\0') && text.get(..start.len()).is_some_and(|own| own.eq_ignore_ascii_case(start))
}

/// Keeps a change until it is sent. Without a `place` the thing is new. Answers with its place.
pub fn put(account: &str, name: &str, at: Option<&str>, uid: &str, text: &str) -> Answer<String> {
    change(account, name, |book| {
        let what = book.0["what"].as_str().unwrap_or_default().to_owned();
        if book.0["readOnly"] == true {
            return Err("This can only be read".into());
        }
        if !is_whole(&what, text) {
            return Err("This cannot be kept".into());
        }
        let end = if what == "calendar" { "ics" } else { "vcf" };
        let url = super::http::Url::parse(book.0["url"].as_str().unwrap_or_default())?;
        let items = book.items();
        let place = match at {
            Some(place) if items.contains_key(place) => place.to_owned(),
            Some(_) => return Err("This is not there any more".into()),
            None => format!("{}/{}.{end}", url.path.trim_end_matches('/'), name_of(&format!("{uid} {}", super::random()))),
        };
        let old = items.get(&place);
        let turn = old.and_then(|item| item["turn"].as_u64()).unwrap_or(0) + 1;
        let mark = old.map(|item| item["mark"].clone()).unwrap_or(Value::Null);
        items.insert(place.clone(), json!({ "mark": mark, "text": text, "change": "put", "turn": turn }));
        Ok(place)
    })
}

pub fn delete(account: &str, name: &str, at: &str) -> Answer<()> {
    change(account, name, |book| {
        if book.0["readOnly"] == true {
            return Err("This can only be read".into());
        }
        let items = book.items();
        let Some(item) = items.get_mut(at) else { return Ok(()) };
        if item["mark"].is_string() {
            item["change"] = "delete".into();
            item["turn"] = (item["turn"].as_u64().unwrap_or(0) + 1).into();
        } else {
            // The server never had it.
            items.remove(at);
        }
        Ok(())
    })
}

/* ---------- Changes from the server ---------- */

/// What has to be read, from everything that is on the server. What is not there any more goes,
/// but not what was changed here in the meantime: that is sent again as something new.
pub fn compare(book: &mut Book, there: &[Mark], gone: Option<&[String]>) -> Vec<String> {
    let known: std::collections::HashMap<&str, &str> = there.iter().map(|(place, mark)| (place.as_str(), mark.as_str())).collect();
    let is_gone = |place: &str| match gone {
        Some(gone) => gone.iter().any(|own| own == place) && !known.contains_key(place),
        None => !known.contains_key(place),
    };
    book.items().retain(|place, item| {
        if !item["mark"].is_string() || !is_gone(place) {
            return true;
        }
        if item["change"] == "put" {
            item["mark"] = Value::Null;
            return true;
        }
        false
    });
    let items = book.items();
    let is_new = |place: &str, mark: &str| items.get(place).is_none_or(|item| item["change"].is_null() && item["mark"] != mark);
    there.iter().filter(|(place, mark)| is_new(place, mark)).map(|(place, _)| place.clone()).collect()
}

/// Keeps what was read. What was changed here since then stays, and is compared when it is sent.
pub fn take(book: &mut Book, read: Vec<(String, String, String)>) {
    let what = book.0["what"].as_str().unwrap_or_default().to_owned();
    for (place, mark, text) in read {
        let is_free = book.items().get(&place).is_none_or(|item| item["change"].is_null());
        if is_free && is_whole(&what, text.trim_start()) {
            book.items().insert(place, json!({ "mark": mark, "text": text.trim_start() }));
        }
    }
}
