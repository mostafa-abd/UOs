//! The accounts of the person, each with what it is used for. They are in a file that only the
//! person can read.
//!
//! Mail had accounts first, in a file of its own (mail/accounts.rs), and older versions of the
//! system know only that one. So it stays as it is and says what Mail uses, and this file knows the
//! rest. An account that is only in the file of Mail is taken over. One that is signed in to on a
//! website has no password, so older versions could not use it, and it is only here.

use super::dav::What;
use super::http::Url;
use crate::files::home;
use crate::mail::accounts::{self as mail, good_address, line_of, Server};
use crate::run::Answer;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

pub fn folder() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("uos-online-{}", std::process::id()));
    }
    home().join(".config/universal-os/accounts")
}

#[derive(Clone, PartialEq)]
pub enum Secret {
    Password(String),
    /// Signed in on a website: which one, and what brings new tokens.
    Website { provider: String, refresh: String },
}

/// Where the calendars or the contacts of an account are.
#[derive(Clone, Default, PartialEq)]
pub struct Place {
    /// What the person has seen and agreed to.
    pub server: String,
    pub homes: Vec<String>,
}

#[derive(Clone, PartialEq)]
pub struct Account {
    pub id: String,
    pub kind: String,
    /// The name of the person, for letters.
    pub name: String,
    pub address: String,
    /// The user name for calendars and contacts.
    pub user: String,
    pub secret: Secret,
    /// The servers for incoming and outgoing mail.
    pub mail: Option<(Server, Server)>,
    pub calendar: Option<Place>,
    pub contacts: Option<Place>,
    /// How notes go through it, "mail" or "cloud" (notes.rs), once that was chosen.
    pub notes: Option<String>,
    /// What is switched on: "mail", "calendar", "contacts", "notes".
    pub uses: Vec<String>,
    /// What was read, with everything that another version wrote.
    more: Value,
}

fn password_of(value: &Value) -> Option<String> {
    let password = value.as_str()?;
    (!password.is_empty() && password.len() <= 4000 && !password.contains(['\0', '\r', '\n'])).then(|| password.to_owned())
}

fn place_of(value: &Value) -> Answer<Option<Place>> {
    if !value.is_object() {
        return Ok(None);
    }
    let server = Url::parse(value["server"].as_str().unwrap_or_default())?.show();
    let homes = value["homes"].as_array().into_iter().flatten().filter_map(|home| Some(Url::parse(home.as_str()?).ok()?.show())).collect();
    Ok(Some(Place { server, homes }))
}

impl Account {
    pub fn read(value: &Value) -> Answer<Account> {
        let address = line_of(&value["address"], 254)?;
        let mail = if value["imap"].is_object() { Some((Server::read(&value["imap"])?, Server::read(&value["smtp"])?)) } else { None };
        if mail.is_some() || !address.is_empty() {
            good_address(&address)?;
        }
        let secret = match (password_of(&value["password"]), value["website"].as_str(), password_of(&value["refresh"])) {
            (_, Some(provider), Some(refresh)) => Secret::Website { provider: provider.to_owned(), refresh },
            (Some(password), ..) => Secret::Password(password),
            _ => return Err("The password is missing or cannot be used".into()),
        };
        let user = Some(line_of(&value["user"], 254)?).filter(|user| !user.is_empty()).unwrap_or_else(|| address.clone());
        let id = line_of(&value["id"], 300)?;
        let uses = value["uses"].as_array().into_iter().flatten().filter_map(Value::as_str);
        Ok(Account {
            id: if id.is_empty() { address.clone() } else { id },
            kind: line_of(&value["kind"], 40)?,
            name: line_of(&value["name"], 100)?,
            address,
            user,
            secret,
            mail,
            calendar: place_of(&value["calendar"])?,
            contacts: place_of(&value["contacts"])?,
            notes: ["mail", "cloud"].into_iter().find(|way| value["notes"] == **way).map(str::to_owned),
            uses: ["mail", "calendar", "contacts", "notes"].into_iter().filter(|use_| uses.clone().any(|own| own == *use_)).map(str::to_owned).collect(),
            more: value.clone(),
        })
    }

    pub fn place(&self, what: What) -> Option<&Place> {
        if what == What::Calendar { self.calendar.as_ref() } else { self.contacts.as_ref() }
    }

    pub fn place_mut(&mut self, what: What) -> &mut Option<Place> {
        if what == What::Calendar { &mut self.calendar } else { &mut self.contacts }
    }

