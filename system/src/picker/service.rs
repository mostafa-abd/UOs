//! Answers the portal under a name of its own on the bus of the person. Each question has a thread
//! that waits: first for the page to say that it has it, then for the person. A page that says
//! nothing, or no desktop at all, means that xdg-desktop-portal-gtk gets the same question.

use super::wish::Wish;
use super::{forget, give_up, open, Chosen, News};
use crate::bus::{read_whole, Bus, Message, Raw, Word};
use crate::family;
use serde_json::Value;
use std::collections::HashMap;
use std::io::BufReader;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const NAME: &str = "org.freedesktop.impl.portal.desktop.universal_os";
const CHOOSER: &str = "org.freedesktop.impl.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.impl.portal.Request";
const GTK: &str = "org.freedesktop.impl.portal.desktop.gtk";
/// So long the page may take to say that it has a question. An old computer that reads its memory
/// back from the disk needs some seconds.
const PATIENCE: Duration = Duration::from_secs(8);
/// The program that D-Bus starts ends after so long without a question.
const IDLE: Duration = Duration::from_secs(30);

/// How a question ends, as the portal wants to hear it.
const DONE: u32 = 0;
const REFUSED: u32 = 1;
const ENDED: u32 = 2;

enum Place {
    /// A thread of ours waits here for the page and the person.
    Page(Sender<News>),
    Gtk,
}

type Tell = Box<dyn Fn(&str, Value) + Send + Sync>;

struct Desk {
    bus: Bus,
    /// Nothing without a desktop.
    page: Option<Tell>,
    patience: Duration,
    /// Who asked for each open question, and who has it now.
    places: Mutex<HashMap<String, (String, Place)>>,
    /// Questions that GTK has, by the number under which it answers.
    passed: Mutex<HashMap<u32, Message>>,
}

