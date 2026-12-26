//! Calendars and contacts against a small server of its own, over real encrypted connections. Its
//! answers have the form of those of Nextcloud, Radicale, iCloud and Google, as they stand in their
//! documents and in RFC 4791, 6352, 6578 and 6764.

use super::accounts::{self, Account};
use super::http::REFUSED;
use super::service::Online;
use super::store;
use crate::mail::service::Service;
use crate::mail::tests::{encrypt, hear, listen, say, Talk};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufReader, Read};
use std::net::TcpStream;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/* ---------- The server ---------- */

const PASSWORD: &str = "app-word";

#[derive(Default)]
struct State {
    /// Path of a thing → its number of changes and its text.
    things: BTreeMap<String, (u32, String)>,
    /// Every change: the path of what was changed.
    log: Vec<String>,
    /// Without it the server knows no tokens, only a sign for the whole calendar.
    has_tokens: bool,
    /// The server changes what is written, and so gives no sign for it.
    changes_texts: bool,
    refuses: bool,
    asks: Vec<String>,
    /// The app Notes: number → its changes, its title and its text.
    notes: BTreeMap<u64, (u32, String, String)>,
    /// Requests with a password, before the server asked for one.
    in_the_open: Vec<String>,
}

type Shared = Arc<Mutex<State>>;

impl State {
    fn write(&mut self, path: &str, text: &str) {
        let count = self.things.get(path).map_or(1, |(count, _)| count + 1);
        self.things.insert(path.into(), (count, text.into()));
        self.log.push(path.into());
    }

    fn erase(&mut self, path: &str) {
        self.things.remove(path);
        self.log.push(path.into());
    }

    fn at(&self, path: &str) -> Option<String> {
        self.things.get(path).map(|(_, text)| text.clone())
    }

    fn count(&self, what: &str) -> usize {
        self.asks.iter().filter(|ask| ask.starts_with(what)).count()
    }
}

fn one(href: &str, props: &str) -> String {
    format!("<d:response><d:href>{href}</d:href><d:propstat><d:prop>{props}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat><d:propstat><d:prop><d:owner/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response>")
}

fn whole(inside: &str) -> String {
    format!("<?xml version=\"1.0\"?>\n<d:multistatus xmlns:d=\"DAV:\" xmlns:cal=\"urn:ietf:params:xml:ns:caldav\" xmlns:card=\"urn:ietf:params:xml:ns:carddav\" xmlns:cs=\"http://calendarserver.org/ns/\" xmlns:x1=\"http://apple.com/ns/ical/\">{inside}</d:multistatus>")
}

const CALENDAR: &str = "/dav/calendars/sam%40home/personal/";
const BOOK: &str = "/dav/addressbooks/sam%40home/people/";

fn serve(state: &Shared, stream: TcpStream) {
    let mut stream = BufReader::new(Box::new(encrypt(stream)) as Box<dyn Talk>);
    while let Some(first) = hear(&mut stream) {
        let mut headers = BTreeMap::new();
        while let Some(line) = hear(&mut stream).filter(|line| !line.is_empty()) {
            let (name, value) = line.split_once(": ").unwrap();
            headers.insert(name.to_lowercase(), value.to_owned());
        }
        let mut body = vec![0; headers.get("content-length").map_or(0, |size| size.parse().unwrap())];
        stream.read_exact(&mut body).unwrap();
        let body = String::from_utf8(body).unwrap();
        let mut words = first.split(' ');
        let (method, path) = (words.next().unwrap(), words.next().unwrap());
        let (status, more, text) = answer(&mut state.lock().unwrap(), method, path, &headers, &body);
        // Long answers come in pieces.
        let sent = if text.len() > 2000 {
            let (a, b) = text.split_at(1000);
            say(&mut stream, &format!("HTTP/1.1 {status}\r\n{more}Transfer-Encoding: chunked\r\n\r\n{:x}\r\n{a}\r\n{:X};x=y\r\n{b}\r\n0\r\n\r\n", a.len(), b.len()))
        } else {
            say(&mut stream, &format!("HTTP/1.1 {status}\r\n{more}Content-Length: {}\r\n\r\n{text}", text.len()))
        };
        if !sent {
            return;
        }
    }
}