    pub fn is_on(&self, what: &str) -> bool {
        self.uses.iter().any(|own| own == what)
    }

    pub fn can(&self, what: &str) -> bool {
        match what {
            "mail" => self.mail.is_some(),
            "calendar" => self.calendar.is_some(),
            "notes" => self.notes.is_some(),
            _ => self.contacts.is_some(),
        }
    }

    pub fn switch(&mut self, what: &str, on: bool) {
        self.uses.retain(|own| own != what);
        if on {
            self.uses.push(what.to_owned());
        }
    }

    /// What the page may know. No password and no token goes back to it.
    pub fn show(&self) -> Value {
        let server = |place: &Option<Place>| place.as_ref().and_then(|place| Url::parse(&place.server).ok()).map(|url| url.host);
        let can: Vec<&str> = ["mail", "calendar", "contacts"].into_iter().filter(|what| self.can(what)).collect();
        json!({
            "id": self.id, "kind": self.kind, "name": self.name, "address": self.address, "user": self.user, "uses": self.uses, "can": can,
            "ways": super::notes::ways(self), "notes": self.notes.as_ref().filter(|_| self.is_on("notes")),
            "website": matches!(self.secret, Secret::Website { .. }),
            "imap": self.mail.as_ref().map(|(imap, _)| imap.show()), "smtp": self.mail.as_ref().map(|(_, smtp)| smtp.show()),
            "server": server(&self.calendar).or_else(|| server(&self.contacts)),
            "places": { "calendar": self.calendar.as_ref().map(|place| &place.server), "contacts": self.contacts.as_ref().map(|place| &place.server) },
        })
    }

    fn write(&self) -> Value {
        let mut value = if self.more.is_object() { self.more.clone() } else { json!({}) };
        for key in ["password", "website", "refresh"] {
            value.as_object_mut().expect("it was made above").remove(key);
        }
        let place = |place: &Option<Place>| place.as_ref().map(|place| json!({ "server": place.server, "homes": place.homes }));
        let own = json!({
            "id": self.id, "kind": self.kind, "name": self.name, "address": self.address, "user": self.user, "uses": self.uses,
            "imap": self.mail.as_ref().map(|(imap, _)| imap.show()), "smtp": self.mail.as_ref().map(|(_, smtp)| smtp.show()),
            "calendar": place(&self.calendar), "contacts": place(&self.contacts), "notes": self.notes,
        });
        for (key, part) in own.as_object().into_iter().flatten() {
            value[key] = part.clone();
        }
        match &self.secret {
            Secret::Password(password) => value["password"] = password.clone().into(),
            Secret::Website { provider, refresh } => {
                value["website"] = provider.clone().into();
                value["refresh"] = refresh.clone().into();
            }
        }
        value
    }

    /// The same account as Mail knows it.
    pub fn for_mail(&self) -> Option<mail::Account> {
        let (imap, smtp) = self.mail.clone()?;
        let (password, website) = match &self.secret {
            Secret::Password(password) => (password.clone(), None),
            Secret::Website { .. } => (String::new(), Some(self.id.clone())),
        };
        Some(mail::Account { name: self.name.clone(), address: self.address.clone(), password, website, imap, smtp })
    }

    fn from_mail(account: &mail::Account) -> Account {
        Account {
            id: account.address.clone(),
            kind: kind_of(&account.imap.host).into(),
            name: account.name.clone(),
            address: account.address.clone(),
            user: account.address.clone(),
            secret: Secret::Password(account.password.clone()),
            mail: Some((account.imap.clone(), account.smtp.clone())),
            calendar: None,
            contacts: None,
            notes: None,
            uses: vec!["mail".into()],
            more: Value::Null,
        }
    }
}

/// The provider behind a mail server, for its name on the page.
fn kind_of(host: &str) -> &'static str {
    match host {
        "imap.gmail.com" => "google",
        "imap.mail.me.com" => "apple",
        "imap.mail.yahoo.com" => "yahoo",
        "imap.aol.com" => "aol",
        "imap.fastmail.com" => "fastmail",
        _ => "other",
    }
}

fn file() -> PathBuf {
    folder().join("accounts.json")
}

fn entries() -> Vec<Value> {
    let text = fs::read_to_string(file()).unwrap_or_default();
    serde_json::from_str::<Vec<Value>>(&text).unwrap_or_default()
}

/// Whether there are entries of a newer version, about which nothing is known here.
pub fn has_strange() -> bool {
    entries().iter().any(|value| Account::read(value).is_err())
}

