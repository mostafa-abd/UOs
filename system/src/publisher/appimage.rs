//! The signature of an AppImage: two parts of the program hold a signature of GnuPG and the key for
//! it. The key comes with the file, so a good signature says only that nobody changed the file since
//! then, and the name is what the maker says. gpgv of Debian checks it, which is made for files of
//! strangers and reads nothing but what it is given.

use super::cert::{plain, Sum};
use super::{huge, long, short, Maker, Source};
use crate::base64;
use crate::run::words_of;
use std::fs;
use std::path::PathBuf;

const LARGEST: u64 = 1 << 20;

struct Part {
    at: u64,
    size: u64,
}

/// A part of the program by its name.
fn part(file: &Source, wanted: &str) -> Option<Part> {
    let head = file.take(0, 64)?;
    let wide = match (head[4], head[5]) {
        (2, 1) => true,
        (1, 1) => false,
        _ => return None,
    };
    let (table, sizes) = if wide { (huge(&head, 40)?, 58) } else { (long(&head, 32)?.into(), 46) };
    let (row, count, names) = (short(&head, sizes)?, short(&head, sizes + 2)?, short(&head, sizes + 4)?);
    if row < if wide { 64 } else { 40 } || names >= count {
        return None;
    }
    let rows = file.take(table, usize::from(row) * usize::from(count))?;
    let place = |row: &[u8]| {
        let (at, size) = if wide { (huge(row, 24)?, huge(row, 32)?) } else { (long(row, 16)?.into(), long(row, 20)?.into()) };
        (at.checked_add(size)? <= file.size).then_some(Part { at, size })
    };
    let rows: Vec<&[u8]> = rows.chunks_exact(row.into()).collect();
    let list = place(rows.get(usize::from(names))?).filter(|list| list.size <= LARGEST)?;
    let list = file.take(list.at, list.size as usize)?;
    let is_it = |row: &&&[u8]| {
        let name = long(row, 0).and_then(|at| list.get(at as usize..));
        name.is_some_and(|name| name.strip_prefix(wanted.as_bytes()).is_some_and(|rest| rest.first() == Some(&0)))
    };
    place(rows.iter().find(is_it)?).filter(|part| part.size <= LARGEST)
}

/// The text between the lines "-----BEGIN PGP …-----" and "-----END PGP …-----" as bytes.
fn unpack(text: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(text).ok()?;
    let lines = text.lines().skip_while(|line| !line.starts_with("-----BEGIN PGP")).skip(1);
    // Notes come first, and an empty line after them. The control sum begins with "=".
    let body: String = lines.skip_while(|line| !line.trim().is_empty()).map(str::trim).take_while(|line| !line.starts_with(['=', '-'])).collect();
    base64::read(&body).filter(|bytes| !bytes.is_empty())
}