fn answer(state: &mut State, method: &str, path: &str, headers: &BTreeMap<String, String>, body: &str) -> (&'static str, String, String) {
    state.asks.push(format!("{method} {path}"));
    let signed = headers.get("authorization").map(String::as_str);
    if path.starts_with("/.well-known/") {
        if signed.is_some() {
            state.in_the_open.push(path.into());
        }
        return ("301 Moved Permanently", "Location: /dav/\r\n".into(), String::new());
    }
    let right = format!("Basic {}", crate::mail::imap::base64(format!("sam@home:{PASSWORD}").as_bytes()));
    if signed != Some(right.as_str()) {
        return ("401 Unauthorized", "WWW-Authenticate: Basic realm=\"x\"\r\n".into(), String::new());
    }
    if let Some(rest) = path.strip_prefix("/index.php/apps/notes/api/v1/notes") {
        return notes(state, method, rest, headers, body);
    }
    let has = |word: &str| body.contains(word);
    let etag = |count: u32| format!("<d:getetag>\"{count}\"</d:getetag>");
    let token = format!("http://example.org/sync/{}", state.log.len());
    let many = "207 Multi-Status";
    match method {
        "PROPFIND" if path == "/dav/" => (many, String::new(), whole(&one("/dav/", "<d:current-user-principal><d:href>/dav/principals/sam%40home/</d:href></d:current-user-principal><d:resourcetype><d:collection/></d:resourcetype>"))),
        "PROPFIND" if path.starts_with("/dav/principals/") => {
            let home = if has("calendar-home-set") { "<cal:calendar-home-set><d:href>/dav/calendars/sam@home/</d:href></cal:calendar-home-set>" } else { "<card:addressbook-home-set><d:href>/dav/addressbooks/sam@home/</d:href></card:addressbook-home-set>" };
            (many, String::new(), whole(&one(path, home)))
        }
        "PROPFIND" if path == "/dav/calendars/sam@home/" || path == "/dav/addressbooks/sam@home/" => {
            let signs = if state.has_tokens { format!("<d:sync-token>{token}</d:sync-token>") } else { format!("<cs:getctag>{token}</cs:getctag>") };
            let parts = if path.contains("calendars") {
                one("/dav/calendars/sam@home/personal/", &format!("<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><d:displayname>Personal</d:displayname><x1:calendar-color>#0082C9FF</x1:calendar-color><cal:supported-calendar-component-set><cal:comp name=\"VEVENT\"/><cal:comp name=\"VTODO\"/></cal:supported-calendar-component-set>{signs}"))
                    + &one("/dav/calendars/sam@home/tasks/", "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><cal:supported-calendar-component-set><cal:comp name=\"VTODO\"/></cal:supported-calendar-component-set>")
                    + &one("/dav/calendars/sam@home/inbox/", "<d:resourcetype><d:collection/><cal:schedule-inbox/></d:resourcetype>")
                    + &one("/dav/calendars/sam@home/holidays/", "<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><d:displayname>Holidays</d:displayname><cs:getctag>1</cs:getctag><d:current-user-privilege-set><d:privilege><d:read/></d:privilege></d:current-user-privilege-set>")
            } else {
                one("/dav/addressbooks/sam@home/people/", &format!("<d:resourcetype><d:collection/><card:addressbook/></d:resourcetype><d:displayname>People</d:displayname>{signs}"))
            };
            (many, "DAV: 1, 3, calendar-access, calendar-auto-schedule\r\n".into(), whole(&(one(path, "<d:resourcetype><d:collection/></d:resourcetype>") + &parts)))
        }
        "PROPFIND" => {
            let list: String = state.things.iter().filter(|(own, _)| own.starts_with(path)).map(|(own, (count, _))| one(own, &format!("{}<d:resourcetype/>", etag(*count)))).collect();
            (many, String::new(), whole(&(one(path, "<d:getetag>\"all\"</d:getetag><d:resourcetype><d:collection/></d:resourcetype>") + &list)))
        }
        "REPORT" if has("sync-collection") => {
            let since = body.split_once("/sync/").and_then(|(_, rest)| rest.split('<').next()?.parse::<usize>().ok());
            // The last changes come one by one, as when there are too many for one answer.
            let Some(since) = since.filter(|since| *since <= state.log.len()) else { return ("403 Forbidden", String::new(), "<d:error xmlns:d=\"DAV:\"><d:valid-sync-token/></d:error>".into()) };
            let next = (since + 2).min(state.log.len());
            let mut changed: Vec<&String> = state.log[since..next].iter().filter(|own| own.starts_with(path)).collect();
            changed.sort();
            changed.dedup();
            let list: String = changed.iter().map(|own| match state.things.get(*own) {
                Some((count, _)) => one(own, &etag(*count)),
                None => format!("<d:response><d:href>{own}</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>"),
            }).collect();
            let more = if next < state.log.len() { format!("<d:response><d:href>{path}</d:href><d:status>HTTP/1.1 507 Insufficient Storage</d:status></d:response>") } else { String::new() };
            (many, String::new(), whole(&format!("{list}{more}<d:sync-token>http://example.org/sync/{next}</d:sync-token>")))
        }
        "REPORT" => {
            let data = if has("calendar-multiget") { "cal:calendar-data" } else { "card:address-data" };
            let list: String = state.things.iter().filter(|(own, _)| has(&format!("<d:href>{own}</d:href>"))).map(|(own, (count, text))| {
                one(own, &format!("{}<{data}>{}</{data}>", etag(*count), super::xml::escape(text).replace('\r', "&#13;")))
            }).collect();
            (many, String::new(), whole(&list))
        }
        "PUT" | "DELETE" if state.refuses => ("403 Forbidden", String::new(), String::new()),
        "PUT" => {
            let known = state.things.get(path).map(|(count, _)| format!("\"{count}\""));
            if headers.get("if-none-match").is_some() && known.is_some() || headers.get("if-match").is_some() && headers.get("if-match") != known.as_ref() {
                return ("412 Precondition Failed", String::new(), String::new());
            }
            if state.changes_texts {
                state.write(path, &body.replace("END:VEVENT", "X-SERVER:1\r\nEND:VEVENT"));
                return ("201 Created", String::new(), String::new());
            }
            state.write(path, body);
            let count = state.things[path].0;
            ("201 Created", format!("ETag: \"{count}\"\r\n"), String::new())
        }
        "DELETE" => match state.things.get(path).map(|(count, _)| format!("\"{count}\"")) {
            None => ("404 Not Found", String::new(), String::new()),
            known if headers.get("if-match") != known.as_ref() => ("412 Precondition Failed", String::new(), String::new()),
            _ => {
                state.erase(path);
                ("204 No Content", String::new(), String::new())
            }
        },
        _ => ("405 Method Not Allowed", String::new(), String::new()),
    }
}

