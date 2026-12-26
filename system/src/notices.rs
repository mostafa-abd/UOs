//! Messages of apps. The bridge is the program that apps tell them to (org.freedesktop.Notifications),
//! so messages of real apps and those of the shell go the same way: the page keeps them, decides
//! by the settings whether to show them, and draws them. overlay.rs shows the picture above all
//! windows. See docs/architecture.md, "Messages".

use crate::bus::{read, Bus, Data, Message, Word};
use crate::files::{base64, home};
use crate::run::Answer;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const NAME: &str = "org.freedesktop.Notifications";
const PLACE: &str = "/org/freedesktop/Notifications";
/// Why a message is gone, as apps get it told.
const EXPIRED: u32 = 1;
const DISMISSED: u32 = 2;
const CLOSED: u32 = 3;
/// More open messages than that nobody reads. The oldest one is closed then.
const MOST: usize = 100;
/// Pictures in messages are shown this large at most, in dots.
const LARGEST_SIDE: usize = 128;

/// Messages that apps still wait for, by their numbers, with the name of the app on the bus.
static OPEN: Mutex<BTreeMap<u32, String>> = Mutex::new(BTreeMap::new());
static BUS: Mutex<Option<std::sync::Arc<Bus>>> = Mutex::new(None);
static TELL: OnceLock<Box<dyn Fn(&str, Value) + Send + Sync>> = OnceLock::new();