/// What gpgv says: "[GNUPG:] GOODSIG 0123456789ABCDEF Good Makers <hello@example.com>".
fn answer(words: &str) -> Maker {
    let find = |name: &str| words.lines().find_map(|line| line.strip_prefix("[GNUPG:] ")?.strip_prefix(name)?.strip_prefix(' '));
    if find("BADSIG").is_some() {
        return Maker::Broken;
    }
    let name = find("GOODSIG").filter(|_| find("VALIDSIG").is_some()).and_then(|line| line.split_once(' '));
    let name = name.map(|(_, name)| plain(name.split(" <").next().unwrap_or_default()));
    name.filter(|name| name.chars().count() > 1).map_or(Maker::Unknown, Maker::Claims)
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn check(signature: &[u8], key: &[u8], sum: &str) -> std::io::Result<Maker> {
    use std::os::unix::fs::DirBuilderExt;
    let base = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let folder = Folder(base.join(format!("universal-os-signature-{}-{:?}", std::process::id(), std::thread::current().id())));
    fs::DirBuilder::new().mode(0o700).create(&folder.0)?;
    let at = |name: &str| folder.0.join(name).to_string_lossy().into_owned();
    fs::write(at("key"), key)?;
    fs::write(at("signature"), signature)?;
    fs::write(at("sum"), sum)?;
    Ok(answer(&words_of("gpgv", &["--status-fd", "1", "--homedir", &at(""), "--keyring", &at("key"), &at("signature"), &at("sum")], 20)))
}

pub fn maker(file: &Source) -> Maker {
    let Some(place) = part(file, ".sha256_sig") else { return Maker::Unsigned };
    let read = |part: &Part| file.take(part.at, part.size as usize);
    let Some(signature) = read(&place) else { return Maker::Broken };
    // Every AppImage has the place for it, and most are empty.
    if signature.iter().all(|byte| *byte == 0) {
        return Maker::Unsigned;
    }
    let Some(key_place) = part(file, ".sig_key") else { return Maker::Unknown };
    let end = |bytes: &[u8]| bytes.iter().rposition(|byte| *byte != 0).map_or(0, |last| last + 1);
    let Some(key) = read(&key_place).and_then(|key| unpack(&key[..end(&key)])) else { return Maker::Unknown };
    // Both places were still empty when it was signed.
    let mut places = [(place.at, place.size), (key_place.at, key_place.size)];
    places.sort();
    let sum = || {
        let mut sum = Sum::Sha256.start();
        let mut at = 0;
        for (start, size) in places {
            file.add(&mut sum, at, start)?;
            sum.update(&vec![0; size as usize]);
            at = start + size;
        }
        file.add(&mut sum, at, file.size)?;
        Some(sum.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect::<String>())
    };
    let Some(sum) = sum() else { return Maker::Broken };
    check(&signature[..end(&signature)], &key, &sum).unwrap_or(Maker::Unknown)
}

#[cfg(test)]
mod tests {
    use super::super::tests::source;
    use super::*;
    use std::process::Command;

    /// A program with only these parts: { name, bytes }.
    fn program(parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut bytes = vec![0; 64];
        bytes[..6].copy_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1]);
        bytes[8..11].copy_from_slice(b"AI\x02");
        let mut names = vec![0];
        let mut rows = vec![vec![0; 64]];
        let mut row = |name: u32, at: usize, size: usize| {
            let mut row = vec![0; 64];
            row[..4].copy_from_slice(&name.to_le_bytes());
            row[24..32].copy_from_slice(&(at as u64).to_le_bytes());
            row[32..40].copy_from_slice(&(size as u64).to_le_bytes());
            rows.push(row);
        };
        for (name, body) in parts {
            row(names.len() as u32, bytes.len(), body.len());
            names.extend(name.as_bytes());
            names.push(0);
            bytes.extend(body);
        }
        row(0, bytes.len(), names.len());
        bytes.extend(names);
        let table = bytes.len() as u64;
        bytes[40..48].copy_from_slice(&table.to_le_bytes());
        (bytes[58], bytes[60], bytes[62]) = (64, rows.len() as u8, rows.len() as u8 - 1);
        bytes.extend(rows.concat());
        bytes.extend(b"the files of the app");
        bytes
    }

    #[test]
    fn most_have_an_empty_place_for_a_signature() {
        let look = |bytes: &[u8]| maker(&source("appimage", bytes));
        assert_eq!(look(&program(&[(".text", vec![1; 9])])), Maker::Unsigned);
        assert_eq!(look(&program(&[(".sha256_sig", vec![0; 1024]), (".sig_key", vec![0; 8192])])), Maker::Unsigned);
        assert_eq!(look(&program(&[(".sha256_sig", b"something".to_vec())])), Maker::Unknown);
        let whole = program(&[(".sha256_sig", vec![1; 64]), (".sig_key", vec![1; 64])]);
        for at in 0..whole.len() {
            let mut bytes = whole.clone();
            bytes[at] = 0xFF;
            let _ = (look(&bytes), look(&whole[..at]));
        }
    }

    #[test]
    fn the_words_of_gpgv_are_read() {
        let good = "[GNUPG:] NEWSIG\n[GNUPG:] GOODSIG 0123 Good Makers <hello@example.com>\n[GNUPG:] VALIDSIG AB 2026\n";
        assert_eq!(answer(good), Maker::Claims("Good Makers".into()));
        assert_eq!(answer("[GNUPG:] GOODSIG 0123 Good Makers\n"), Maker::Unknown);
        assert_eq!(answer("[GNUPG:] BADSIG 0123 Good Makers <x@y>\n"), Maker::Broken);
        assert_eq!(answer("gpgv: [GNUPG:] GOODSIG 0123 Bad\n[GNUPG:] ERRSIG 0123\n"), Maker::Unknown);
        assert_eq!(answer(""), Maker::Unknown);
    }

    #[test]
    fn a_text_is_unpacked() {
        let text = b"-----BEGIN PGP PUBLIC KEY BLOCK-----\nComment: x\n\naGVs\nbG8=\n=abcd\n-----END PGP PUBLIC KEY BLOCK-----\n";
        assert_eq!(unpack(text).unwrap(), b"hello");
        assert!(unpack(b"no key").is_none() && unpack(b"\xFF").is_none());
    }

    /// With a key of GnuPG, made for this test, as appimagetool does it.
    #[test]
    fn a_signed_one_tells_what_its_maker_says() {
        let folder = Folder(std::env::temp_dir().join(format!("uos-gpg-{}", std::process::id())));
        fs::create_dir_all(&folder.0).unwrap();
        let run = |args: &[&str]| Command::new("gpg").arg("--homedir").arg(&folder.0).args(["--batch", "--quiet", "--pinentry-mode", "loopback", "--passphrase", ""]).args(args).output();
        let is_there = Command::new("gpgv").arg("--version").output().is_ok();
        if !is_there || !run(&["--quick-gen-key", "Good Makers <hello@example.com>", "ed25519"]).is_ok_and(|made| made.status.success()) {
            return eprintln!("There is no GnuPG to try this with");
        }
        let (places, empty) = ([1024, 8192], |size: usize| vec![0; size]);
        let plain = program(&[(".sha256_sig", empty(places[0])), (".sig_key", empty(places[1]))]);
        let sum: String = Sum::Sha256.of(&plain).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        fs::write(folder.0.join("sum"), sum).unwrap();
        let file = folder.0.join("sum");
        let mut signature = run(&["--armor", "--detach-sign", "--output", "-", file.to_str().unwrap()]).unwrap().stdout;
        let mut key = run(&["--armor", "--export"]).unwrap().stdout;
        signature.resize(places[0], 0);
        key.resize(places[1], 0);
        let mut bytes = program(&[(".sha256_sig", signature), (".sig_key", key)]);
        assert_eq!(maker(&source("signed", &bytes)), Maker::Claims("Good Makers".into()));
        *bytes.last_mut().unwrap() = b'!';
        assert_eq!(maker(&source("signed", &bytes)), Maker::Broken);
        let _ = Command::new("gpgconf").arg("--homedir").arg(&folder.0).args(["--kill", "all"]).output();
    }
}