/// As docs/api/v1.md of the app Notes describes it.
fn notes(state: &mut State, method: &str, rest: &str, headers: &BTreeMap<String, String>, body: &str) -> (&'static str, String, String) {
    let show = |id: u64, (count, title, content): &(u32, String, String)| json!({ "id": id, "etag": format!("e{count}"), "readonly": title == "Fixed", "content": content, "title": title, "category": "", "favorite": false, "modified": 1_798_000_000 + count });
    let told: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let id: Option<u64> = rest.strip_prefix('/').map(|id| id.parse().unwrap());
    let known = id.and_then(|id| state.notes.get(&id).cloned());
    match (method, id) {
        ("GET", None) => {
            let list: Vec<Value> = state.notes.iter().map(|(id, note)| {
                let mut one = show(*id, note);
                one.as_object_mut().unwrap().remove("content");
                one
            }).collect();
            ("200 OK", String::new(), Value::from(list).to_string())
        }
        ("POST", None) if state.refuses => ("507 Insufficient Storage", String::new(), "{}".into()),
        ("POST", None) => {
            let id = state.notes.keys().last().map_or(1, |last| last + 1);
            let note = (1, told["title"].as_str().unwrap().to_owned(), told["content"].as_str().unwrap().to_owned());
            state.notes.insert(id, note.clone());
            ("200 OK", String::new(), show(id, &note).to_string())
        }
        (_, Some(id)) if known.is_none() => ("404 Not Found", String::new(), format!("{{\"errorType\":\"No {id}\"}}")),
        ("GET", Some(id)) => ("200 OK", String::new(), show(id, &known.unwrap()).to_string()),
        ("PUT", Some(id)) => {
            let mut note = known.unwrap();
            if headers.get("if-match").is_some_and(|mark| *mark != format!("\"e{}\"", note.0)) {
                return ("412 Precondition Failed", String::new(), show(id, &note).to_string());
            }
            note.0 += 1;
            note.2 = told["content"].as_str().unwrap().to_owned();
            state.notes.insert(id, note.clone());
            ("200 OK", String::new(), show(id, &note).to_string())
        }
        ("DELETE", Some(id)) => {
            state.notes.remove(&id);
            ("200 OK", String::new(), "[]".into())
        }
        _ => ("405 Method Not Allowed", String::new(), String::new()),
    }
}

/* ---------- The lab ---------- */

struct Lab {
    state: Shared,
    online: Arc<Online>,
    news: Receiver<Value>,
    port: u16,
    _mail: Arc<Service>,
    _alone: MutexGuard<'static, ()>,
}

fn event(uid: &str, title: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:20261226T100000Z\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
}

fn lab(has_tokens: bool) -> Lab {
    static ALONE: Mutex<()> = Mutex::new(());
    let alone = ALONE.lock().unwrap_or_else(|broken| broken.into_inner());
    let _ = std::fs::remove_dir_all(accounts::folder());
    let _ = std::fs::remove_dir_all(store::folder());
    let state = Shared::new(Mutex::new(State { has_tokens, ..State::default() }));
    for number in 0..60 {
        state.lock().unwrap().write(&format!("{CALENDAR}{number}.ics"), &event(&number.to_string(), &format!("Event {number}")));
    }
    state.lock().unwrap().write(&format!("{BOOK}ada.vcf"), "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:ada\r\nFN:Ada\r\nEND:VCARD\r\n");
    let shared = Arc::clone(&state);
    let port = listen(move |stream| serve(&shared, stream));
    let (sender, news) = channel();
    let sender = Mutex::new(sender);
    let online = Online::start(Vec::new(), Arc::new(move |event| drop(sender.lock().unwrap().send(event))));
    let mail = Service::start(Vec::new(), Arc::new(|_| {}));
    online.join(&mail);
    Lab { state, online, news, port, _mail: mail, _alone: alone }
}

impl Drop for Lab {
    /// Otherwise it goes on in the folders of the next one.
    fn drop(&mut self) {
        self.online.stop();
    }
}

const ID: &str = "sam@home on localhost";

impl Lab {
    fn account(&self, password: &str) -> Value {
        let server = format!("https://localhost:{}", self.port);
        json!({ "kind": "nextcloud", "name": "Sam", "user": "sam@home", "password": password, "calendar": server, "contacts": server })
    }

    fn ask(&self, name: &str, mut about: Value) -> Result<Value, String> {
        about["account"] = ID.into();
        self.online.answer(name, &about)
    }

    fn sync(&self) {
        self.ask("online.sync", json!({})).unwrap();
    }

    fn start(&self) -> String {
        self.online.answer("online.add", &self.account(PASSWORD)).unwrap();
        self.sync();
        self.books("calendar").iter().find(|book| book["name"] == "Personal").unwrap()["book"].as_str().unwrap().to_owned()
    }

    fn books(&self, what: &str) -> Vec<Value> {
        self.online.answer("online.books", &json!({ "what": what })).unwrap().as_array().unwrap().clone()
    }

    fn texts(&self) -> Vec<String> {
        let books = self.books("calendar");
        books.iter().find(|book| book["name"] == "Personal").unwrap()["items"].as_array().unwrap().iter().map(|item| item["text"].as_str().unwrap().to_owned()).collect()
    }

    fn there(&self, path: &str) -> Option<String> {
        self.state.lock().unwrap().at(&format!("{CALENDAR}{path}"))
    }

    fn told(&self, key: &str) -> Vec<Value> {
        std::thread::sleep(Duration::from_millis(50));
        self.news.try_iter().filter_map(|news| news["online"].get(key).is_some().then(|| news["online"].clone())).collect()
    }
}

