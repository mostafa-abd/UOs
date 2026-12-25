//! Two of these processes find each other, link and send each other things.

use super::hub::{Desk, Hub, Network, Notice};
use super::transfer::Outgoing;
use serde_json::{json, Value};
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub enum Said {
    News(Value),
    Told(Notice),
}

struct Paper(Mutex<Sender<Said>>);

impl Desk for Paper {
    fn event(&self, value: Value) {
        let _ = self.0.lock().unwrap().send(Said::News(value));
    }

    fn tell(&self, notice: Notice) {
        let _ = self.0.lock().unwrap().send(Said::Told(notice));
    }

    fn untell(&self, _: &str) {}
}

pub struct Computer {
    pub hub: Arc<Hub>,
    said: Receiver<Said>,
    pub folder: PathBuf,
}

impl Computer {
    pub fn new(name: &str) -> Computer {
        let folder = std::env::temp_dir().join(format!("uos-phone-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (sender, said) = channel();
        let hub = Hub::new(folder.clone(), name.to_owned(), false, Arc::new(Paper(Mutex::new(sender)))).unwrap();
        Computer { hub, said, folder }
    }

    pub fn wait<T>(&self, what: &str, mut find: impl FnMut(&Said) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(30);
        while let Ok(said) = self.said.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if let Some(found) = find(&said) {
                return found;
            }
        }
        panic!("Nothing came: {what}. The state is {}", self.hub.view());
    }

    pub fn news(&self, key: &str) -> Value {
        self.wait(key, |said| match said {
            Said::News(value) => value.get(key).cloned(),
            Said::Told(_) => None,
        })
    }

    pub fn told(&self, part: &str) -> Notice {
        self.wait(part, |said| match said {
            Said::Told(notice) if notice.title.contains(part) || notice.text.contains(part) => Some(notice.clone()),
            _ => None,
        })
    }

    pub fn until(&self, what: &str, is: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(30);
        while Instant::now() < end {
            let view = self.hub.view();
            if is(&view) {
                return view;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("It did not come to this: {what}. The state is {}", self.hub.view());
    }

    /// A file as the bridge lends it.
    pub fn file(&self, name: &str, bytes: &[u8]) -> Outgoing {
        let file = format!("out-{}", self.hub.number() + 1000);
        std::fs::create_dir(self.folder.join(&file)).unwrap();
        std::fs::write(self.folder.join(&file).join(name), bytes).unwrap();
        Outgoing { file, name: name.to_owned(), size: bytes.len() as u64, modified: Some(1_700_000_000_000) }
    }

    /// Takes the next file that arrives, as the bridge does.
    pub fn arrived(&self) -> (String, Vec<u8>) {
        let take = self.news("take");
        let path = self.folder.join(take["file"].as_str().unwrap());
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        let name = take["name"].as_str().unwrap().to_owned();
        self.hub.taken(take["move"].as_u64().unwrap(), &Ok((name.clone(), "Downloads".into()))).unwrap();
        (name, bytes)
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub fn network(address: [u8; 4], prefix: u8) -> Network {
    Network { id: "home".into(), name: "Home".into(), device: "eth0".into(), kind: "wired".into(), address: Ipv4Addr::from(address), prefix }
}

#[test]
fn a_question_needs_an_answer() {
    let one = Computer::new("asks");
    let hub = Arc::clone(&one.hub);
    let asked = std::thread::spawn(move || hub.ask("link:x", json!({ "kind": "link" }), Notice::new("link:x", "Link?", ""), Duration::from_secs(20)));
    let notice = one.told("Link?");
    assert!(notice.urgent);
    assert_eq!(one.until("asked", |view| view["asks"][0]["key"] == "link:x")["asks"][0]["kind"], "link");
    // Only a click on a button answers, not one on the message.
    one.hub.pressed("link:x", "default");
    assert_eq!(one.news("open")["action"], "default");
    one.hub.pressed("link:x", "yes");
    assert_eq!(asked.join().unwrap(), Some(true));
    assert!(one.hub.answer("link:x", true).is_err());
    assert_eq!(one.hub.ask("a", json!({}), Notice::default(), Duration::from_millis(10)), None);
}

#[test]
fn nothing_is_done_with_unknown_devices() {
    let one = Computer::new("alone");
    let id = "0123456789abcdef0123456789abcdef";
    assert!(one.hub.link(id).is_err() && one.hub.unlink(id).is_err());
    assert!(one.hub.send(id, "files", "ping", json!({})).is_err());
    let file = one.file("a.txt", b"abc");
    let path = one.folder.join(&file.file);
    assert!(one.hub.send_files(id, vec![file]).is_err());
    assert!(!path.exists(), "what was lent is gone again");
    assert!(one.hub.threads(id).is_err() && one.hub.notices(id).is_err());
    assert!(!one.hub.is_needed());
}

fn home(name: &str) -> Computer {
    let one = Computer::new(name);
    one.hub.set_networks(vec![network([127, 0, 0, 1], 8)]);
    one.hub.trust_network("home", true).unwrap();
    one
}

fn answer_when_asked(one: &Computer, yes: bool) -> std::thread::JoinHandle<Value> {
    let hub = Arc::clone(&one.hub);
    std::thread::spawn(move || loop {
        let about = hub.view().pointer("/asks/0").cloned().unwrap_or_default();
        if let Some(key) = about["key"].as_str() {
            hub.answer(key, yes).unwrap();
            return about;
        }
        std::thread::sleep(Duration::from_millis(50));
    })
}

#[test]
fn a_browser_gets_and_sends_files() {
    use super::http::Http;
    use std::io::{Read, Write};
    let one = home("page");
    let visit = |method: &str, target: &str, body: &[u8]| {
        let mut http = Http::new(std::net::TcpStream::connect(("127.0.0.1", super::page::PORT)).unwrap());
        http.ask(method, target, "x", "text/plain", body.len() as u64).unwrap();
        http.socket.write_all(body).unwrap();
        let head = http.head().unwrap();
        let mut bytes = Vec::new();
        http.body(&head, true).read_to_end(&mut bytes).unwrap();
        (head.status(), bytes)
    };
    let file = one.file("Über <uns>.txt", b"words");
    let lent = one.folder.join(&file.file);
    let page = one.hub.open_page(&json!({ "files": [{ "file": file.file, "name": file.name, "size": file.size }] })).unwrap();
    let address = page["address"].as_str().unwrap();
    let path = &address["http://127.0.0.1:53318".len()..];
    assert_eq!(visit("GET", "/", b"").0, 404);
    assert_eq!(visit("GET", &format!("{}x/", path.trim_end_matches('/')), b"").0, 404);
    let (status, html) = visit("GET", path, b"");
    let html = String::from_utf8(html).unwrap();
    assert!(status == 200 && html.contains("Über &lt;uns&gt;.txt") && html.contains("Send files to page") && !html.contains("LIST"));
    assert_eq!(visit("GET", &format!("{path}get/0"), b""), (200, b"words".to_vec()));
    assert_eq!(visit("GET", &format!("{path}key"), b"").0, 404);
    assert_eq!(visit("POST", &format!("{path}up?name=..%2F..%2FB%C3%BCro.txt"), b"from a phone").0, 200);
    let (name, bytes) = one.arrived();
    assert!(!name.contains('/') && name.ends_with("Büro.txt") && bytes == b"from a phone", "{name}");
    one.hub.close_page();
    assert!(!lent.exists() && !one.hub.has_page());
    assert!(std::net::TcpStream::connect(("127.0.0.1", super::page::PORT)).is_err());
}

#[test]
fn files_from_nearby_need_a_yes() {
    use super::http::exchange;
    use super::secure::{client, Pipe, Trust};
    let one = home("nearby");
    one.hub.start_nearby().unwrap();
    let other = super::keys::Keys::new().unwrap();
    let here = std::net::IpAddr::from([127, 0, 0, 1]);
    let open = || {
        let socket = std::net::TcpStream::connect((here, super::nearby::PORT)).unwrap();
        Pipe::open(client(&other, Trust::Anybody, here)?, socket).map(|(pipe, _)| pipe)
    };
    assert!(open().is_err(), "it is closed while nobody looks");
    one.hub.look();
    let post = |target: &str, note: Value| exchange(open().unwrap(), "POST", &format!("/api/localsend/v2/{target}"), "x", &note).unwrap();
    let card = json!({ "alias": "Nice Orange", "version": "2.0", "deviceType": "mobile", "fingerprint": "0123456789abcdef", "port": 53317, "protocol": "https" });
    let (status, answer) = post("register", card.clone());
    assert_eq!((status, &answer["alias"], &one.hub.view()["around"][0]["name"]), (200, &json!("nearby"), &json!("Nice Orange")));

    let files = json!({ "info": card, "files": { "a": { "id": "a", "fileName": "../One.txt", "size": 14, "fileType": "text/plain" } } });
    let asked = answer_when_asked(&one, false);
    assert_eq!(post("prepare-upload", files.clone()).0, 403);
    let asked = asked.join().unwrap();
    assert_eq!((&asked["name"], &asked["count"], &asked["size"]), (&json!("Nice Orange"), &json!(1), &json!(14)));

    let asked = answer_when_asked(&one, true);
    let (status, session) = post("prepare-upload", files.clone());
    asked.join().unwrap();
    let (id, token) = (session["sessionId"].as_str().unwrap(), session["files"]["a"].as_str().unwrap());
    assert_eq!(status, 200);
    assert_eq!(post(&format!("upload?sessionId={id}&fileId=a&token=wrong"), json!({ "a": "words" })).0, 403);
    // The length has to be what was promised.
    assert_eq!(post(&format!("upload?sessionId={id}&fileId=a&token={token}"), json!({ "ab": "words" })).0, 200);
    let (name, bytes) = one.arrived();
    assert!(name.ends_with("One.txt") && !name.contains('/') && bytes == br#"{"ab":"words"}"#, "{name}");
    assert_eq!(post(&format!("upload?sessionId={id}&fileId=a&token={token}"), json!({ "ab": "words" })).0, 403, "only once");

    let mut note = files;
    note["files"]["a"]["preview"] = "Words to copy".into();
    let asked = answer_when_asked(&one, true);
    assert_eq!(post("prepare-upload", note).0, 204);
    asked.join().unwrap();
    assert_eq!(one.news("clip")["text"], "Words to copy");
}

/// Against the real program of KDE, see the workflow. It runs in a second network of the same
/// computer, with the address 10.9.0.2.
#[test]
#[ignore = "needs kdeconnectd in a network of its own"]
fn it_works_with_kde_connect() {
    let kde = |args: &[&str]| {
        let result = std::process::Command::new("in-other").arg("kdeconnect-cli").args(args).output().unwrap();
        println!("kdeconnect-cli {args:?}: {}{}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
        String::from_utf8_lossy(&result.stdout).into_owned()
    };
    let one = Computer::new("Universal test");
    one.hub.set_networks(vec![network([10, 9, 0, 1], 24)]);
    one.hub.start().unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(one.hub.view()["devices"], json!([]), "a network that is not the user's own stays silent");

    one.hub.trust_network("home", true).unwrap();
    one.hub.look();
    kde(&["--refresh"]);
    let view = one.until("found", |view| view["devices"][0]["near"] == true);
    let id = view["devices"][0]["id"].as_str().unwrap().to_owned();
    println!("Found {view}");

    // They ask, we agree.
    let me = one.hub.keys.id.clone();
    let asks = std::thread::spawn({
        let me = me.clone();
        move || std::process::Command::new("in-other").args(["kdeconnect-cli", "--pair", "--device", &me]).output()
    });
    let view = one.until("asked", |view| view["asks"][0]["kind"] == "link");
    println!("Asked {}", view["asks"]);
    one.hub.answer(view["asks"][0]["key"].as_str().unwrap(), true).unwrap();
    one.until("linked", |view| view["devices"][0]["linked"] == true);
    let _ = asks.join();
    std::thread::sleep(Duration::from_secs(1));
    assert!(kde(&["-a", "--id-only"]).contains(&me), "KDE has it linked and near");

    // Both ways: words, a file, an empty file.
    kde(&["--device", &me, "--ping-msg", "Hello from KDE"]);
    one.told("Hello from KDE");
    let large: Vec<u8> = (0..3_000_000u32).map(|at| (at * 7 % 251) as u8).collect();
    let folder = std::env::temp_dir().join("kde-files");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Große Datei.bin"), &large).unwrap();
    kde(&["--device", &me, "--share", folder.join("Große Datei.bin").to_str().unwrap()]);
    let (name, bytes) = one.arrived();
    assert_eq!((name.as_str(), bytes == large), ("Große Datei.bin", true));
    one.told("now in Downloads");

    let files = vec![one.file("From here.bin", &large), one.file("Empty.txt", b""), one.file("Small.txt", b"small")];
    one.hub.send_files(&id, files).unwrap();
    one.until("sent", |view| view["moves"].as_array().unwrap().iter().filter(|moved| moved["out"] == true && moved["state"] == "done").count() == 3);
    let downloads = PathBuf::from(std::env::var("KDE_DOWNLOADS").unwrap());
    let end = Instant::now() + Duration::from_secs(15);
    let has = |name: &str, bytes: &[u8]| std::fs::read(downloads.join(name)).is_ok_and(|found| found == bytes);
    while Instant::now() < end && !(has("From here.bin", &large) && has("Small.txt", b"small")) {
        std::thread::sleep(Duration::from_millis(200));
    }
    for entry in std::fs::read_dir(&downloads).unwrap().flatten() {
        println!("KDE has {:?} with {} bytes", entry.file_name(), entry.metadata().unwrap().len());
    }
    assert!(has("From here.bin", &large) && has("Small.txt", b"small"));

    // A message of its desktop comes here, and is taken back.
    let bus = |who: &str, path: &str, method: &str, args: &[&str]| {
        let base = ["gdbus", "call", "--session", "--dest", who, "--object-path", path, "--method", method];
        let result = std::process::Command::new("in-other").args(base).args(args).output().unwrap();
        println!("{method}: {}{}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
    };
    // KDE only passes them on when it is told to.
    let device = format!("/modules/kdeconnect/devices/{me}");
    bus("org.kde.kdeconnect", &device, "org.kde.kdeconnect.device.setPluginEnabled", &["kdeconnect_sendnotifications", "true"]);
    std::thread::sleep(Duration::from_secs(2));
    let words = ["Chat", "0", "", "Ana", "Are you there?", "[]", "{}", "5000"];
    bus("org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications.Notify", &words);
    let notice = one.told("Are you there?");
    println!("Told {notice:?}");
    assert_eq!(notice.title, "Ana – Chat");
    let list = one.hub.notices(&id).unwrap();
    one.hub.dismiss(&id, list[0]["id"].as_str().unwrap()).unwrap();

    // Text for the clipboard.
    kde(&["--device", &me, "--share-text", "copied words"]);
    assert_eq!(one.news("clip")["text"], "copied words");
    one.hub.send(&id, "", "ping", json!({ "message": "Hello from here" })).unwrap();

    // It comes back by itself after the connection broke.
    one.hub.set_networks(Vec::new());
    one.until("gone", |view| view["devices"][0]["near"] == false);
    one.hub.set_networks(vec![network([10, 9, 0, 1], 24)]);
    one.until("near again", |view| view["devices"][0]["near"] == true);

    // They end it, and then we ask them.
    kde(&["--unpair", "--device", &me]);
    one.until("not linked", |view| view["devices"].as_array().unwrap().iter().all(|device| device["linked"] == false));
    kde(&["--refresh"]);
    one.until("near once more", |view| view["devices"][0]["near"] == true);
    println!("Link: {:?}", one.hub.link(&id));
    std::thread::sleep(Duration::from_secs(2));
    // The same as the button "Accept" of its message.
    kde(&["--pair", "--device", &me]);
    one.until("linked again", |view| view["devices"][0]["linked"] == true);
    one.hub.unlink(&id).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert!(!kde(&["-a", "--id-only"]).contains(&me));
}

/// Against tests/phone/pretend_phone.py, which answers in place of BlueZ, obexd and PipeWire.
#[test]
#[ignore = "needs the pretend phone"]
fn it_works_with_a_phone_over_bluetooth() {
    use super::bus::Bus;
    let one = Computer::new("Blue test");
    let session = Bus::of_session().unwrap();
    let hand = |what: &str| session.call("test.Phone", "/test", "test.Phone", "Do", &[what.into()], 10).unwrap()[0].to_string();
    one.hub.start_bluetooth(Bus::of_system().unwrap(), Some(Arc::clone(&session)));

    // Found, asked with the same code, and linked.
    one.until("a radio", |view| view["radio"]["on"] == true);
    one.hub.look_for_phones().unwrap();
    let view = one.until("found", |view| view["radio"]["found"][0]["name"] == "Test Phone");
    let address = view["radio"]["found"][0]["address"].as_str().unwrap().to_owned();
    let pairs = std::thread::spawn({
        let (hub, address) = (Arc::clone(&one.hub), address.clone());
        move || hub.link_phone(&address)
    });
    let view = one.until("asked", |view| view["asks"][0]["kind"] == "blue");
    assert_eq!(view["asks"][0]["code"], "004711");
    one.hub.answer("blue", true).unwrap();
    pairs.join().unwrap().unwrap();
    let view = one.until("linked", |view| view["devices"][0]["near"] == true);
    let id = view["devices"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!((view["devices"][0]["battery"].as_u64(), view["devices"].as_array().unwrap().len()), (Some(64), 1));

    // Its contacts, its last calls and its messages.
    one.until("contacts", |view| view["devices"][0]["talk"]["people"] == 1);
    let end = Instant::now() + Duration::from_secs(20);
    while one.hub.call_history(&id).unwrap() == json!([]) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    let calls = one.hub.call_history(&id).unwrap();
    assert_eq!((&calls[0]["name"], &calls[0]["way"]), (&json!("Ada Brook"), &json!("missed")), "{calls}");
    let end = Instant::now() + Duration::from_secs(20);
    while !one.hub.has_texts(&id) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    let threads = one.hub.threads(&id).unwrap();
    assert_eq!((&threads[0]["people"][0]["name"], &threads[0]["text"]), (&json!("Ada Brook"), &json!("Hi Ada")), "{threads}");
    assert_eq!(threads.as_array().unwrap().len(), 1, "what came and what was sent is one conversation");
    hand("write");
    let notice = one.told("Are you home?");
    assert_eq!(notice.title, "Ada Brook");
    one.hub.text(&id, &json!(["+491715550101"]), "Yes,\ncome in").unwrap();
    assert!(hand("").contains("text outbox +491715550101: Yes,\\r\\ncome in"), "{}", hand(""));

    // Files in both directions. What comes needs a yes.
    one.hub.send_files(&id, vec![one.file("Plan.txt", b"plan")]).unwrap();
    one.until("sent", |view| view["moves"][0]["state"] == "done");
    assert!(hand("").contains("file Plan.txt 4"), "{}", hand(""));
    hand("send");
    let view = one.until("asked for a file", |view| view["asks"][0]["kind"] == "files");
    assert_eq!(view["asks"][0]["files"], json!(["Beach.jpg"]));
    one.hub.answer("push", true).unwrap();
    assert_eq!(one.arrived(), ("Beach.jpg".into(), b"0123456789".to_vec()));
    hand("send");
    one.until("asked again", |view| view["asks"][0]["kind"] == "files");
    one.hub.answer("push", false).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while !hand("").contains("refused") && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(hand("").contains("refused org.bluez.obex.Error.Rejected"), "{}", hand(""));

    // A call that is taken and ended, and one that goes out.
    hand("ring");
    let notice = one.told("is calling");
    assert_eq!(notice.title, "Ada Brook is calling");
    assert_eq!(notice.actions.iter().map(|(action, _)| action.as_str()).collect::<Vec<_>>(), ["answer", "decline"]);
    one.hub.pressed("hands:call", "answer");
    let view = one.until("talking", |view| view["hands"]["calls"][0]["state"] == "active");
    one.hub.tone(&id, "5").unwrap();
    one.hub.do_call(view["hands"]["calls"][0]["id"].as_str().unwrap(), "end").unwrap();
    one.until("over", |view| view["hands"]["calls"] == json!([]));
    one.hub.dial(&id, "+49 (171) 555-0102").unwrap();
    let view = one.until("dialling", |view| view["hands"]["calls"][0]["state"] == "dialing");
    one.hub.do_call(view["hands"]["calls"][0]["id"].as_str().unwrap(), "end").unwrap();
    let done = hand("");
    for part in ["answered", "tones 5", "hung up", "dialled +491715550102"] {
        assert!(done.contains(part), "{part} is missing in {done}");
    }

    // Turned off, nothing of it is left to use.
    one.hub.allow(&id, "calls", false).unwrap();
    assert!(one.hub.dial(&id, "110").is_err());
    one.hub.unlink(&id).unwrap();
    one.until("unlinked", |view| view["devices"] == json!([]));
    assert!(hand("").contains("removed"));
}
