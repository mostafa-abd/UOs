//! The accounts of the person at mail providers, clouds and servers of their own. An account is added
//! once, and Mail, Calendar and Contacts use it. The work is done in the process of Mail
//! (service.rs), because it has the passwords already and sees no files but its own. This part runs
//! in the bridge: it finds servers by their names, opens the browser, and says when it is time.

pub mod accounts;
pub mod dav;
mod http;
pub mod notes;
pub mod oauth;
pub mod service;
pub mod store;
#[cfg(test)]
mod tests;
mod xml;

use crate::mail::{self, accounts::good_address};
use crate::run::{run, Answer};
use crate::{app_updates, apps};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{json, Value};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, SystemTime};

fn random_bytes() -> [u8; 32] {
    let mut bytes = [0; 32];
    SystemRandom::new().fill(&mut bytes).expect("the system gives random numbers");
    bytes
}

/// A name that nobody else has.
fn random() -> String {
    random_bytes()[..16].iter().map(|byte| format!("{byte:02x}")).collect()
}

/* ---------- Finding ---------- */

/// Providers whose servers for calendars and contacts are known. Google takes no password there.
const KNOWN: &[(&str, &str, &str)] = &[
    ("apple", "caldav.icloud.com", "contacts.icloud.com"),
    ("yahoo", "caldav.calendar.yahoo.com", "carddav.address.yahoo.com"),
    ("aol", "caldav.aol.com", "carddav.aol.com"),
    ("fastmail", "caldav.fastmail.com", "carddav.fastmail.com"),
    ("mailbox.org", "dav.mailbox.org", "dav.mailbox.org"),
    ("posteo.de", "posteo.de:8443", "posteo.de:8443"),
    ("gmx.net", "caldav.gmx.net", "carddav.gmx.net"),
    ("gmx.de", "caldav.gmx.net", "carddav.gmx.net"),
    ("web.de", "caldav.web.de", "carddav.web.de"),
];

/// "dav.example.org" or "dav.example.org:8443" from what resolvectl writes about a service. A dot
/// alone says that there is none.
fn service_host(answer: &str) -> Option<String> {
    let mut parts = answer.lines().find_map(|line| line.split(" SRV ").nth(1))?.split_whitespace().skip(2);
    let port: u16 = parts.next()?.parse().ok()?;
    let host = parts.next()?.trim_end_matches('.').to_ascii_lowercase();
    let is_name = host.contains('.') && host.bytes().all(|letter| letter.is_ascii_alphanumeric() || b".-".contains(&letter));
    let url = http::Url::parse(&format!("https://{host}:{port}")).ok().filter(|_| is_name)?;
    Some(if port == 443 { url.host } else { format!("{}:{port}", url.host) })
}

fn service(kind: &str, domain: &str) -> Option<String> {
    let name = format!("_{kind}s._tcp.{domain}");
    service_host(&run("resolvectl", &["--legend=no", "--type=SRV", "query", &name], 10).ok()?)
}

/// { kind, imap, smtp, calendar, contacts } for an address, without telling anybody more than the
/// part after the @.
fn find(address: &str) -> Answer<Value> {
    let address = good_address(address.trim())?;
    let mut found = mail::servers(address)?;
    let domain = address.rsplit('@').next().unwrap_or_default().to_ascii_lowercase();
    let kind = found["kind"].as_str().unwrap_or_default().to_owned();
    if let Some((_, calendar, contacts)) = KNOWN.iter().find(|(name, ..)| *name == kind || *name == domain) {
        found["calendar"] = (*calendar).into();
        found["contacts"] = (*contacts).into();
    } else if !["google", "microsoft", "proton", "tuta"].contains(&kind.as_str()) {
        for (what, name) in [("calendar", "caldav"), ("contacts", "carddav")] {
            // Without an entry the server of the name itself may know, and it is only asked whether it does.
            let there = || mail::ask("online.probe", &json!({ "server": domain, "what": what })).ok().filter(|there| *there == true).map(|_| domain.clone());
            found[what] = service(name, &domain).or_else(there).into();
        }
    }
    Ok(found)
}

/* ---------- The time ---------- */

const OFTEN: Duration = Duration::from_secs(15 * 60);
/// Where every byte costs something.
const SELDOM: Duration = Duration::from_secs(2 * 60 * 60);
const FIRST: Duration = Duration::from_secs(25);
const RETRY: Duration = Duration::from_secs(60);

struct Clock {
    asleep: bool,
    last: Option<SystemTime>,
    failed: u32,
}

static CLOCK: Mutex<Clock> = Mutex::new(Clock { asleep: false, last: None, failed: 0 });
static WAKE: Condvar = Condvar::new();

/// Nothing is fetched while the display is off.
pub fn pause(asleep: bool) {
    let mut clock = CLOCK.lock().unwrap();
    clock.asleep = asleep;
    clock.failed = 0;
    WAKE.notify_all();
}