/* ---------- The tests ---------- */

#[test]
fn an_account_is_found_and_brought() {
    let lab = lab(true);
    let error = lab.online.answer("online.add", &lab.account("wrong")).unwrap_err();
    assert!(error.starts_with(REFUSED) && lab.online.is_empty(), "{error}");
    let done = lab.online.answer("online.add", &lab.account(PASSWORD)).unwrap();
    assert_eq!(done, json!({ "id": ID, "works": ["calendar", "contacts"], "problems": {} }));
    assert!(lab.state.lock().unwrap().in_the_open.is_empty(), "the password waits until the server asks");
    lab.sync();

    let books = lab.books("calendar");
    assert_eq!(books.len(), 2, "no tasks and no inbox");
    let own = books.iter().find(|book| book["name"] == "Personal").unwrap();
    assert_eq!((&own["color"], &own["readOnly"], &own["invites"], own["items"].as_array().unwrap().len()), (&json!("#0082c9"), &json!(false), &json!(true), 60));
    let other = books.iter().find(|book| book["name"] == "Holidays").unwrap();
    assert_eq!(other["readOnly"], true);
    assert!(lab.ask("online.put", json!({ "book": other["book"], "uid": "x", "text": event("x", "X") })).is_err());
    assert!(lab.books("contacts")[0]["items"][0]["text"].as_str().unwrap().contains("FN:Ada\r\n"));

    // The next time, nothing is read again.
    std::thread::sleep(Duration::from_millis(300));
    lab.sync();
    let before = lab.state.lock().unwrap().asks.len();
    lab.sync();
    let state = lab.state.lock().unwrap();
    assert_eq!(state.asks.len() - before, 2, "{:?}", &state.asks[before..]);
    drop(state);

    let file = accounts::folder().join("accounts.json");
    let mode = std::os::unix::fs::PermissionsExt::mode(&file.metadata().unwrap().permissions());
    assert_eq!(mode & 0o777, 0o600);
    assert!(!lab.online.answer("online.accounts", &json!({})).unwrap().to_string().contains(PASSWORD));
    assert!(accounts::load()[0].for_mail().is_none());
    lab.ask("online.remove", json!({})).unwrap();
    assert!(!file.exists() && lab.online.is_empty() && store::names(ID).is_empty());
}

fn changes_go_both_ways(has_tokens: bool) {
    let lab = lab(has_tokens);
    let book = lab.start();
    {
        let mut state = lab.state.lock().unwrap();
        state.write(&format!("{CALENDAR}7.ics"), &event("7", "Moved"));
        for gone in ["8.ics", "9.ics", "10.ics"] {
            state.erase(&format!("{CALENDAR}{gone}"));
        }
        state.write(&format!("{CALENDAR}new.ics"), &event("new", "From there"));
        state.asks.clear();
    }
    lab.sync();
    let texts = lab.texts();
    assert_eq!(texts.len(), 58);
    assert!(texts.iter().any(|text| text.contains("Moved")) && texts.iter().any(|text| text.contains("From there")));
    let state = lab.state.lock().unwrap();
    let all = state.asks.iter().filter(|ask| ask.starts_with("PROPFIND") && ask.ends_with("/personal/")).count();
    assert_eq!(all, usize::from(!has_tokens), "with tokens only the changes are asked for");
    drop(state);

    let place = lab.ask("online.put", json!({ "book": book, "uid": "mine", "text": event("mine", "From here") })).unwrap()["place"].as_str().unwrap().to_owned();
    lab.ask("online.put", json!({ "book": book, "place": format!("{CALENDAR}7.ics"), "uid": "7", "text": event("7", "Changed here") })).unwrap();
    lab.ask("online.delete", json!({ "book": book, "place": format!("{CALENDAR}11.ics") })).unwrap();
    assert_eq!(lab.texts().len(), 58, "it is all here before it was sent");
    lab.sync();
    assert!(lab.state.lock().unwrap().at(&place).unwrap().contains("From here"));
    assert!(lab.there("7.ics").unwrap().contains("Changed here") && lab.there("11.ics").is_none());
    assert_eq!(lab.texts().len(), 58);
    assert_eq!(lab.online.answer("online.accounts", &json!({})).unwrap()[0]["waiting"], 0);
    lab.sync();
    assert_eq!(lab.texts().len(), 58);
}

#[test]
fn changes_go_both_ways_with_tokens() {
    changes_go_both_ways(true);
}

#[test]
fn changes_go_both_ways_without_tokens() {
    changes_go_both_ways(false);
}

#[test]
fn both_stay_when_two_changed_the_same() {
    let lab = lab(true);
    let book = lab.start();
    let place = |name: &str| format!("{CALENDAR}{name}.ics");
    let put = |name: &str, title: &str| lab.ask("online.put", json!({ "book": book, "place": place(name), "uid": name, "text": event(name, title) })).unwrap();
    {
        let mut state = lab.state.lock().unwrap();
        state.write(&place("1"), &event("1", "Theirs"));
        state.write(&place("2"), &event("2", "Theirs too"));
        state.erase(&place("3"));
        state.write(&place("4"), &event("4", "The same"));
    }
    put("1", "Ours");
    lab.ask("online.delete", json!({ "book": book, "place": place("2") })).unwrap();
    put("3", "Changed, not deleted");
    put("4", "The same");
    lab.sync();
    lab.sync();
    let texts = lab.texts();
    let with = |title: &str| texts.iter().filter(|text| text.contains(title)).count();
    assert_eq!((with("SUMMARY:Theirs\r"), with("SUMMARY:Ours"), with("Theirs too"), with("not deleted"), with("The same")), (1, 1, 1, 1, 1));
    let state = lab.state.lock().unwrap();
    assert!(state.at(&place("1")).unwrap().contains("Theirs") && state.at(&place("3")).unwrap().contains("not deleted"));
    let copy = state.things.values().find(|(_, text)| text.contains("Ours")).unwrap();
    assert!(copy.1.contains("@universal-os"), "it has a name of its own");
    drop(state);
    assert_eq!(lab.told("conflict").len(), 2);
}