/// Answers apps as long as the session runs. `tell` passes the news on to the page.
pub fn listen(tell: impl Fn(&str, Value) + Send + Sync + 'static) {
    let _ = TELL.set(Box::new(tell));
    loop {
        match Bus::connect(NAME) {
            Ok((bus, mut reader)) => {
                let bus = std::sync::Arc::new(bus);
                *BUS.lock().unwrap() = Some(std::sync::Arc::clone(&bus));
                while let Ok(message) = read(&mut reader) {
                    if message.kind == 1 {
                        answer(&bus, &message);
                    }
                }
                *BUS.lock().unwrap() = None;
            }
            Err(error) => eprintln!("Messages of apps are not shown: {error}"),
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

fn pass_on(event: &str, value: Value) {
    if let Some(tell) = TELL.get() {
        tell(event, value);
    }
}

/// A message of the system itself, when the page may not be able to say it.
pub fn say(title: &str, text: &str) {
    pass_on("notice", json!({ "app": "Universal OS", "title": title, "text": text }));
}

fn answer(bus: &Bus, message: &Message) {
    match (message.interface.as_str(), message.member.as_str()) {
        ("org.freedesktop.DBus.Peer", "Ping") => bus.answer(message, &[]),
        ("org.freedesktop.DBus.Introspectable", "Introspect") => bus.answer(message, &[Word::Text(ABOUT)]),
        (NAME | "", "GetCapabilities") => {
            bus.answer(message, &[Word::Texts(&["actions", "body", "icon-static", "persistence", "sound"])]);
        }
        (NAME | "", "GetServerInformation") => {
            let version = env!("CARGO_PKG_VERSION");
            bus.answer(message, &[Word::Text("Universal OS"), Word::Text("Universal OS"), Word::Text(version), Word::Text("1.2")]);
        }
        (NAME | "", "Notify") => match keep(message) {
            Some((id, notice)) => {
                bus.answer(message, &[Word::Number(id)]);
                pass_on("notice", notice);
            }
            None => bus.refuse(message, "org.freedesktop.DBus.Error.InvalidArgs", "This is not a message"),
        },
        (NAME | "", "CloseNotification") => {
            bus.answer(message, &[]);
            if let Some(id) = message.body.first().and_then(Data::number) {
                // Only its own.
                let is_own = OPEN.lock().unwrap().get(&(id as u32)).is_some_and(|sender| *sender == message.sender);
                if is_own {
                    close(id as u32, CLOSED);
                    pass_on("notice-closed", id.into());
                }
            }
        }
        _ => bus.refuse(message, "org.freedesktop.DBus.Error.UnknownMethod", "This call does not exist"),
    }
}

/// Gives a message its number and reads it for the page.
fn keep(message: &Message) -> Option<(u32, Value)> {
    static LAST: Mutex<u32> = Mutex::new(0);
    let old = message.body.get(1)?.number()? as u32;
    let mut notice = describe(&message.body)?;
    let mut open = OPEN.lock().unwrap();
    let id = if open.get(&old).is_some_and(|sender| *sender == message.sender) {
        old
    } else {
        let mut last = LAST.lock().unwrap();
        *last = last.wrapping_add(1).max(1);
        *last
    };
    open.insert(id, message.sender.clone());
    let oldest = open.keys().next().copied().filter(|_| open.len() > MOST);
    drop(open);
    if let Some(oldest) = oldest {
        close(oldest, EXPIRED);
    }
    notice["id"] = id.into();
    Some((id, notice))
}

fn close(id: u32, why: u32) {
    if let Some(sender) = OPEN.lock().unwrap().remove(&id) {
        tell_app(&sender, "NotificationClosed", &[Word::Number(id), Word::Number(why)]);
    }
}

fn tell_app(sender: &str, member: &str, words: &[Word]) {
    if let Some(bus) = BUS.lock().unwrap().as_ref() {
        bus.signal(sender, PLACE, NAME, member, words);
    }
}

/// The user chose something in a message. `action` is a name that the app gave.
pub fn act(id: u64, action: &str) -> Answer<Value> {
    let sender = OPEN.lock().unwrap().get(&(id as u32)).cloned().ok_or("This message is no longer open")?;
    tell_app(&sender, "ActionInvoked", &[Word::Number(id as u32), Word::Text(action)]);
    Ok(Value::Null)
}

/// The page forgets a message, because the user sent it away or its time is over.
pub fn forget(id: u64, is_expired: bool) -> Answer<Value> {
    close(id as u32, if is_expired { EXPIRED } else { DISMISSED });
    Ok(Value::Null)
}

/* ---------- What is in a message ---------- */

/// The parts of a "Notify" call, as far as the page needs them.
fn describe(body: &[Data]) -> Option<Value> {
    let [app, _, icon, title, text, actions, hints, time] = body else { return None };
    let short = |text: &str, most: usize| text.chars().filter(|letter| !letter.is_control() || *letter == '\n').take(most).collect::<String>();
    let actions: Vec<Value> = actions.list().chunks_exact(2).take(8)
        .filter_map(|pair| Some(json!([short(pair[0].text()?, 200), short(pair[1].text()?, 60)]))).collect();
    let hint = |name: &str| hints.get(name).and_then(Data::text).unwrap_or_default();
    let is_set = |name: &str| hints.get(name).and_then(Data::number).unwrap_or(0) != 0;
    // The order in which the standard wants the pictures to be used.
    let raw = ["image-data", "image_data", "icon_data"].iter().find_map(|name| hints.get(name)).and_then(read_dots);
    let path = [hint("image-path"), hint("image_path"), icon.text()?].into_iter().find(|name| !name.is_empty());
    Some(json!({
        "app": short(app.text()?, 80),
        "desktop": short(hint("desktop-entry"), 120),
        "title": short(title.text()?, 200),
        "text": short(&plain(text.text()?), 1000),
        "actions": actions,
        "urgent": hints.get("urgency").and_then(Data::number) == Some(2),
        "quiet": hints.get("urgency").and_then(Data::number) == Some(0) || is_set("suppress-sound"),
        "passing": is_set("transient"),
        // Below zero: as long as the settings say. Zero: until the user has seen it.
        "time": time.number()?,
        "dots": raw,
        "picture": path.and_then(find_picture),
    }))
}

/// Without the marks for bold and links that some apps write.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        plain.push_str(&rest[..at]);
        let inside = &rest[at + 1..];
        let name: String = inside.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).collect();
        match inside.find('>').filter(|_| ["a", "b", "br", "i", "img", "p", "span", "u"].contains(&name.to_ascii_lowercase().as_str())) {
            Some(end) => {
                if name.eq_ignore_ascii_case("br") {
                    plain.push('\n');
                }
                rest = &inside[end + 1..];
            }
            None => {
                plain.push('<');
                rest = inside;
            }
        }
    }
    plain.push_str(rest);
    let signs = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&#39;", "'"), ("&nbsp;", " "), ("&amp;", "&")];
    signs.iter().fold(plain, |text, (code, sign)| text.replace(code, sign)).trim().to_owned()
}

