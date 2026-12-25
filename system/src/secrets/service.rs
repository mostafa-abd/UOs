//! Answers apps under the name org.freedesktop.secrets, as specifications.freedesktop.org/secret-service
//! describes it: one collection, always open while the person is there, and no questions. Secrets go
//! over the bus of the person as they are ("plain"), which every program that knows it can do.

use super::{with, Item, Store, CLOSED};
use crate::bus::{read, Bus, Data, Message, Secret, Word};
use crate::run::Answer;
use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

const NAME: &str = "org.freedesktop.secrets";
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const SESSION: &str = "org.freedesktop.Secret.Session";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const TOP: &str = "/org/freedesktop/secrets";
const HERE: &str = "/org/freedesktop/secrets/collection/login";
const ALIAS: &str = "/org/freedesktop/secrets/aliases/default";
const OPEN: &str = "/org/freedesktop/secrets/session/s1";
/// Where Brave is installed. Nobody but root can put a program there.
const BRAVE: &str = "/opt/brave.com/";

type Refusal = (&'static str, String);
type Reply<T> = Result<T, Refusal>;

const NO_OBJECT: &str = "org.freedesktop.Secret.Error.NoSuchObject";
const BAD: &str = "org.freedesktop.DBus.Error.InvalidArgs";
const UNKNOWN: &str = "org.freedesktop.DBus.Error.UnknownMethod";

/// Who asks, and what they asked before that was known.
enum Caller {
    Known { is_brave: bool },
    Waiting(Vec<Message>),
}

/// Answers as long as the session runs.
pub fn listen() {
    loop {
        match Bus::connect(NAME) {
            Ok((bus, reader)) => serve(&bus, reader),
            Err(error) => eprintln!("Apps have no place for passwords: {error}"),
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

fn serve(bus: &Bus, mut reader: impl Read) {
    let mut callers = Callers::default();
    while let Ok(message) = read(&mut reader) {
        callers.hear(bus, message);
    }
}

#[derive(Default)]
struct Callers {
    all: HashMap<String, Caller>,
    /// The questions to the bus that have no answer yet, by their numbers.
    asked: HashMap<u32, String>,
}

impl Callers {
    fn hear(&mut self, bus: &Bus, message: Message) {
        if message.kind == 1 {
            match self.all.get_mut(&message.sender) {
                Some(Caller::Known { is_brave }) => answer(bus, &message, *is_brave),
                Some(Caller::Waiting(list)) => list.push(message),
                None => {
                    // Names are never used twice, so the list may be cut at any time.
                    if self.all.len() > 500 {
                        self.all.retain(|_, caller| matches!(caller, Caller::Waiting(_)));
                    }
                    self.asked.insert(bus.who_is(&message.sender), message.sender.clone());
                    self.all.insert(message.sender.clone(), Caller::Waiting(vec![message]));
                }
            }
        } else if let Some(name) = self.asked.remove(&message.answers) {
            let process = message.body.first().and_then(Data::number).filter(|_| message.kind == 2);
            let program = process.and_then(|process| std::fs::read_link(format!("/proc/{process}/exe")).ok());
            let is_brave = program.is_some_and(|program| program.starts_with(BRAVE));
            if let Some(Caller::Waiting(list)) = self.all.insert(name, Caller::Known { is_brave }) {
                list.iter().for_each(|message| answer(bus, message, is_brave));
            }
        }
    }
}

/// { name: text }
fn pairs(data: Option<&Data>) -> Vec<(String, String)> {
    let pair = |pair: &Data| match pair.list() {
        [name, value] => Some((name.text()?.to_owned(), value.text()?.to_owned())),
        _ => None,
    };
    data.map(Data::list).unwrap_or_default().iter().filter_map(pair).collect()
}

/// (session, how it is closed, the secret, what it is)
fn secret(data: Option<&Data>) -> Reply<(Vec<u8>, String)> {
    match data.map(Data::list) {
        Some([_, _, Data::Bytes(value), kind]) => Ok((value.clone(), kind.text().unwrap_or("text/plain").to_owned())),
        _ => Err((BAD, "This is not a secret".into())),
    }
}

fn path_of(id: u64) -> String {
    format!("{HERE}/{id}")
}

fn id_of(path: &str) -> Option<u64> {
    path.strip_prefix(HERE).or_else(|| path.strip_prefix(ALIAS))?.strip_prefix('/')?.parse().ok()
}

fn is_collection(path: &str) -> bool {
    path == HERE || path == ALIAS
}

/// Works with the store. While its key is not there, the app hears "no answer": then it waits for the
/// next time, and does not begin with a new key of its own.
fn store<T>(work: impl FnOnce(&mut Store) -> Answer<T>) -> Reply<T> {
    with(work).map_err(|reason| {
        let is_closed = reason == CLOSED;
        if !is_closed {
            eprintln!("The place for passwords did not open: {reason}");
        }
        ("org.freedesktop.DBus.Error.NoReply", reason)
    })
}

fn about(item: &Item) -> Vec<(&'static str, Word<'_>)> {
    vec![
        ("Locked", Word::Flag(false)), ("Attributes", Word::Pairs(&item.attributes)), ("Label", Word::Text(&item.label)),
        ("Created", Word::Large(item.made)), ("Modified", Word::Large(item.changed)),
    ]
}

fn say(bus: &Bus, message: &Message, name: Option<&str>, facts: Vec<(&'static str, Word)>) -> Reply<()> {
    let Some(name) = name else {
        bus.answer(message, &[Word::Facts(facts)]);
        return Ok(());
    };
    let (_, value) = facts.into_iter().find(|(one, _)| *one == name).ok_or(("org.freedesktop.DBus.Error.UnknownProperty", name.to_owned()))?;
    bus.answer(message, &[Word::Any(Box::new(value))]);
    Ok(())
}

fn properties(bus: &Bus, message: &Message, is_brave: bool) -> Reply<()> {
    let text = |at: usize| message.body.get(at).and_then(Data::text).unwrap_or_default();
    let name = (message.member == "Get").then(|| text(1));
    let path = message.path.as_str();
    if message.member == "Set" {
        // Names can be changed, and nothing else.
        let (Some(id), "Label") = (id_of(path), text(1)) else { return Err((BAD, "This cannot be changed".into())) };
        store(|store| {
            store.item(id, is_brave).ok_or("This is not there any more")?;
            store.update(id, |item| item.label = text(2).to_owned())
        })?;
        bus.answer(message, &[]);
        return Ok(());
    }
    if path == TOP {
        return say(bus, message, name, vec![("Collections", Word::Paths(&[HERE.to_owned()]))]);
    }
    if is_collection(path) {
        let items = store(|store| Ok(store.find(&[], is_brave)))?;
        let items: Vec<String> = items.into_iter().map(path_of).collect();
        let facts = vec![("Items", Word::Paths(&items)), ("Label", Word::Text("Default Keyring")), ("Locked", Word::Flag(false)), ("Created", Word::Large(0)), ("Modified", Word::Large(0))];
        return say(bus, message, name, facts);
    }
    let item = id_of(path).map(|id| store(|store| Ok(store.item(id, is_brave).cloned()))).transpose()?.flatten();
    say(bus, message, name, about(&item.ok_or((NO_OBJECT, path.to_owned()))?))
}

fn create(message: &Message, is_brave: bool) -> Reply<u64> {
    let facts = message.body.first().ok_or((BAD, String::new()))?;
    let (secret, kind) = secret(message.body.get(1))?;
    let part = |name: &str| facts.get(&format!("{ITEM}.{name}"));
    let label = part("Label").and_then(Data::text).unwrap_or_default().to_owned();
    let item = Item { id: 0, label, attributes: pairs(part("Attributes")), secret, kind, made: 0, changed: 0, is_brave: false };
    let replace = message.body.get(2).and_then(Data::number) == Some(1);
    store(|store| store.add(item, replace, is_brave))
}

/// Finds the secrets of these paths. What is not there is left out.
fn secrets(paths: &[&str], is_brave: bool) -> Reply<Vec<(String, Vec<u8>, String)>> {
    store(|store| Ok(paths.iter().filter_map(|path| {
        let item = store.item(id_of(path)?, is_brave)?;
        Some(((*path).to_owned(), item.secret.clone(), item.kind.clone()))
    }).collect()))
}

fn answer(bus: &Bus, message: &Message, is_brave: bool) {
    if let Err((name, reason)) = try_answer(bus, message, is_brave) {
        bus.refuse(message, name, &reason);
    }
}

fn try_answer(bus: &Bus, message: &Message, is_brave: bool) -> Reply<()> {
    let path = message.path.as_str();
    let body = |at: usize| message.body.get(at);
    let text = |at: usize| body(at).and_then(Data::text).unwrap_or_default();
    let none: &[String] = &[];
    match (message.interface.as_str(), message.member.as_str()) {
        ("org.freedesktop.DBus.Peer", "Ping") => bus.answer(message, &[]),
        ("org.freedesktop.DBus.Introspectable", "Introspect") => bus.answer(message, &[Word::Text(&describe(path))]),
        (PROPERTIES, "Get" | "GetAll" | "Set") => return properties(bus, message, is_brave),

        (SERVICE | "", "OpenSession") if text(0) == "plain" => bus.answer(message, &[Word::Any(Box::new(Word::Text(""))), Word::Path(OPEN)]),
        // Then the app takes "plain".
        (SERVICE | "", "OpenSession") => return Err(("org.freedesktop.DBus.Error.NotSupported", "Only plain".into())),
        (SESSION, "Close") => bus.answer(message, &[]),
        (SERVICE | "", "ReadAlias") => {
            // The key is asked for here, before the app decides anything.
            store(|_| Ok(()))?;
            bus.answer(message, &[Word::Path(if ["default", "login"].contains(&text(0)) { HERE } else { "/" })]);
        }
        (SERVICE | "", "SetAlias") => bus.answer(message, &[]),
        (SERVICE | "", "CreateCollection") => bus.answer(message, &[Word::Path(HERE), Word::Path("/")]),
        (SERVICE | "", "Unlock") => {
            store(|_| Ok(()))?;
            let paths: Vec<String> = body(0).map(Data::list).unwrap_or_default().iter().filter_map(Data::text).map(str::to_owned).collect();
            bus.answer(message, &[Word::Paths(&paths), Word::Path("/")]);
        }
        // It is closed when the person is not there, and not by one app for all others.
        (SERVICE | "", "Lock") => bus.answer(message, &[Word::Paths(none), Word::Path("/")]),
        (SERVICE, "SearchItems") => {
            let found = store(|store| Ok(store.find(&pairs(body(0)), is_brave)))?;
            bus.answer(message, &[Word::Paths(&found.into_iter().map(path_of).collect::<Vec<_>>()), Word::Paths(none)]);
        }
        (COLLECTION, "SearchItems") if is_collection(path) => {
            let found = store(|store| Ok(store.find(&pairs(body(0)), is_brave)))?;
            bus.answer(message, &[Word::Paths(&found.into_iter().map(path_of).collect::<Vec<_>>())]);
        }
        (COLLECTION, "CreateItem") if is_collection(path) => {
            let id = create(message, is_brave)?;
            bus.answer(message, &[Word::Path(&path_of(id)), Word::Path("/")]);
        }
        (SERVICE | "", "GetSecrets") => {
            let paths: Vec<&str> = body(0).map(Data::list).unwrap_or_default().iter().filter_map(Data::text).collect();
            let found = secrets(&paths, is_brave)?;
            let list: Vec<(String, Secret)> = found.iter().map(|(path, value, kind)| (path.clone(), Secret { session: text(1), value, kind })).collect();
            bus.answer(message, &[Word::Secrets(&list)]);
        }
        (ITEM, "GetSecret") => {
            let found = secrets(&[path], is_brave)?;
            let (_, value, kind) = found.first().ok_or((NO_OBJECT, path.to_owned()))?;
            bus.answer(message, &[Word::Secret(Secret { session: text(0), value, kind })]);
        }
        (ITEM, member @ ("SetSecret" | "Delete")) => {
            let id = id_of(path).ok_or((NO_OBJECT, path.to_owned()))?;
            let new = if member == "SetSecret" { Some(secret(body(0))?) } else { None };
            let is_there = store(|store| Ok(store.item(id, is_brave).is_some()))?;
            if !is_there {
                return Err((NO_OBJECT, path.to_owned()));
            }
            match new {
                Some((value, kind)) => {
                    store(|store| store.update(id, |item| (item.secret, item.kind) = (value, kind)))?;
                    bus.answer(message, &[]);
                }
                None => {
                    store(|store| store.remove(id))?;
                    bus.answer(message, &[Word::Path("/")]);
                }
            }
        }
        _ => return Err((UNKNOWN, "There is no such call".into())),
    }
    Ok(())
}

/// What some programs read before they ask anything.
fn describe(path: &str) -> String {
    let call = |name: &str, takes: &[&str], gives: &[&str]| {
        let list = |kinds: &[&str], way: &str| kinds.iter().map(|kind| format!("<arg type=\"{kind}\" direction=\"{way}\"/>")).collect::<String>();
        format!("<method name=\"{name}\">{}{}</method>", list(takes, "in"), list(gives, "out"))
    };
    let fact = |name: &str, kind: &str, access: &str| format!("<property name=\"{name}\" type=\"{kind}\" access=\"{access}\"/>");
    let own = if path == TOP {
        format!(
            "<interface name=\"{SERVICE}\">{}{}{}{}{}{}{}{}{}</interface><node name=\"collection/login\"/>",
            call("OpenSession", &["s", "v"], &["v", "o"]), call("CreateCollection", &["a{sv}", "s"], &["o", "o"]), call("SearchItems", &["a{ss}"], &["ao", "ao"]),
            call("Unlock", &["ao"], &["ao", "o"]), call("Lock", &["ao"], &["ao", "o"]), call("GetSecrets", &["ao", "o"], &["a{o(oayays)}"]),
            call("ReadAlias", &["s"], &["o"]), call("SetAlias", &["s", "o"], &[]), fact("Collections", "ao", "read"),
        )
    } else if is_collection(path) {
        format!(
            "<interface name=\"{COLLECTION}\">{}{}{}{}{}</interface>",
            call("SearchItems", &["a{ss}"], &["ao"]), call("CreateItem", &["a{sv}", "(oayays)", "b"], &["o", "o"]),
            fact("Items", "ao", "read"), fact("Label", "s", "readwrite"), fact("Locked", "b", "read"),
        )
    } else if id_of(path).is_some() {
        format!(
            "<interface name=\"{ITEM}\">{}{}{}{}{}{}</interface>",
            call("Delete", &[], &["o"]), call("GetSecret", &["o"], &["(oayays)"]), call("SetSecret", &["(oayays)"], &[]),
            fact("Locked", "b", "read"), fact("Attributes", "a{ss}", "read"), fact("Label", "s", "readwrite"),
        )
    } else if path == OPEN {
        format!("<interface name=\"{SESSION}\">{}</interface>", call("Close", &[], &[]))
    } else {
        String::new()
    };
    let common = format!(
        "<interface name=\"{PROPERTIES}\">{}{}{}</interface>",
        call("Get", &["s", "s"], &["v"]), call("GetAll", &["s"], &["a{sv}"]), call("Set", &["s", "s", "v"], &[]),
    );
    format!("<!DOCTYPE node PUBLIC \"-//freedesktop//DTD D-BUS Object Introspection 1.0//EN\" \"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd\"><node>{own}{common}</node>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_name_one_thing() {
        assert_eq!(id_of(&path_of(7)), Some(7));
        assert_eq!(id_of("/org/freedesktop/secrets/aliases/default/7"), Some(7));
        assert!(id_of(HERE).is_none() && id_of("/org/freedesktop/secrets/collection/login7").is_none());
        for path in [TOP, HERE, ALIAS, OPEN, &path_of(3)] {
            assert_eq!(describe(path).matches("<interface").count(), 2, "{path}");
        }
        assert_eq!(describe("/").matches("<interface").count(), 1);
    }

    /// With a bus of its own, and gdbus as the app: it reads and writes the messages in its own way.
    #[test]
    fn an_app_keeps_a_password_and_gets_it_back() {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        let started = Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let (Ok(mut daemon), Ok(_)) = (started, Command::new("gdbus").arg("help").output()) else {
            assert!(std::env::var_os("CI").is_none(), "The checks have a bus");
            return eprintln!("There is no bus to try this with");
        };
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
        let address = address.trim().to_owned();
        super::super::use_for_test("service");
        let (bus, reader) = Bus::connect_to(&address, NAME).unwrap();
        std::thread::spawn(move || serve(&bus, reader));
        let ask = |path: &str, method: &str, args: &[&str]| {
            let out = Command::new("gdbus").args(["call", "--address", &address, "--dest", NAME, "--object-path", path, "--method", method]).args(args).output().unwrap();
            format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)).trim().to_owned()
        };
        assert_eq!(ask(TOP, &format!("{SERVICE}.OpenSession"), &["plain", "<''>"]), format!("(<''>, objectpath '{OPEN}')"));
        assert!(ask(TOP, &format!("{SERVICE}.OpenSession"), &["dh-ietf1024-sha256-aes128-cbc-pkcs7", "<@ay [1]>"]).contains("NotSupported"));
        assert_eq!(ask(TOP, &format!("{SERVICE}.ReadAlias"), &["default"]), format!("(objectpath '{HERE}',)"));
        assert_eq!(ask(HERE, &format!("{PROPERTIES}.Get"), &[COLLECTION, "Label"]), "(<'Default Keyring'>,)");
        let facts = format!("{{'{ITEM}.Label': <'Mail of Mona'>, '{ITEM}.Attributes': <{{'application': 'mail', 'user': 'mona'}}>}}");
        let made = ask(ALIAS, &format!("{COLLECTION}.CreateItem"), &[&facts, &format!("(objectpath '{OPEN}', @ay [], [byte 0x61, 0x62], 'text/plain')"), "true"]);
        let item = path_of(1);
        assert_eq!(made, format!("(objectpath '{item}', objectpath '/')"));
        assert_eq!(ask(TOP, &format!("{SERVICE}.SearchItems"), &["{'user': 'mona'}"]), format!("([objectpath '{item}'], @ao [])"));
        assert_eq!(ask(HERE, &format!("{COLLECTION}.SearchItems"), &["{'user': 'lina'}"]), "(@ao [],)");
        assert_eq!(ask(TOP, &format!("{SERVICE}.Unlock"), &[&format!("[objectpath '{HERE}']")]), format!("([objectpath '{HERE}'], objectpath '/')"));
        let secret = format!("(objectpath '{OPEN}', @ay [], [byte 0x61, 0x62], 'text/plain')");
        let found = ask(TOP, &format!("{SERVICE}.GetSecrets"), &[&format!("[objectpath '{item}']"), OPEN]);
        assert_eq!(found, format!("({{objectpath '{item}': {secret}}},)"));
        assert_eq!(ask(&item, &format!("{ITEM}.GetSecret"), &[OPEN]), format!("({secret},)"));
        let all = ask(&item, &format!("{PROPERTIES}.GetAll"), &[ITEM]);
        assert!(all.contains("'Label': <'Mail of Mona'>") && all.contains("'Attributes': <{'application': 'mail', 'user': 'mona'}>") && all.contains("'Created': <uint64 "), "{all}");
        assert!(Command::new("gdbus").args(["introspect", "--address", &address, "--dest", NAME, "--object-path", TOP]).output().unwrap().status.success());
        assert_eq!(ask(&item, &format!("{ITEM}.Delete"), &[]), "(objectpath '/',)");
        assert!(ask(&item, &format!("{ITEM}.GetSecret"), &[OPEN]).contains("NoSuchObject"));
        daemon.kill().unwrap();
        daemon.wait().unwrap();
    }

    #[test]
    fn what_an_app_sends_is_checked() {
        let text = |text: &str| Data::Text(text.into());
        let good = Data::List(vec![text("/s"), Data::Bytes(vec![]), Data::Bytes(b"abc".to_vec()), text("text/plain")]);
        assert_eq!(secret(Some(&good)).unwrap(), (b"abc".to_vec(), "text/plain".to_owned()));
        assert!(secret(Some(&Data::List(vec![]))).is_err() && secret(None).is_err());
        let list = Data::List(vec![Data::List(vec![text("a"), text("b")]), Data::List(vec![text("a")]), Data::Number(1)]);
        assert_eq!(pairs(Some(&list)), [("a".to_owned(), "b".to_owned())]);
    }
}