#[test]
fn a_lost_token_brings_everything_again() {
    let lab = lab(true);
    lab.start();
    {
        let mut state = lab.state.lock().unwrap();
        state.log.truncate(5);
        state.things.remove(&format!("{CALENDAR}20.ics"));
        state.write(&format!("{CALENDAR}21.ics"), &event("21", "Later"));
    }
    lab.sync();
    let texts = lab.texts();
    assert!(texts.len() == 59 && texts.iter().any(|text| text.contains("Later")));
}

#[test]
fn what_the_server_makes_of_it_is_read_again() {
    let lab = lab(true);
    let book = lab.start();
    lab.state.lock().unwrap().changes_texts = true;
    lab.ask("online.put", json!({ "book": book, "uid": "mine", "text": event("mine", "Mine") })).unwrap();
    lab.sync();
    assert!(lab.texts().iter().any(|text| text.contains("Mine") && text.contains("X-SERVER:1")));
    let count = lab.state.lock().unwrap().count("PUT");
    lab.sync();
    assert_eq!((count, lab.state.lock().unwrap().count("PUT")), (1, 1));
}

#[test]
fn nothing_that_waits_is_thrown_away() {
    let lab = lab(false);
    let book = lab.start();
    lab.state.lock().unwrap().refuses = true;
    lab.ask("online.put", json!({ "book": book, "uid": "mine", "text": event("mine", "Mine") })).unwrap();
    lab.sync();
    let shown = lab.online.answer("online.accounts", &json!({})).unwrap();
    assert_eq!(shown[0]["waiting"], 1);
    assert!(shown[0]["problem"].as_str().unwrap().contains("Personal"));
    assert!(lab.texts().iter().any(|text| text.contains("Mine")));
    for (name, about) in [("online.remove", json!({})), ("online.use", json!({ "what": "calendar", "on": false }))] {
        assert_eq!(lab.ask(name, about).unwrap_err(), "unsent");
    }
    lab.state.lock().unwrap().refuses = false;
    lab.ask("online.use", json!({ "what": "calendar", "on": false })).unwrap();
    assert!(lab.state.lock().unwrap().things.values().any(|(_, text)| text.contains("Mine")));
    assert!(lab.books("calendar").is_empty() && lab.books("contacts").len() == 1);
    lab.ask("online.use", json!({ "what": "calendar", "on": true })).unwrap();
    lab.sync();
    assert_eq!(lab.texts().len(), 61);
}

#[test]
fn a_new_password_is_asked_for_once() {
    let lab = lab(true);
    lab.start();
    let mut list = accounts::load();
    let mut old: Value = serde_json::from_str(&std::fs::read_to_string(accounts::folder().join("accounts.json")).unwrap()).unwrap();
    old[0]["password"] = "ended".into();
    list[0] = Account::read(&old[0]).unwrap();
    let other = store::folder().join(store::name_of("nobody"));
    std::fs::create_dir_all(&other).unwrap();
    let online = Online::start(list, Arc::new(|_| {}));
    assert!(!other.exists(), "what belongs to nobody goes");
    online.answer("online.sync", &json!({ "automatic": true })).unwrap();
    assert!(online.answer("online.accounts", &json!({})).unwrap()[0]["problem"].as_str().unwrap().starts_with(REFUSED));
    let before = lab.state.lock().unwrap().asks.len();
    online.answer("online.sync", &json!({ "automatic": true })).unwrap();
    assert_eq!(lab.state.lock().unwrap().asks.len(), before, "asking again would lock the account");
    assert_eq!(store::names(ID).len(), 3, "what is here stays");
    online.stop();
}

/* ---------- Notes ---------- */

const MAIL: &str = "sam@example.com";

/// An account with mail and one with a cloud, and the notes that go through one of them.
struct Pages {
    lab: Lab,
    online: Arc<Online>,
    news: Receiver<Value>,
    letters: crate::mail::tests::Shared,
}

fn pages() -> Pages {
    let lab = lab(true);
    let (letters, port) = crate::mail::tests::empty_server();
    let server = json!({ "host": "localhost", "port": port, "starttls": false, "user": "sam" });
    let cloud = format!("https://localhost:{}/remote.php/dav/", lab.port);
    let list = [
        json!({ "id": MAIL, "kind": "other", "name": "Sam", "address": MAIL, "password": crate::mail::tests::PASSWORD, "imap": server, "smtp": server, "uses": [] }),
        json!({ "id": ID, "kind": "nextcloud", "name": "Sam", "user": "sam@home", "password": PASSWORD, "calendar": { "server": cloud, "homes": [] }, "uses": [] }),
    ];
    let list: Vec<Account> = list.iter().map(|one| Account::read(one).unwrap()).collect();
    accounts::save(&list).unwrap();
    let (sender, news) = channel();
    let sender = Mutex::new(sender);
    let online = Online::start(list, Arc::new(move |event| drop(sender.lock().unwrap().send(event))));
    Pages { lab, online, news, letters }
}

impl Drop for Pages {
    fn drop(&mut self) {
        self.online.stop();
    }
}

