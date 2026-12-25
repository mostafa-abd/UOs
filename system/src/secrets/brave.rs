//! The passwords that Brave has saved. They are in files of its own, closed with a key that it keeps
//! in our store. Before there was a store, the key was the same word on every Linux computer.
//! Here they are only read, except for one thing: those that are still closed with that word get
//! the real key, while Brave is not running.

use super::aes::Aes;
use super::sqlite::{table, Table};
use crate::engine;
use crate::safe;
use serde_json::{json, Value};
use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

const FILES: [&str; 2] = ["Login Data", "Login Data For Account"];
/// What stands before a closed password: with the known word, and with the key from the store.
const OLD: &[u8] = b"v10";
const NEW: &[u8] = b"v11";
const WORD: &[u8] = b"peanuts";
const START: [u8; 16] = [b' '; 16];

/// The cipher that Brave makes out of a key.
fn cipher(key: &[u8]) -> Aes {
    let mut mixed = [0; 16];
    ring::pbkdf2::derive(ring::pbkdf2::PBKDF2_HMAC_SHA1, NonZeroU32::MIN, b"saltysalt", key, &mut mixed);
    Aes::new(&mixed)
}

fn open(closed: &[u8], keys: &[Vec<u8>]) -> Option<String> {
    let text = match closed.split_at_checked(3) {
        None if closed.is_empty() => Vec::new(),
        Some((OLD, text)) => cipher(WORD).open_text(START, text)?,
        Some((NEW, text)) => keys.iter().find_map(|key| cipher(key).open_text(START, text))?,
        _ => return None,
    };
    String::from_utf8(text).ok()
}

/// The files with passwords, each with the name of its profile and its own number.
fn files(data: &Path) -> Vec<(String, usize, PathBuf)> {
    let mut profiles: Vec<String> = fs::read_dir(data).into_iter().flatten().flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name == "Default" || name.starts_with("app-") || name.starts_with("Profile ")).collect();
    profiles.sort_by_key(|name| (name != "Default", name.clone()));
    let all = profiles.into_iter().flat_map(|profile| {
        FILES.iter().enumerate().map(move |(at, file)| (profile.clone(), at, data.join(&profile).join(file)))
    });
    all.filter(|(.., path)| path.is_file()).collect()
}

struct Login {
    id: i64,
    site: String,
    user: String,
    closed: super::sqlite::Cell,
}

fn logins(table: &Table) -> Vec<Login> {
    let place = |name: &str| table.column(name);
    let (Some(site), Some(user), Some(password)) = (place("origin_url"), place("username_value"), place("password_value")) else { return Vec::new() };
    let never = place("blacklisted_by_user");
    let rows = table.rows.iter().filter(|(_, row)| never.and_then(|at| row.get(at)).is_none_or(|cell| cell.number == 0));
    rows.filter_map(|(id, row)| Some(Login { id: *id, site: row.get(site)?.text(), user: row.get(user)?.text(), closed: row.get(password)?.clone() }))
        .filter(|login| !login.closed.bytes.is_empty()).collect()
}

fn read(path: &Path) -> Option<Vec<Login>> {
    Some(logins(&table(&fs::read(path).ok()?, "logins")?))
}

/// For the page: where each password belongs, and never the password itself.
pub fn list() -> Vec<Value> {
    let mut all = Vec::new();
    for (profile, file, path) in files(&engine::data()) {
        all.extend(read(&path).unwrap_or_default().into_iter().map(|login| {
            json!({ "id": format!("{profile}/{file}/{}", login.id), "site": login.site, "user": login.user, "profile": profile })
        }));
    }
    all
}

pub fn password(id: &str, keys: &[Vec<u8>]) -> Option<String> {
    let mut parts = id.rsplitn(3, '/');
    let (row, file, profile) = (parts.next()?.parse::<i64>().ok()?, parts.next()?.parse::<usize>().ok()?, parts.next()?);
    let (.., path) = files(&engine::data()).into_iter().find(|(one, at, _)| one == profile && *at == file)?;
    open(&read(&path)?.into_iter().find(|login| login.id == row)?.closed.bytes, keys)
}