/// A picture that came with the message, in dots, made small: red, green, blue and how much is seen.
fn read_dots(data: &Data) -> Option<Value> {
    let [width, height, row, _, bits, parts, Data::Bytes(bytes)] = data.list() else { return None };
    let number = |data: &Data| data.number().and_then(|number| usize::try_from(number).ok());
    let (width, height, row, parts) = (number(width)?, number(height)?, number(row)?, number(parts)?);
    let is_good = (1..=4096).contains(&width) && (1..=4096).contains(&height) && (3..=4).contains(&parts) && number(bits)? == 8;
    if !is_good || row < width * parts {
        return None;
    }
    // An app can say any number for the length of a row.
    if bytes.len() < row.checked_mul(height - 1)?.checked_add(width * parts)? {
        return None;
    }
    let factor = (LARGEST_SIDE as f64 / width.max(height) as f64).min(1.0);
    let small = |side: usize| ((side as f64 * factor).round() as usize).max(1);
    let (wide, high) = (small(width), small(height));
    let mut dots = Vec::with_capacity(wide * high * 4);
    for y in 0..high {
        for x in 0..wide {
            // The average of all dots that become one.
            let columns = x * width / wide..((x + 1) * width / wide).max(x * width / wide + 1);
            let (mut sum, mut count) = ([0usize; 4], 0);
            for line in y * height / high..((y + 1) * height / high).max(y * height / high + 1) {
                for column in columns.clone() {
                    let dot = bytes.get(line * row + column * parts..)?.get(..parts)?;
                    (0..4).for_each(|at| sum[at] += usize::from(*dot.get(at).unwrap_or(&255)));
                    count += 1;
                }
            }
            dots.extend(sum.map(|part| (part / count) as u8));
        }
    }
    Some(json!({ "width": wide, "height": high, "data": base64(&dots) }))
}

/// A picture by its path or by the name of an icon, as an address that the page can draw.
fn find_picture(name: &str) -> Option<String> {
    let path = name.strip_prefix("file://").unwrap_or(name);
    let path = if path.starts_with('/') { PathBuf::from(path) } else { find_icon(path)? };
    let mut bytes = Vec::new();
    let file = std::fs::File::open(&path).ok().filter(|file| file.metadata().is_ok_and(|about| about.is_file() && about.len() < 3_000_000))?;
    file.take(3_000_000).read_to_end(&mut bytes).ok()?;
    let kind = kind_of(&bytes)?;
    Some(format!("data:{kind};base64,{}", base64(&bytes)))
}

/// The icon of an app, for a drawing of the page. It can only be in the folders where those are.
pub fn icon(path: &str) -> Answer<Value> {
    let path = std::fs::canonicalize(path).map_err(|_| "This picture does not exist")?;
    let folders = [home(), "/usr/share".into(), "/usr/local/share".into(), "/var/lib/flatpak".into(), "/usr/lib/universal-os".into()];
    if !folders.iter().any(|folder| path.starts_with(folder)) {
        return Err("This picture does not exist".into());
    }
    Ok(path.to_str().and_then(find_picture).into())
}

fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    let start = &bytes[..bytes.len().min(300)];
    Some(match start {
        _ if start.starts_with(b"\x89PNG\r\n\x1a\n") => "image/png",
        _ if start.starts_with(b"\xff\xd8\xff") => "image/jpeg",
        _ if start.starts_with(b"GIF8") => "image/gif",
        _ if start.starts_with(b"RIFF") && start.get(8..12) == Some(b"WEBP") => "image/webp",
        _ if String::from_utf8_lossy(start).contains("<svg") || start.starts_with(b"<?xml") => "image/svg+xml",
        _ => return None,
    })
}