impl Pages {
    fn ask(&self, name: &str, id: &str, mut about: Value) -> Result<Value, String> {
        about["account"] = id.into();
        self.online.answer(name, &about)
    }

    fn sync(&self, id: &str) {
        self.ask("online.sync", id, json!({})).unwrap();
        let shown = self.online.answer("online.accounts", &json!({})).unwrap();
        let own = shown.as_array().unwrap().iter().find(|one| one["id"] == id).unwrap();
        assert_eq!(own["problem"], Value::Null);
    }

    fn start(&self, id: &str, way: &str) {
        self.ask("online.use-notes", id, json!({ "way": way })).unwrap();
        self.sync(id);
        assert_eq!(self.shown()["whole"], true);
    }

    fn shown(&self) -> Value {
        self.online.answer("online.notes", &json!({})).unwrap()
    }

    fn find(&self, words: &str) -> Option<Value> {
        let shown = self.shown();
        let found: Vec<&Value> = shown["items"].as_array().unwrap().iter().filter(|item| item["text"].as_str().unwrap().contains(words)).collect();
        assert!(found.len() < 2, "{found:?}");
        found.first().map(|item| (*item).clone())
    }

    fn count(&self) -> usize {
        self.shown()["items"].as_array().unwrap().len()
    }

    /// Writes a note as the page does: with the mark that it saw.
    fn write(&self, id: &str, uid: &str, text: &str) -> Result<Value, String> {
        let shown = self.shown();
        let mark = shown["items"].as_array().unwrap().iter().find(|item| item["uid"] == uid).map_or(Value::Null, |item| item["mark"].clone());
        self.ask("online.put-note", id, json!({ "uid": uid, "mark": mark, "title": "Plan", "text": text, "changed": 1_798_000_000, "made": 1_797_000_000 }))
    }

    fn conflicts(&self) -> usize {
        std::thread::sleep(Duration::from_millis(50));
        self.news.try_iter().filter(|news| news["online"]["conflict"] == "notes").count()
    }
}

/// A note as an iPhone leaves it in the folder.
fn apple(uid: &str, kind: &str, text: &str) -> String {
    format!("From: Sam <{MAIL}>\r\nX-Uniform-Type-Identifier: com.apple.mail-note\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Transfer-Encoding: 8bit\r\nMime-Version: 1.0 (Mac OS X Notes 4.11)\r\nDate: Wed, 23 Dec 2026 10:00:00 +0200\r\nX-Mail-Created-Date: Tue, 22 Dec 2026 10:00:00 +0200\r\nSubject: Note\r\nX-Universally-Unique-Identifier: {uid}\r\nMessage-Id: <{uid}@example.com>\r\n\r\n{text}")
}

#[test]
fn notes_go_through_the_folder_of_a_mail_account() {
    let pages = pages();
    assert_eq!(pages.shown(), Value::Null, "nothing goes anywhere before it is switched on");
    pages.start(MAIL, "mail");
    assert!(pages.letters.lock().unwrap().messages("Notes").is_empty());

    pages.write(MAIL, "A-1", "Plan<div>one مرحبا</div>").unwrap();
    pages.sync(MAIL);
    let kept = pages.letters.lock().unwrap().messages("Notes");
    assert_eq!(kept.len(), 1);
    for line in ["X-Uniform-Type-Identifier: com.apple.mail-note\r\n", "X-Universally-Unique-Identifier: A-1\r\n", "Subject: Plan\r\n", "Content-Type: text/html"] {
        assert!(kept[0].contains(line), "{line} is missing in {}", kept[0]);
    }

    // The phone writes a new message and takes the old one away.
    {
        let mut letters = pages.letters.lock().unwrap();
        letters.take("Notes", "A-1");
        letters.leave("Notes", &apple("A-1", "text/html", "Plan<div>two</div>"));
        letters.leave("Notes", &apple("B-1", "text/plain", "Milk & <eggs>\r\n\r\nBread"));
        letters.leave("Notes", "From: x@example.org\r\nSubject: Only a letter\r\n\r\nHello");
    }
    let old = pages.find("one").unwrap()["mark"].clone();
    pages.sync(MAIL);
    assert_eq!((pages.count(), pages.find("one")), (2, None));
    assert_eq!(pages.find("two").unwrap()["uid"], "A-1");
    let milk = pages.find("Milk").unwrap();
    assert_eq!((&milk["text"], &milk["more"]), (&json!("<div>Milk &amp; &lt;eggs&gt;</div><div><br></div><div>Bread</div>"), &json!(false)));
    assert_eq!(milk["changed"].as_u64().unwrap() - milk["made"].as_u64().unwrap(), 86400);
    let late = pages.ask("online.put-note", MAIL, json!({ "uid": "A-1", "mark": old, "title": "Plan", "text": "late" }));
    assert_eq!(late.unwrap_err(), super::notes::CHANGED);

    pages.write(MAIL, "A-1", "Plan<div>three</div>").unwrap();
    pages.sync(MAIL);
    let kept = pages.letters.lock().unwrap().messages("Notes");
    assert_eq!((kept.len(), kept.iter().filter(|one| one.contains(": A-1")).count()), (3, 1), "the old one goes");
    assert!(kept.iter().any(|one| one.contains("three")));

    // Deleting, from there and from here.
    pages.letters.lock().unwrap().take("Notes", "B-1");
    let mark = pages.find("three").unwrap()["mark"].clone();
    pages.ask("online.delete-note", MAIL, json!({ "uid": "A-1", "mark": mark })).unwrap();
    pages.sync(MAIL);
    assert_eq!((pages.count(), pages.letters.lock().unwrap().messages("Notes").len()), (0, 1), "a letter that is no note stays");
    assert!(pages.letters.lock().unwrap().messages("Bin")[0].contains("three"), "it can still be found in the trash");

    // A note that was locked here leaves no copy there.
    pages.write(MAIL, "L", "Plan<div>private</div>").unwrap();
    pages.sync(MAIL);
    let mark = pages.find("private").unwrap()["mark"].clone();
    pages.ask("online.delete-note", MAIL, json!({ "uid": "L", "mark": mark, "forGood": true })).unwrap();
    pages.sync(MAIL);
    let mut letters = pages.letters.lock().unwrap();
    assert!(!letters.messages("Bin").concat().contains("private") && !letters.messages("Notes").concat().contains("private"));
    drop(letters);
    assert_eq!(pages.conflicts(), 0);
}