/// Both files together. What Mail says about its accounts counts, because an older version of the
/// system may have changed it since.
pub fn load() -> Vec<Account> {
    merge(entries().iter().filter_map(|value| Account::read(value).ok()).collect(), &mail::load())
}

fn merge(mut list: Vec<Account>, letters: &[mail::Account]) -> Vec<Account> {
    for account in &mut list {
        if matches!(account.secret, Secret::Website { .. }) || account.mail.is_none() {
            continue;
        }
        let known = letters.iter().find(|own| own.address == account.address);
        account.switch("mail", known.is_some());
        if let Some(known) = known {
            account.name.clone_from(&known.name);
            account.mail = Some((known.imap.clone(), known.smtp.clone()));
        }
    }
    for known in letters {
        if !list.iter().any(|own| own.address == known.address && own.mail.is_some()) {
            let mut account = Account::from_mail(known);
            // The same address can be the name of an account without mail.
            if list.iter().any(|own| own.id == account.id) {
                account.id = format!("mail {}", account.id);
            }
            list.push(account);
        }
    }
    list
}

/// Writes this file. The one of Mail is written by Mail. Entries that this version does not
/// understand come from a newer one, and stay.
pub fn save(list: &[Account]) -> Answer<()> {
    let strange = entries().into_iter().filter(|value| Account::read(value).is_err());
    let all: Vec<Value> = list.iter().map(Account::write).chain(strange).collect();
    super::store::prepare(&folder())?;
    if all.is_empty() {
        return match fs::remove_file(file()) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!("The account was not removed: {error}")),
            _ => Ok(()),
        };
    }
    super::store::write_private(&file(), &Value::from(all).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(host: &str) -> Value {
        json!({ "host": host, "port": 993, "starttls": false, "user": "sam" })
    }

    fn letters() -> Vec<mail::Account> {
        let value = json!({ "name": "Sam", "address": "sam@example.com", "password": "new", "imap": server("imap.example.com"), "smtp": server("smtp.example.com") });
        vec![mail::Account::read(&value).unwrap()]
    }

    fn full() -> Value {
        json!({ "id": "sam@example.com", "kind": "other", "name": "S", "address": "sam@example.com", "password": "old", "uses": ["mail", "calendar"],
            "imap": server("old.example.com"), "smtp": server("smtp.example.com"), "calendar": { "server": "https://dav.example.com", "homes": [] }, "later": 5 })
    }

    #[test]
    fn accounts_of_mail_are_taken_over() {
        let list = merge(Vec::new(), &letters());
        assert_eq!((list[0].id.as_str(), list[0].uses.clone(), list[0].can("calendar")), ("sam@example.com", vec!["mail".to_owned()], false));
        assert!(list[0].for_mail().unwrap() == letters()[0]);
    }

    #[test]
    fn what_an_older_version_did_to_mail_counts() {
        let list = merge(vec![Account::read(&full()).unwrap()], &letters());
        assert_eq!((list.len(), list[0].name.as_str(), list[0].mail.as_ref().unwrap().0.host.as_str()), (1, "Sam", "imap.example.com"));
        // It was removed there: only Mail is switched off, and nothing else is lost.
        let list = merge(vec![Account::read(&full()).unwrap()], &[]);
        assert_eq!((list[0].uses.clone(), list[0].can("mail")), (vec!["calendar".to_owned()], true));
        // A server for calendars can have the same user name.
        let mut only = full();
        only["imap"] = Value::Null;
        let list = merge(vec![Account::read(&only).unwrap()], &letters());
        assert_eq!((list.len(), list[1].id.as_str()), (2, "mail sam@example.com"));
    }

    #[test]
    fn nothing_secret_goes_to_the_page_and_nothing_is_lost() {
        let account = Account::read(&full()).unwrap();
        assert!(!account.show().to_string().contains("old\""));
        assert_eq!((account.write()["later"].clone(), account.write()["password"].clone()), (json!(5), json!("old")));
        let mut other = full();
        other["website"] = "google".into();
        other["refresh"] = "token".into();
        let other = Account::read(&other).unwrap();
        assert!(!other.show().to_string().contains("token") && other.write()["password"].is_null());
        assert!(other.for_mail().unwrap().website.is_some());
        for (key, value) in [("password", json!("a\r\nb")), ("address", json!("nobody")), ("calendar", json!({ "server": "http://a.b" })), ("name", json!("a\u{0}"))] {
            let mut bad = full();
            bad[key] = value;
            assert!(Account::read(&bad).is_err(), "{key}");
        }
    }
}
