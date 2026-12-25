//! The accounts of Mail, in one file that only the user can read: see SECURITY.md.

use crate::files::home;
use crate::run::Answer;
use rustls::pki_types::ServerName;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub host: String,
    pub port: u16,
    /// The connection starts without encryption and has to change to it before anything private.
    pub starttls: bool,
    pub user: String,
}

#[derive(Clone, PartialEq)]
pub struct Account {
    pub name: String,
    /// Also the id of the account.
    pub address: String,
    pub password: String,
    /// For an account that was signed in to on a website: where its tokens are, see online/oauth.rs.
    pub website: Option<String>,
    pub imap: Server,
    pub smtp: Server,
}

pub fn folder() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("uos-mail-{}", std::process::id()));
    }
    home().join(".config/universal-os/mail")
}

/// Text of the user for one line: no control characters, not too long.
pub fn line_of(value: &Value, longest: usize) -> Answer<String> {
    let text = value.as_str().unwrap_or_default().trim();
    if text.chars().count() > longest || text.chars().any(char::is_control) {
        return Err("This text cannot be used".into());
    }
    Ok(text.to_owned())
}

/// An address such as "name@example.com". Names with letters outside of ASCII need servers that
/// almost nobody has.
pub fn good_address(address: &str) -> Answer<&str> {
    let good = address.len() <= 254
        && address.split_once('@').is_some_and(|(name, host)| {
            !name.is_empty() && host.contains('.') && !host.starts_with(['.', '-']) && !host.ends_with(['.', '-']) && !host.contains("..")
                && host.bytes().all(|letter| letter.is_ascii_alphanumeric() || b".-".contains(&letter))
        })
        && address.bytes().all(|letter| letter.is_ascii_graphic() && !b"<>()[],;:\\\"".contains(&letter));
    if good { Ok(address) } else { Err(format!("\"{}\" is not a mail address", address.chars().take(60).collect::<String>())) }
}

impl Server {
    pub fn read(value: &Value) -> Answer<Server> {
        let host = line_of(&value["host"], 253)?.to_ascii_lowercase();
        ServerName::try_from(host.as_str()).map_err(|_| "This name of a server cannot be used")?;
        let port = value["port"].as_u64().and_then(|port| u16::try_from(port).ok()).filter(|port| *port > 0);
        Ok(Server {
            host,
            port: port.ok_or("This port cannot be used")?,
            starttls: value["starttls"].as_bool().unwrap_or(false),
            user: Some(line_of(&value["user"], 254)?).filter(|user| !user.is_empty()).ok_or("The user name is missing")?,
        })
    }

    pub fn show(&self) -> Value {
        json!({ "host": self.host, "port": self.port, "starttls": self.starttls, "user": self.user })
    }
}

impl Account {
    pub fn read(value: &Value) -> Answer<Account> {
        let password = value["password"].as_str().unwrap_or_default();
        if password.is_empty() || password.len() > 1000 || password.contains(['\0', '\r', '\n']) {
            return Err("The password is missing or cannot be used".into());
        }
        Ok(Account {
            name: line_of(&value["name"], 100)?,
            address: good_address(&line_of(&value["address"], 254)?)?.to_owned(),
            password: password.to_owned(),
            website: None,
            imap: Server::read(&value["imap"])?,
            smtp: Server::read(&value["smtp"])?,
        })
    }

    /// What the page may know. The password never goes back to it.
    pub fn show(&self) -> Value {
        json!({ "id": self.address, "name": self.name, "address": self.address, "imap": self.imap.show(), "smtp": self.smtp.show() })
    }
}

/// An account that cannot be read is left out, so the others go on working.
pub fn load() -> Vec<Account> {
    let text = fs::read_to_string(folder().join("accounts.json")).unwrap_or_default();
    let list = serde_json::from_str::<Vec<Value>>(&text).unwrap_or_default();
    list.iter().filter_map(|value| Account::read(value).ok()).collect()
}

pub fn prepare_folder() -> Answer<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder()).map_err(|error| error.to_string())
}

/// Writes a new file next to the old one first, so a full disk or a crash loses nothing. After the
/// last account nothing stays.
pub fn save(accounts: &[Account]) -> Answer<()> {
    prepare_folder()?;
    // Accounts without a password are kept in online/accounts.rs.
    if accounts.iter().all(|account| account.website.is_some()) {
        return match fs::remove_file(folder().join("accounts.json")) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!("The account was not removed: {error}")),
            _ => Ok(()),
        };
    }
    let with_password = |account: &Account| {
        let mut value = account.show();
        value["password"] = account.password.clone().into();
        value
    };
    let text = Value::from(accounts.iter().filter(|account| account.website.is_none()).map(with_password).collect::<Vec<_>>()).to_string();
    let (new, file) = (folder().join("accounts.new"), folder().join("accounts.json"));
    let _ = fs::remove_file(&new);
    let write = || {
        let mut out = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
        out.write_all(text.as_bytes())?;
        out.sync_all()?;
        fs::rename(&new, &file)
    };
    write().map_err(|error| format!("The account was not saved: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_and_servers_are_checked() {
        for address in ["a@example.com", "first.last+tag@sub.example.org"] {
            assert!(good_address(address).is_ok(), "{address}");
        }
        for address in ["", "a", "a@b", "@example.com", "a@exam ple.com", "a@example.com\r\nRCPT", "a@b@c.com", "<a@example.com>", "a@.com", "a@-x.com"] {
            assert!(good_address(address).is_err(), "{address}");
        }
        let server = |host: &str, port: u64| Server::read(&json!({ "host": host, "port": port, "user": "a" }));
        assert_eq!(server("IMAP.Example.com", 993).unwrap().host, "imap.example.com");
        for (host, port) in [("", 993), ("a b", 993), ("a/b", 993), ("example.com", 0), ("example.com", 70_000)] {
            assert!(server(host, port).is_err(), "{host}:{port}");
        }
    }

    #[test]
    fn the_page_never_gets_the_password() {
        let server = json!({ "host": "example.com", "port": 993, "user": "a" });
        let value = json!({ "name": "A", "address": "a@example.com", "password": "secret", "imap": server, "smtp": server });
        let account = Account::read(&value).unwrap();
        assert!(!account.show().to_string().contains("secret"));
    }
}