#[test]
fn both_notes_stay_when_two_changed_the_same() {
    let pages = pages();
    pages.start(MAIL, "mail");
    for uid in ["A", "B", "C"] {
        pages.write(MAIL, uid, &format!("first {uid}")).unwrap();
    }
    pages.sync(MAIL);
    {
        let mut letters = pages.letters.lock().unwrap();
        for uid in ["A", "B", "C"] {
            letters.take("Notes", &format!("Identifier: {uid}\r\n"));
        }
        letters.leave("Notes", &apple("A", "text/html", "theirs A"));
        letters.leave("Notes", &apple("B", "text/html", "theirs B"));
    }
    pages.write(MAIL, "A", "ours A").unwrap();
    let mark = pages.find("first B").unwrap()["mark"].clone();
    pages.ask("online.delete-note", MAIL, json!({ "uid": "B", "mark": mark })).unwrap();
    pages.write(MAIL, "C", "ours C").unwrap();
    pages.sync(MAIL);
    pages.sync(MAIL);
    let theirs = pages.find("theirs A").unwrap();
    assert_eq!((&theirs["uid"], &theirs["conflict"]), (&json!("A"), &json!(true)));
    // The page has the other text, and makes a note of its own out of it.
    pages.write(MAIL, "A-2", "ours A").unwrap();
    pages.sync(MAIL);
    assert!(pages.find("theirs B").is_some(), "what was changed there is not deleted from here");
    assert_eq!(pages.find("ours C").unwrap()["uid"], "C", "what was changed here is not deleted from there");
    let kept = pages.letters.lock().unwrap().messages("Notes");
    assert_eq!(kept.len(), 4);
    assert_eq!(pages.conflicts(), 1);

    // Two phones that wrote at the same time leave two messages with one name.
    pages.letters.lock().unwrap().leave("Notes", &apple("D", "text/html", "phone D"));
    pages.letters.lock().unwrap().leave("Notes", &apple("D", "text/html", "tablet D"));
    pages.sync(MAIL);
    assert!(pages.find("phone D").is_some() && pages.find("tablet D").is_some());
}

#[test]
fn a_note_with_a_picture_is_never_written_over() {
    let pages = pages();
    pages.start(MAIL, "mail");
    pages.letters.lock().unwrap().leave("Notes", &apple("P", "text/html", "Cat<object type=\"application/x-apple-msg-attachment\" data=\"cid:1\"></object>"));
    pages.sync(MAIL);
    assert_eq!(pages.find("Cat").unwrap()["more"], true);
    assert!(pages.write(MAIL, "P", "Dog").is_err());
    pages.sync(MAIL);
    assert!(pages.letters.lock().unwrap().messages("Notes")[0].contains("<object"));
}

#[test]
fn notes_go_through_a_cloud() {
    let pages = pages();
    pages.lab.state.lock().unwrap().notes.insert(4, (1, "Fixed".into(), "Only to read".into()));
    pages.start(ID, "cloud");
    assert_eq!(pages.find("Only to read").unwrap()["more"], true);
    pages.write(ID, "A-1", "Plan\n\n- [ ] one\n").unwrap();
    pages.sync(ID);
    let item = pages.find("Plan").unwrap();
    assert_eq!((&item["uid"], &item["there"], &item["mark"]), (&json!("A-1"), &json!("5"), &json!("e1")));
    assert_eq!(pages.lab.state.lock().unwrap().notes[&5].1, "Plan");

    // From there, and from here on top of it.
    pages.lab.state.lock().unwrap().notes.insert(5, (2, "Plan".into(), "Plan\n\n- [x] one\n".into()));
    pages.lab.state.lock().unwrap().notes.insert(6, (1, "Tea".into(), "Tea".into()));
    pages.sync(ID);
    assert_eq!((pages.find("[x] one").unwrap()["uid"].clone(), pages.count()), (json!("A-1"), 3));
    pages.write(ID, "A-1", "Plan\n\n- [x] one\n- [ ] two\n").unwrap();
    pages.sync(ID);
    assert!(pages.lab.state.lock().unwrap().notes[&5].2.contains("two"));

    // Changed on both sides.
    pages.lab.state.lock().unwrap().notes.insert(5, (9, "Plan".into(), "theirs".into()));
    pages.write(ID, "A-1", "ours").unwrap();
    // The page could not know of the change, because nothing was brought yet.
    pages.sync(ID);
    assert_eq!((&pages.find("theirs").unwrap()["uid"], &pages.find("theirs").unwrap()["conflict"]), (&json!("A-1"), &json!(true)));
    pages.write(ID, "A-2", "ours").unwrap();
    pages.sync(ID);
    let texts: Vec<String> = pages.lab.state.lock().unwrap().notes.values().map(|note| note.2.clone()).collect();
    assert_eq!(texts, ["Only to read", "theirs", "Tea", "ours"]);
    assert_eq!(pages.conflicts(), 0);

    // Deleting. One that was changed there meanwhile comes back.
    let gone = |words: &str| {
        let item = pages.find(words).unwrap();
        pages.ask("online.delete-note", ID, json!({ "uid": item["uid"], "mark": item["mark"] })).unwrap();
    };
    gone("ours");
    gone("Tea");
    pages.lab.state.lock().unwrap().notes.insert(6, (2, "Tea".into(), "Tea and cake".into()));
    pages.sync(ID);
    assert!(pages.find("ours").is_none() && pages.find("Tea and cake").is_some());
    assert_eq!(pages.lab.state.lock().unwrap().notes.len(), 3);
    assert_eq!(pages.conflicts(), 1);
}