/// Runs as long as the desktop does. `tell` passes questions on to the page.
pub fn listen(tell: impl Fn(&str, Value) + Send + Sync + 'static) {
    let tell = Arc::new(tell);
    loop {
        match Bus::connect(NAME) {
            Ok((bus, reader)) => {
                let tell = Arc::clone(&tell);
                serve(&Desk::new(bus, Some(Box::new(move |event, value| tell(event, value))), PATIENCE), reader, None);
            }
            Err(error) => eprintln!("Installed apps get another window for files: {error}"),
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

/// The program that D-Bus starts when nobody has the name: after an update, until the next desktop.
/// It gives the name away as soon as a desktop wants it.
pub fn main() {
    match Bus::connect_for_now(NAME) {
        Ok((bus, reader)) => serve(&Desk::new(bus, None, PATIENCE), reader, Some(IDLE)),
        Err(error) => eprintln!("Apps cannot ask for files: {error}"),
    }
}

impl Desk {
    fn new(bus: Bus, page: Option<Tell>, patience: Duration) -> Arc<Self> {
        Arc::new(Desk { bus, page, patience, places: Mutex::default(), passed: Mutex::default() })
    }

    fn answer(&self, message: &Message, how: u32, facts: Vec<(&str, Word)>) {
        self.bus.answer(message, &[Word::Number(how), Word::Facts(facts)]);
    }

    fn say(&self, message: &Message, wish: &Wish, chosen: &Chosen) {
        let links: Vec<&str> = chosen.links.iter().map(String::as_str).collect();
        let mut facts = vec![("uris", Word::Texts(&links)), ("choices", Word::Twins(&chosen.choices))];
        if let Some(filter) = chosen.filter.and_then(|at| wish.filters.get(at)) {
            facts.push(("current_filter", Word::Filter(&filter.name, &filter.patterns)));
        }
        if message.member == "OpenFile" {
            // Whoever chooses a file for an app wants it to be able to save it, as with GTK.
            facts.push(("writable", Word::Flag(true)));
        }
        self.answer(message, DONE, facts);
    }

    /// The same question for GTK. Its answer comes with the other messages.
    fn pass(&self, message: Message, raw: Option<Raw>, handle: &str) {
        let Some(raw) = raw else { return self.answer(&message, ENDED, Vec::new()) };
        self.places.lock().unwrap().insert(handle.to_owned(), (message.sender.clone(), Place::Gtk));
        // Held until the number is known, because the answer can be faster.
        let mut passed = self.passed.lock().unwrap();
        let serial = self.bus.hand_on(GTK, &message, &raw);
        passed.insert(serial, message);
    }

    /// Follows one question until it has an answer.
    fn attend(&self, message: Message, raw: Option<Raw>, wish: Wish, (sender, news): (Sender<News>, Receiver<News>)) {
        let wish = Arc::new(wish);
        // The time for an app can be over, and then it closes in a moment.
        if family::may_start(&wish.app).is_err() {
            return self.finish(&message, &wish, &News::Closed);
        }
        let Some(page) = &self.page else { return self.pass(message, raw, &wish.handle) };
        let Some((id, view)) = open(Arc::clone(&wish), sender) else { return self.finish(&message, &wish, &News::Closed) };
        page("picker", view);
        // Behind a lock the page has it too, and shows it after that.
        let mut what = news.recv_timeout(self.patience).ok();
        if what.is_none() && give_up(id) {
            eprintln!("The page did not take a question of an app, so GTK asks it");
            page("picker-closed", id.into());
            return self.pass(message, raw, &wish.handle);
        }
        while matches!(what, None | Some(News::Seen)) {
            what = Some(news.recv().unwrap_or(News::Closed));
        }
        let what = what.unwrap_or(News::Closed);
        if what == News::Closed {
            forget(id);
            page("picker-closed", id.into());
        }
        self.finish(&message, &wish, &what);
    }

    fn finish(&self, message: &Message, wish: &Wish, news: &News) {
        self.places.lock().unwrap().remove(&wish.handle);
        match news {
            News::Chosen(chosen) => self.say(message, wish, chosen),
            News::Refused => self.answer(message, REFUSED, Vec::new()),
            News::Seen | News::Closed => self.answer(message, ENDED, Vec::new()),
        }
    }

    /// The app takes its question back, or has ended.
    fn close(&self, message: &Message) {
        match self.places.lock().unwrap().get(&message.path) {
            Some((owner, _)) if *owner != message.sender => {}
            Some((_, Place::Page(sender))) => drop(sender.send(News::Closed)),
            Some((_, Place::Gtk)) => self.bus.call(GTK, &message.path, REQUEST, "Close"),
            None => {}
        }
        self.bus.answer(message, &[]);
    }

    /// GTK has answered, or is not there.
    fn heard(&self, message: &Message, raw: Option<Raw>) {
        let Some(asked) = self.passed.lock().unwrap().remove(&message.answers) else { return };
        if let Some(handle) = asked.body.first().and_then(crate::bus::Data::text) {
            self.places.lock().unwrap().remove(handle);
        }
        match raw.filter(|_| message.kind == 2) {
            Some(raw) => self.bus.hand_back(&asked, &raw),
            None => self.answer(&asked, ENDED, Vec::new()),
        }
    }
}

/// Whether something comes before this time is over.
fn waits(reader: &BufReader<UnixStream>, time: Duration) -> bool {
    let mut one = libc::pollfd { fd: reader.get_ref().as_raw_fd(), events: libc::POLLIN, revents: 0 };
    !reader.buffer().is_empty() || unsafe { libc::poll(&mut one, 1, time.as_millis() as i32) } != 0
}

fn serve(desk: &Arc<Desk>, reader: BufReader<UnixStream>, idle: Option<Duration>) {
    work(desk, reader, idle);
    // Without the bus nobody hears an answer.
    for (_, place) in desk.places.lock().unwrap().values() {
        if let Place::Page(sender) = place {
            let _ = sender.send(News::Closed);
        }
    }
}

fn work(desk: &Arc<Desk>, mut reader: BufReader<UnixStream>, idle: Option<Duration>) {
    let mut is_leaving = false;
    loop {
        let is_free = desk.places.lock().unwrap().is_empty();
        if is_free && (is_leaving || idle.is_some_and(|idle| !waits(&reader, idle))) {
            return;
        }
        let Ok((message, raw)) = read_whole(&mut reader) else { return };
        match (message.kind, message.interface.as_str(), message.member.as_str()) {
            (2 | 3, ..) => desk.heard(&message, raw),
            (4, "org.freedesktop.DBus", "NameLost") => is_leaving = idle.is_some(),
            (1, CHOOSER, "OpenFile" | "SaveFile" | "SaveFiles") => match Wish::read(&message) {
                Some(wish) => {
                    let (sender, news) = channel();
                    desk.places.lock().unwrap().insert(wish.handle.clone(), (message.sender.clone(), Place::Page(sender.clone())));
                    let desk = Arc::clone(desk);
                    std::thread::spawn(move || desk.attend(message, raw, wish, (sender, news)));
                }
                None => desk.bus.refuse(&message, "org.freedesktop.DBus.Error.InvalidArgs", "This is not a request for files"),
            },
            (1, REQUEST, "Close") => desk.close(&message),
            (1, "org.freedesktop.DBus.Peer", "Ping") => desk.bus.answer(&message, &[]),
            (1, "org.freedesktop.DBus.Properties", "GetAll") => desk.bus.answer(&message, &[Word::Facts(Vec::new())]),
            (1, "org.freedesktop.DBus.Introspectable", "Introspect") => desk.bus.answer(&message, &[Word::Text(ABOUT)]),
            (1, ..) => desk.bus.refuse(&message, "org.freedesktop.DBus.Error.UnknownMethod", "This call does not exist"),
            _ => {}
        }
    }
}

const ABOUT: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node><interface name="org.freedesktop.impl.portal.FileChooser">
<method name="OpenFile"><arg type="o" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="u" direction="out"/><arg type="a{sv}" direction="out"/></method>
<method name="SaveFile"><arg type="o" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="u" direction="out"/><arg type="a{sv}" direction="out"/></method>
<method name="SaveFiles"><arg type="o" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="u" direction="out"/><arg type="a{sv}" direction="out"/></method>
</interface></node>"#;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::BufRead;
    use std::process::{Child, Command, Stdio};

    /// A bus of its own, and gdbus as the portal: it reads and writes the messages in its own way.
    struct Trial {
        daemon: Child,
        address: String,
    }

    impl Drop for Trial {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }

    const HANDLE: &str = "/org/freedesktop/portal/desktop/request/1_5/t";

    fn trial() -> Option<Trial> {
        let started = Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let (Ok(mut daemon), Ok(_)) = (started, Command::new("gdbus").arg("help").output()) else {
            assert!(std::env::var_os("CI").is_none(), "The checks have a bus");
            eprintln!("There is no bus to try this with");
            return None;
        };
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
        Some(Trial { daemon, address: address.trim().to_owned() })
    }

    impl Trial {
        fn start(&self, page: impl Fn(&str, Value) + Send + Sync + 'static, patience: Duration) {
            let (bus, reader) = Bus::connect_to(&self.address, NAME).unwrap();
            std::thread::spawn(move || serve(&Desk::new(bus, Some(Box::new(page)), patience), reader, None));
        }

        fn ask(&self, path: &str, method: &str, args: &[&str]) -> String {
            let mut command = Command::new("gdbus");
            command.args(["call", "--session", "--timeout", "20", "--dest", NAME, "--object-path", path, "--method", method]).args(args);
            let said = command.env("DBUS_SESSION_BUS_ADDRESS", &self.address).output().unwrap();
            String::from_utf8_lossy(if said.status.success() { &said.stdout } else { &said.stderr }).trim().to_owned()
        }

        fn open(&self, options: &str) -> String {
            self.ask("/org/freedesktop/portal/desktop", &format!("{CHOOSER}.OpenFile"), &[HANDLE, "", "", "Pick one", options])
        }
    }

    #[test]
    fn the_page_answers_an_app() {
        let Some(trial) = trial() else { return };
        // A page that takes everything and chooses the home folder.
        trial.start(
            |event, view| {
                if event == "picker" {
                    assert_eq!((view["title"].as_str(), view["kinds"][0]["names"][0].as_str()), (Some("Pick one"), Some("*.png")));
                    assert_eq!(super::super::call("picker.seen", &[view["id"].clone()]), Ok(true.into()));
                    let said = json!({ "paths": [""], "kind": 0, "choices": { "bom": "true" } });
                    super::super::call("picker.answer", &[view["id"].clone(), said]).unwrap();
                }
            },
            Duration::from_secs(5),
        );
        let said = trial.open("{'directory': <true>, 'filters': <[('Pictures', [(uint32 0, '*.png')])]>, 'choices': <[('bom', 'Mark', @a(ss) [], '')]>}");
        let home = crate::files::home().canonicalize().unwrap();
        assert!(said.starts_with(&format!("(uint32 0, {{'uris': <['file://{}']>", crate::files::encode(&home))), "{said}");
        assert!(said.contains("'choices': <[('bom', 'true')]>") && said.contains("'current_filter': <('Pictures', [(uint32 0, '*.png')])>"), "{said}");
        assert!(trial.ask("/x", "org.freedesktop.DBus.Peer.Ping", &[]) == "()");
        assert!(trial.ask("/x", &format!("{CHOOSER}.Other"), &[]).contains("This call does not exist"));
    }

    #[test]
    fn an_app_never_waits_without_an_end() {
        let Some(trial) = trial() else { return };
        // This page never says anything, and there is no GTK here either.
        trial.start(|_, _| (), Duration::from_millis(200));
        assert_eq!(trial.open("{}"), "(uint32 2, @a{sv} {})");
    }

    #[test]
    fn only_who_asked_takes_a_question_back() {
        let Some(trial) = trial() else { return };
        let (tell, events) = channel();
        trial.start(
            move |event, value| {
                if event == "picker" {
                    let _ = super::super::call("picker.seen", &[value["id"].clone()]);
                }
                let _ = tell.send((event.to_owned(), value));
            },
            Duration::from_secs(5),
        );
        std::thread::scope(|all| {
            let asked = all.spawn(|| trial.open("{}"));
            let (event, view) = events.recv_timeout(Duration::from_secs(10)).unwrap();
            assert_eq!(event, "picker");
            trial.ask(HANDLE, &format!("{REQUEST}.Close"), &[]);
            assert!(events.recv_timeout(Duration::from_millis(300)).is_err(), "gdbus is another program each time");
            super::super::call("picker.answer", &[view["id"].clone(), Value::Null]).unwrap();
            assert_eq!(asked.join().unwrap(), "(uint32 1, @a{sv} {})");
        });
    }

    /// With the real portal on the bus of the session, when somebody says what to answer:
    /// UOS_PICK='{"paths":["Documents/a.txt"]}' cargo test a_real_portal -- --nocapture
    /// "none" stands for a page that says nothing, "off" for no desktop at all, and "null" is Cancel.
    #[test]
    fn a_real_portal_can_be_tried() {
        let Ok(said) = std::env::var("UOS_PICK") else { return };
        if said == "off" {
            return main();
        }
        let (bus, reader) = Bus::connect(NAME).unwrap();
        let page = move |event: &str, view: Value| {
            println!("{event} {view}");
            if event == "picker" && said != "none" {
                let id = &view["id"];
                super::super::call("picker.seen", &[id.clone()]).unwrap();
                if said != "wait" {
                    println!("{:?}", super::super::call("picker.answer", &[id.clone(), serde_json::from_str(&said).unwrap()]));
                }
            }
        };
        serve(&Desk::new(bus, Some(Box::new(page)), PATIENCE), reader, None);
    }
}
