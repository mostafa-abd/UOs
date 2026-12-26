//! Every password that is saved for the person, in one list: of Wi-Fi networks, of web pages in
//! Brave, of our own apps and of others. The list has only names. A password itself is given to
//! the page after the password or the PIN of the account, and for the next two minutes.

use crate::files::why;
use crate::network::links;
use crate::run::Answer;
use crate::secrets::{self, brave};
use crate::{backup, clipboard, engine, mail, owner, remote, servers};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const OPEN_FOR: Duration = Duration::from_secs(120);
/// The page asks for the password then.
const ASK: &str = "password";

static PROVEN: Mutex<Option<Instant>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    /// One test is on an installed system.
    pub static INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn is_proven() -> bool {
    #[cfg(test)]
    if INSTALLED.get() {
        return false;
    }
    !owner::is_installed() || PROVEN.lock().unwrap().is_some_and(|since| since.elapsed() < OPEN_FOR)
}

/// Before anything secret goes to the page.
pub fn gate() -> Answer<()> {
    if is_proven() { Ok(()) } else { Err(ASK.into()) }
}

/// When the screen is locked.
pub fn close() {
    *PROVEN.lock().unwrap() = None;
}

fn prove(password: &str) -> Answer<()> {
    crate::socket::ask(owner::KEEPER, &json!({ "ask": "prove", "password": password }), |_| ())?;
    *PROVEN.lock().unwrap() = Some(Instant::now());
    Ok(())
}

fn list() -> Value {
    let networks = links::list().unwrap_or_default();
    let networks: Vec<Value> = networks.as_array().into_iter().flatten().filter(|link| link["kind"] == "wifi")
        .map(|link| json!({ "id": link["id"], "name": link["name"] })).collect();
    let (apps, closed) = match secrets::with(|store| {
        let others = store.items.iter().filter(|item| !item.is_brave);
        Ok(others.map(|item| json!({ "id": item.id.to_string(), "name": item.label, "made": item.made })).collect::<Vec<_>>())
    }) {
        Ok(apps) => (apps, None),
        Err(reason) => (Vec::new(), Some(json!({ "why": reason, "old": reason == secrets::CLOSED }))),
    };
    let mut own = mail::passwords();
    own.extend(servers::passwords().into_iter().map(|(id, name)| json!({ "kind": "server", "id": id, "name": name })));
    own.extend(backup::password().map(|_| json!({ "kind": "backup", "id": "", "name": "" })));
    own.extend(remote::password().map(|_| json!({ "kind": "screen", "id": "", "name": "" })));
    json!({ "networks": networks, "web": brave::list(), "apps": apps, "own": own, "closed": closed, "offers": engine::offers_passwords(), "open": is_proven() })
}

fn show(kind: &str, id: &str) -> Answer<Value> {
    gate()?;
    let gone = "This password is not there any more";
    let text = match kind {
        "network" => return links::secret(id).map(|found| found["password"].clone()),
        "web" => brave::password(id, &secrets::browser_keys()?).ok_or("This password cannot be read. Look at it in Brave")?,
        "app" => {
            let id: u64 = id.parse().map_err(|_| gone)?;
            let secret = secrets::with(|store| Ok(store.item(id, false).map(|item| item.secret.clone())))?.ok_or(gone)?;
            String::from_utf8(secret).ok().filter(|text| !text.contains('\0')).ok_or("This is a key for the app, and no text")?
        }
        "mail" => mail::password(id).ok_or(gone)?,
        "server" => servers::password(id.parse().map_err(|_| gone)?).ok_or(gone)?,
        "backup" => backup::password().ok_or(gone)?,
        "screen" => remote::password().ok_or(gone)?,
        _ => return Err("Unknown request".into()),
    };
    Ok(text.into())
}

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let text = |at: usize| args.get(at).and_then(Value::as_str).unwrap_or_default();
    let done = |()| Value::Null;
    match name {
        "passwords.list" => Ok(list()),
        "passwords.prove" => prove(text(0)).map(done),
        "passwords.show" => show(text(0), text(1)),
        // It never passes the history of the clipboard.
        "passwords.copy" => show(text(0), text(1)).and_then(|found| clipboard::put_secret(found.as_str().unwrap_or_default())).map(done),
        "passwords.forget" => {
            gate()?;
            let id = text(0).parse().map_err(|_| "Unknown request")?;
            secrets::with(|store| if store.item(id, false).is_some() { store.remove(id) } else { Ok(()) }).map(done)
        }
        "passwords.old" => secrets::open_with(text(0)).map(done),
        "passwords.anew" => secrets::begin_anew().map(done),
        "passwords.offer" => engine::offer_passwords(args.first() == Some(&Value::Bool(true))).map_err(why).map(done),
        _ => Err(format!("Unknown request: {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_places_are_looked_at() {
        assert_eq!(show("nothing", ""), Err("Unknown request".into()));
        assert!(show("web", "../../etc/0/1").is_err() && show("server", "x").is_err());
    }
}