/// The same file with the real key in place of the word, or nothing when there is nothing to do or
/// anything is not as expected. Both forms are of the same length, so nothing else moves.
fn renew(file: &[u8], keys: &[Vec<u8>]) -> Option<Vec<u8>> {
    let key = keys.first()?;
    let before = logins(&table(file, "logins")?);
    let mut new = file.to_vec();
    for login in before.iter().filter(|login| login.closed.bytes.starts_with(OLD)) {
        let text = open(&login.closed.bytes, keys)?;
        let closed = [NEW, &cipher(key).close_text(START, text.as_bytes())].concat();
        if closed.len() != login.closed.bytes.len() {
            return None;
        }
        let mut rest = &closed[..];
        for place in &login.closed.places {
            let (part, after) = rest.split_at_checked(place.len())?;
            new.get_mut(place.clone())?.copy_from_slice(part);
            rest = after;
        }
    }
    let after = logins(&table(&new, "logins")?);
    let same = |(old, new): (&Login, &Login)| {
        let text = open(&old.closed.bytes, keys);
        old.id == new.id && old.site == new.site && old.user == new.user && text == open(&new.closed.bytes, keys) && (text.is_none() || new.closed.bytes.starts_with(NEW))
    };
    (new != file && before.len() == after.len() && before.iter().zip(&after).all(same)).then_some(new)
}

fn has_old(path: &Path) -> bool {
    read(path).is_some_and(|all| all.iter().any(|login| login.closed.bytes.starts_with(OLD)))
}

/// Whether some passwords still have the word that everybody knows. Asks for no key.
pub fn needs_keys() -> bool {
    files(&engine::data()).iter().any(|(.., path)| has_old(path))
}

/// Only while no Brave has the files open.
pub fn renew_all(keys: &[Vec<u8>]) {
    for (.., path) in files(&engine::data()) {
        // A change that was not finished is still in this file, and Brave finishes it.
        let journal = path.with_file_name(format!("{}-journal", path.file_name().unwrap_or_default().to_string_lossy()));
        let is_open = || engine::runs() || journal.metadata().is_ok_and(|about| about.len() > 0);
        if is_open() {
            return;
        }
        let Some(new) = fs::read(&path).ok().and_then(|file| renew(&file, keys)) else { continue };
        if is_open() {
            return;
        }
        if let Err(error) = safe::write(&path, &new, 0o600) {
            eprintln!("The saved passwords of Brave stay as they were: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made with SQLite and OpenSSL: 40 logins, one of them "never", some of them on several pages.
    const SAMPLE: &[u8] = include_bytes!("sample.db");

    #[test]
    fn every_password_is_read() {
        let all = logins(&table(SAMPLE, "logins").unwrap());
        assert_eq!(all.len(), 39, "one site is never asked");
        for login in &all {
            let number = login.id;
            assert_eq!(open(&login.closed.bytes, &[]).unwrap(), format!("secret {number} {}", "é".repeat(number as usize)));
            assert_eq!(login.user, format!("user{number}@example.com"));
            assert!(login.site.starts_with(&format!("https://site{number}.example/login")));
        }
        assert!(all.iter().any(|login| login.closed.places.len() > 1), "one lies on two pages");
    }

    #[test]
    fn old_passwords_get_the_new_key_and_none_is_lost() {
        let keys = vec![b"key from the store".to_vec()];
        let new = renew(SAMPLE, &keys).unwrap();
        assert_eq!(new.len(), SAMPLE.len());
        let after = logins(&table(&new, "logins").unwrap());
        for (old, new) in logins(&table(SAMPLE, "logins").unwrap()).iter().zip(&after) {
            assert!(new.closed.bytes.starts_with(NEW) && open(&new.closed.bytes, &[]).is_none());
            assert_eq!(open(&new.closed.bytes, &keys), open(&old.closed.bytes, &[]));
        }
        assert!(renew(&new, &keys).is_none(), "the second time there is nothing to do");
        // A second key was used for some of them: those stay as they are.
        assert!(renew(&new, &[b"another".to_vec()]).is_none());
        assert!(renew(SAMPLE, &[]).is_none());
    }

    #[test]
    fn the_word_makes_the_key_that_chromium_names() {
        let mut key = [0; 16];
        ring::pbkdf2::derive(ring::pbkdf2::PBKDF2_HMAC_SHA1, NonZeroU32::MIN, b"saltysalt", WORD, &mut key);
        assert_eq!(u128::from_be_bytes(key), 0xfd621fe5a2b402539dfa147ca9272778);
        assert_eq!(open(b"", &[]).unwrap(), "");
        assert!(open(b"v12abc", &[]).is_none() && open(b"v1", &[]).is_none());
    }
}
