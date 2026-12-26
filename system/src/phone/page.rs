//! A small page for devices without any app. It opens with a link or a picture that a camera
//! reads, offers files, and takes some. It belongs to the first device that opens it, and closes
//! by itself.
//!
//! Browsers warn about a page whose key nobody vouches for, so this one goes without encryption.
//! It says so, here and in the app.

use super::http::{encode, words, Head, Http};
use super::hub::{Hub, Network};
use super::nearby::kind_of;
use super::transfer::{copy, outgoing, room, Outgoing};
use crate::mail::letter::clean_name;
use crate::run::Answer;
use serde_json::{json, Value};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const PORT: u16 = 53318;
/// Without a visit it closes.
const OPEN: Duration = Duration::from_secs(600);
/// How a device without any app is called.
const VISITOR: &str = "a browser";
const HTML: &str = include_str!("page.html");
const RULES: &str = "Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\n";

pub struct Page {
    secret: String,
    address: String,
    files: Vec<Outgoing>,
    visitor: Option<IpAddr>,
    until: Instant,
}

impl Page {
    fn view(&self) -> Value {
        json!({
            "address": self.address, "visited": self.visitor.is_some(),
            "files": self.files.iter().map(|file| json!({ "name": file.name, "size": file.size })).collect::<Vec<_>>(),
        })
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn size_of_file(bytes: u64) -> String {
    match bytes {
        0..1_000_000 => format!("{} KB", bytes.div_ceil(1000)),
        1_000_000..1_000_000_000 => format!("{:.1} MB", bytes as f64 / 1e6),
        _ => format!("{:.2} GB", bytes as f64 / 1e9),
    }
}

/// The network in which a phone finds this computer most likely.
fn best(networks: Vec<Network>) -> Option<Network> {
    let rank = |network: &Network| ["hotspot", "wifi", "wired"].iter().position(|kind| *kind == network.kind).unwrap_or(9);
    networks.into_iter().min_by_key(rank)
}

impl Hub {
    pub fn has_page(&self) -> bool {
        self.page.lock().unwrap().is_some()
    }

    /// Whether this process has something to do.
    pub fn is_needed(&self) -> bool {
        self.store().is_needed() || self.is_watched() || self.has_page() || self.networks_now().iter().any(|network| network.kind == "hotspot") || self.moves.lock().unwrap().iter().any(|moved| moved.is_moving())
    }

    pub fn open_page(self: &Arc<Self>, about: &Value) -> Answer<Value> {
        let files = if about["files"].as_array().is_some_and(|files| !files.is_empty()) { outgoing(about)? } else { Vec::new() };
        self.close_page();
        let open = || {
            let network = best(self.own_networks()).ok_or("First confirm that the current network is your own")?;
            let door = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).map_err(|_| "Another program on this computer is using the port of this page")?;
            Ok((network, door))
        };
        let (network, door) = open().inspect_err(|_: &String| self.drop_files(&files))?;
        let secret = super::keys::secret(8);
        let address = format!("http://{}:{PORT}/{secret}/", network.address);
        let page = Page { secret: secret.clone(), address, files, visitor: None, until: Instant::now() + OPEN };
        let view = page.view();
        *self.page.lock().unwrap() = Some(page);
        self.show("page", view.clone());
        let hub = Arc::clone(self);
        std::thread::spawn(move || hub.wait_for_visits(&door, &secret));
        Ok(view)
    }

    pub fn close_page(&self) {
        let page = self.page.lock().unwrap().take();
        if let Some(page) = page {
            self.drop_files(&page.files);
            self.show("page", Value::Null);
            // The thread of the page notices it and gives the port back.
            std::thread::sleep(Duration::from_millis(350));
        }
    }

    /// The page with this secret, if it is still open. Every visit keeps it open longer.
    fn with_page<T>(&self, secret: &str, work: impl FnOnce(&mut Page) -> T) -> Option<T> {
        self.page.lock().unwrap().as_mut().filter(|page| page.secret == secret).map(work)
    }

    /// While a file is on its way, the time without a visit does not begin.
    fn open_until(&self, secret: &str) -> Option<Instant> {
        let is_busy = self.moves.lock().unwrap().iter().any(|moved| moved.device == VISITOR && moved.is_moving());
        self.with_page(secret, |page| {
            page.until = if is_busy { Instant::now() + OPEN } else { page.until };
            page.until
        })
    }

    fn wait_for_visits(self: Arc<Self>, door: &TcpListener, secret: &str) {
        let _ = door.set_nonblocking(true);
        while let Some(until) = self.open_until(secret) {
            if until < Instant::now() {
                self.close_page();
                break;
            }
            let mut waiting = libc::pollfd { fd: door.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            unsafe { libc::poll(&mut waiting, 1, 250) };
            let Ok((socket, _)) = door.accept() else { continue };
            if self.may_come(&socket) {
                let (hub, secret) = (Arc::clone(&self), secret.to_owned());
                std::thread::spawn(move || {
                    let _ = hub.show_page(socket, &secret);
                });
            }
        }
    }

    fn show_page(&self, socket: TcpStream, secret: &str) -> Answer<()> {
        let from = socket.peer_addr().map_err(words)?.ip();
        let wait = Some(Duration::from_secs(30));
        socket.set_nonblocking(false).and_then(|()| socket.set_read_timeout(wait)).and_then(|()| socket.set_write_timeout(wait)).map_err(words)?;
        let mut http = Http::new(socket);
        let head = http.head().map_err(words)?;
        let inside = head.path().strip_prefix('/').and_then(|path| path.strip_prefix(secret)).map(str::to_owned);
        // Whoever comes second, or without the secret, finds nothing.
        let is_welcome = inside.is_some() && self.with_page(secret, |page| {
            let is_welcome = *page.visitor.get_or_insert(from) == from;
            page.until = if is_welcome { Instant::now() + OPEN } else { page.until };
            is_welcome
        }) == Some(true);
        let Some(inside) = inside.filter(|_| is_welcome) else {
            return http.answer(404, RULES, b"<!doctype html><title>Closed</title><p style=\"font:18px system-ui;padding:2em\">This page is closed. Open a new one on the computer.").map_err(words);
        };
        match (head.method(), inside.as_str()) {
            ("GET", "") => http.answer(200, &format!("{RULES}Refresh: 0; url=/{secret}/\r\n"), b""),
            ("GET", "/") => {
                let view = self.with_page(secret, |page| (page.view(), list(&page.files)));
                let Some((view, list)) = view else { return Ok(()) };
                self.show("page", view);
                http.answer(200, RULES, HTML.replace("NAME", &escape(&self.name())).replace("LIST", &list).as_bytes())
            }
            ("GET", path) if path.starts_with("/get/") => {
                let file = path["/get/".len()..].parse::<usize>().ok().and_then(|at| self.with_page(secret, |page| page.files.get(at).cloned()).flatten());
                return file.map_or(Ok(()), |file| self.give(&mut http, &file));
            }
            ("POST", "/up") => {
                let result = self.take_from_page(&mut http, &head);
                let (status, reason) = result.map_or_else(|reason| (500, reason), |()| (200, String::new()));
                http.answer(status, "Content-Type: text/plain; charset=utf-8\r\n", reason.as_bytes())
            }
            _ => http.answer(404, "", b""),
        }.map_err(words)
    }

    fn give(&self, http: &mut Http<TcpStream>, file: &Outgoing) -> Answer<()> {
        let mut from = std::fs::File::open(file.path(&self.folder)).map_err(words)?;
        let name = file.name.rsplit('/').next().unwrap_or_default();
        let fields = format!("Content-Type: {}\r\nContent-Disposition: attachment; filename*=UTF-8''{}\r\nX-Content-Type-Options: nosniff\r\n", kind_of(name), encode(name));
        let moved = self.begin_move(VISITOR, name, true, Some(file.size));
        let result = http.start_answer(200, &fields, file.size).map_err(words)
            .and_then(|()| copy(self, &moved, &mut from, &mut http.socket, file.size))
            .and_then(|_| http.socket.flush().map_err(words));
        moved.end(&result);
        self.changed();
        result
    }

    fn take_from_page(&self, http: &mut Http<TcpStream>, head: &Head) -> Answer<()> {
        let size = head.length().ok_or("The size is missing")?;
        if size.saturating_add(100 << 20) > room(&self.folder) {
            return Err("There is not enough space on the disk".into());
        }
        let name = clean_name(&head.asked("name"));
        let (file, path, mut to) = self.new_file()?;
        let moved = self.begin_move(VISITOR, if name.is_empty() { "File" } else { &name }, false, Some(size));
        let done = copy(self, &moved, &mut http.body(head, false), &mut to, size);
        let result = done.and_then(|done| if done == size { Ok(()) } else { Err("Only a part of it was delivered".into()) });
        if let Err(reason) = &result {
            let _ = std::fs::remove_file(path);
            moved.end(&Err(reason.clone()));
            self.changed();
        } else {
            self.hand_over(&moved, &file, VISITOR);
        }
        result
    }
}

fn list(files: &[Outgoing]) -> String {
    if files.is_empty() {
        return String::new();
    }
    let row = |(at, file): (usize, &Outgoing)| {
        format!("<a class=\"row\" href=\"get/{at}\" download><b>{}</b><small>{}</small><i>Get</i></a>", escape(&file.name), size_of_file(file.size))
    };
    format!("<h2>Files for you</h2><div class=\"card\">{}</div>", files.iter().enumerate().map(row).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_stays_open_while_a_file_is_on_its_way() {
        let one = super::super::tests::Computer::new("page-open");
        let past = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
        *one.hub.page.lock().unwrap() = Some(Page { secret: "s".into(), address: String::new(), files: Vec::new(), visitor: None, until: past });
        assert_eq!(one.hub.open_until("s"), Some(past));
        let moved = one.hub.begin_move(VISITOR, "Film.mp4", true, Some(5));
        assert!(one.hub.open_until("s").unwrap() > Instant::now() + OPEN / 2);
        // The visitor has some time for the next file too.
        moved.end(&Ok(()));
        assert!(one.hub.open_until("s").unwrap() > Instant::now() + OPEN / 2);
        assert_eq!(one.hub.open_until("other"), None);
    }
}