/// The computer slept, and waiting stood still meanwhile. The time is looked at anew.
pub fn woke() {
    CLOCK.lock().unwrap().failed = 0;
    WAKE.notify_all();
}

/// How long to wait. None means until something happens. `metered` is None without the internet.
fn next(clock: &Clock, has_books: bool, metered: Option<bool>, now: SystemTime) -> Option<Duration> {
    if clock.asleep || !has_books {
        return None;
    }
    let Some(metered) = metered else { return Some(if clock.failed < 5 { RETRY } else { OFTEN }) };
    let pause = if metered { SELDOM } else { OFTEN };
    // A clock that was set back must not stop this for years.
    let since = clock.last.map_or(pause, |last| now.duration_since(last).unwrap_or(pause));
    Some(pause.saturating_sub(since))
}

fn has_books() -> bool {
    accounts::load().iter().any(|account| ["calendar", "contacts", "notes"].iter().any(|what| account.is_on(what)))
}

/// Runs for as long as the desktop does.
pub fn keep() {
    std::thread::sleep(FIRST);
    loop {
        let has_books = has_books();
        let metered = if has_books && !CLOCK.lock().unwrap().asleep { app_updates::network() } else { None };
        let clock = CLOCK.lock().unwrap();
        match next(&clock, has_books, metered, SystemTime::now()) {
            None => drop(WAKE.wait(clock).unwrap()),
            Some(pause) if pause.is_zero() => {
                drop(clock);
                let _ = mail::ask("online.sync", &json!({ "automatic": true }));
                let mut clock = CLOCK.lock().unwrap();
                clock.last = Some(SystemTime::now());
                clock.failed = 0;
            }
            Some(pause) => {
                let (mut clock, _) = WAKE.wait_timeout(clock, pause).unwrap();
                clock.failed += u32::from(metered.is_none());
            }
        }
    }
}

/* ---------- Requests ---------- */

pub fn call(name: &str, about: &Value) -> Answer<Value> {
    match name {
        // Without an account nothing has to run.
        "online.accounts" | "online.books" if accounts::load().is_empty() => Ok(json!([])),
        "online.notes" if accounts::load().is_empty() => Ok(Value::Null),
        "online.known" => Ok(oauth::known()),
        "online.find" => find(about["address"].as_str().unwrap_or_default()),
        "online.visit" => {
            let answer = mail::ask(name, about)?;
            let page = answer["page"].as_str().filter(|page| oauth::is_page(page)).ok_or("The website was not opened")?;
            apps::open_page(page)
        }
        "online.add" | "online.use" | "online.use-notes" | "online.remove" => {
            let answer = mail::ask(name, about);
            // There can be something to do now.
            WAKE.notify_all();
            answer
        }
        "online.accounts" | "online.books" | "online.leave" | "online.put" | "online.delete" | "online.sync" | "online.notes" | "online.put-note" | "online.delete-note" => mail::ask(name, about),
        _ => Err("Unknown request".into()),
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn services_are_found_by_name() {
        assert_eq!(service_host("_caldavs._tcp.fastmail.com IN SRV 0 1 443 caldav.fastmail.com -- link: eth0"), Some("caldav.fastmail.com".into()));
        assert_eq!(service_host("_carddavs._tcp.example.org IN SRV 0 1 8443 DAV.example.org. -- link: eth0"), Some("dav.example.org:8443".into()));
        for answer in ["", "x IN SRV 0 0 0 .", "x IN SRV 0 1 443 a/b.c", "x IN SRV 0 1 443 localhost"] {
            assert_eq!(service_host(answer), None, "{answer}");
        }
    }

    #[test]
    fn nothing_is_fetched_too_often() {
        let now = SystemTime::now();
        let clock = |asleep, ago: Option<u64>, failed| Clock { asleep, last: ago.map(|ago| now - Duration::from_secs(ago)), failed };
        assert_eq!(next(&clock(true, None, 0), true, Some(false), now), None);
        assert_eq!(next(&clock(false, None, 0), false, Some(false), now), None);
        assert_eq!(next(&clock(false, None, 0), true, Some(false), now), Some(Duration::ZERO));
        assert_eq!(next(&clock(false, Some(600), 0), true, Some(false), now), Some(Duration::from_secs(300)));
        assert_eq!(next(&clock(false, Some(3600), 0), true, Some(true), now), Some(Duration::from_secs(3600)));
        assert_eq!((next(&clock(false, None, 0), true, None, now), next(&clock(false, None, 9), true, None, now)), (Some(RETRY), Some(OFTEN)));
        let future = Clock { last: Some(now + Duration::from_secs(90_000)), ..clock(false, None, 0) };
        assert_eq!(next(&future, true, Some(false), now), Some(Duration::ZERO));
    }
}