fn find_icon(name: &str) -> Option<PathBuf> {
    // Not a way into another folder.
    let good = |letter: u8| letter.is_ascii_alphanumeric() || b"-_.+".contains(&letter);
    if name.is_empty() || name.len() > 200 || name.starts_with('.') || !name.bytes().all(good) {
        return None;
    }
    let data = [
        home().join(".local/share"), home().join(".local/share/flatpak/exports/share"), "/var/lib/flatpak/exports/share".into(),
        "/usr/local/share".into(), "/usr/share".into(),
    ];
    let sizes = ["scalable", "128x128", "256x256", "64x64", "96x96", "48x48", "512x512", "32x32"];
    let themed = |folder: &Path| -> Option<PathBuf> {
        let files = sizes.iter().map(|size| folder.join(format!("icons/hicolor/{size}/apps/{name}.{}", if *size == "scalable" { "svg" } else { "png" })));
        files.chain(["png", "svg"].map(|kind| folder.join(format!("pixmaps/{name}.{kind}")))).find(|path| path.is_file())
    };
    data.iter().find_map(|folder| themed(folder))
}

const ABOUT: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node><interface name="org.freedesktop.Notifications">
<method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="a{sv}" direction="in"/><arg type="i" direction="in"/><arg type="u" direction="out"/></method>
<method name="CloseNotification"><arg type="u" direction="in"/></method>
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<method name="GetServerInformation"><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/></method>
<signal name="NotificationClosed"><arg type="u"/><arg type="u"/></signal>
<signal name="ActionInvoked"><arg type="u"/><arg type="s"/></signal>
</interface></node>"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Data {
        Data::Text(text.into())
    }

    fn pair(name: &str, value: Data) -> Data {
        Data::List(vec![text(name), value])
    }

    fn body(hints: Vec<Data>) -> Vec<Data> {
        let actions = Data::List(vec![text("default"), text("Open"), text("reply"), text("Reply"), text("alone")]);
        vec![text("Mail"), Data::Number(0), text(""), text("Hello\0\u{1b}"), text("<b>Hi</b> &amp; <a href=\"x\">you</a>, 1 < 2"), actions, Data::List(hints), Data::Number(-1)]
    }

    #[test]
    fn a_message_is_read_for_the_page() {
        let hints = vec![pair("urgency", Data::Number(2)), pair("desktop-entry", text("org.example.Mail")), pair("transient", Data::Number(1))];
        let notice = describe(&body(hints)).unwrap();
        assert_eq!(notice["title"], "Hello");
        assert_eq!(notice["text"], "Hi & you, 1 < 2");
        assert_eq!(notice["actions"], json!([["default", "Open"], ["reply", "Reply"]]));
        assert_eq!((&notice["urgent"], &notice["passing"], &notice["desktop"]), (&json!(true), &json!(true), &json!("org.example.Mail")));
        assert!(describe(&body(Vec::new())[..7]).is_none());
    }

    #[test]
    fn pictures_in_messages_are_checked_and_made_small() {
        let numbers = |list: [i64; 6]| list.map(Data::Number).into_iter();
        let picture = |list: [i64; 6], size: usize| Data::List(numbers(list).chain([Data::Bytes(vec![7; size])]).collect());
        let good = read_dots(&picture([256, 128, 768, 0, 8, 3], 768 * 128)).unwrap();
        assert_eq!((&good["width"], &good["height"]), (&json!(128), &json!(64)));
        for bad in [[256, 128, 768, 0, 8, 3], [-1, 1, 4, 1, 8, 4], [1, 1, 1, 1, 8, 4], [1, 1, 4, 1, 16, 4], [i64::MAX, 2, 4, 1, 8, 4]] {
            assert!(read_dots(&picture(bad, 3)).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn icons_have_no_way_into_other_folders() {
        for name in ["../../etc/passwd", "", ".hidden", "a/b", "a b"] {
            assert!(find_icon(name).is_none());
        }
        assert_eq!(kind_of(b"root:x:0:0"), None);
        assert_eq!(kind_of(b"<svg xmlns=\"\">"), Some("image/svg+xml"));
        assert!(find_picture("/etc/passwd").is_none());
        assert!(icon("/etc/hostname").is_err() && icon("hostname").is_err());
    }

    #[test]
    fn a_picture_with_impossible_rows_is_refused() {
        for (height, row) in [(5, 1 << 62), (2, i64::MAX), (4096, i64::MAX / 4095), (3, i64::MAX - 1)] {
            let numbers = [1, height, row, 0, 8, 3].map(Data::Number).into_iter();
            let picture = Data::List(numbers.chain([Data::Bytes(vec![7; 3])]).collect());
            assert!(read_dots(&picture).is_none(), "{height} rows of {row}");
        }
    }
}