#[test]
fn a_note_is_not_sent_twice_when_an_answer_was_lost() {
    let pages = pages();
    pages.start(ID, "cloud");
    pages.lab.state.lock().unwrap().refuses = true;
    pages.write(ID, "A-1", "Mine").unwrap();
    pages.ask("online.sync", ID, json!({})).unwrap();
    assert!(pages.find("Mine").is_some());
    assert_eq!(pages.ask("online.use-notes", "", json!({})).unwrap_err(), "unsent");
    {
        let mut state = pages.lab.state.lock().unwrap();
        state.refuses = false;
        // It arrived, and this computer never heard of it.
        state.notes.insert(1, (1, "Mine".into(), "Mine".into()));
    }
    pages.sync(ID);
    assert_eq!(pages.lab.state.lock().unwrap().notes.len(), 1);
    assert_eq!(pages.find("Mine").unwrap()["uid"], "A-1");
}

#[test]
fn notes_go_through_one_account_only() {
    let pages = pages();
    let ways = |id: &str| pages.online.answer("online.accounts", &json!({})).unwrap().as_array().unwrap().iter().find(|one| one["id"] == id).unwrap()["ways"].clone();
    assert_eq!((ways(MAIL), ways(ID)), (json!(["mail"]), json!(["cloud"])));
    assert!(pages.ask("online.use-notes", MAIL, json!({ "way": "cloud" })).is_err());
    assert!(pages.ask("online.use", MAIL, json!({ "what": "notes", "on": true })).is_err());
    pages.start(MAIL, "mail");
    pages.write(MAIL, "A", "Plan").unwrap();
    pages.start(ID, "cloud");
    assert!(pages.letters.lock().unwrap().messages("Notes")[0].contains("Plan"), "what waited was sent first");
    assert_eq!((pages.shown()["account"].clone(), pages.count()), (json!(ID), 0));
    assert_eq!(pages.write(MAIL, "A", "Plan").unwrap_err(), super::notes::CHANGED);
    let kept = accounts::load();
    assert_eq!(kept.iter().filter(|account| account.is_on("notes")).count(), 1);
    pages.ask("online.use-notes", "", json!({})).unwrap();
    assert_eq!(pages.shown(), Value::Null);
    assert_eq!(pages.letters.lock().unwrap().messages("Notes").len(), 1, "what is there stays there");
}

/// Against a real Radicale, or any other server: UOS_DAV is its address, UOS_DAV_USER and
/// UOS_DAV_WORD are for signing in, and UOS_DAV_CA is the certificate to trust.
#[test]
#[ignore = "needs a server"]
fn a_real_server_works() {
    let lab = lab(true);
    let get = |name: &str| std::env::var(name).unwrap();
    let account = json!({ "kind": "other", "user": get("UOS_DAV_USER"), "password": get("UOS_DAV_WORD"), "calendar": get("UOS_DAV"), "contacts": get("UOS_DAV") });
    let id = lab.online.answer("online.add", &account).unwrap()["id"].as_str().unwrap().to_owned();
    let ask = |name: &str, mut about: Value| {
        about["account"] = id.clone().into();
        lab.online.answer(name, &about).unwrap()
    };
    ask("online.sync", json!({}));
    for (what, uid, text) in [("calendar", "uos-1", event("uos-1", "Test")), ("contacts", "uos-2", "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:uos-2\r\nN:B;A;;;\r\nFN:A B\r\nEND:VCARD\r\n".into())] {
        let book = lab.books(what)[0].clone();
        let had = book["items"].as_array().unwrap().len();
        let place = ask("online.put", json!({ "book": book["book"], "uid": uid, "text": text }))["place"].clone();
        ask("online.sync", json!({}));
        // Everything again, as a second computer would see it.
        store::change(&id, book["book"].as_str().unwrap(), |book| {
            book.0["items"] = json!({});
            book.0["whole"] = false.into();
            Ok(())
        }).unwrap();
        ask("online.sync", json!({}));
        let now = lab.books(what)[0]["items"].as_array().unwrap().clone();
        assert_eq!(now.len(), had + 1);
        ask("online.put", json!({ "book": book["book"], "place": place, "uid": uid, "text": text.replace("Test", "Changed").replace("A B", "A C") }));
        ask("online.sync", json!({}));
        ask("online.delete", json!({ "book": book["book"], "place": place }));
        ask("online.sync", json!({}));
        assert_eq!(lab.books(what)[0]["items"].as_array().unwrap().len(), had);
        let shown = ask("online.accounts", json!({}));
        assert_eq!((&shown[0]["waiting"], &shown[0]["problem"]), (&json!(0), &Value::Null));
    }
}
