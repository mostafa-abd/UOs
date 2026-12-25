//! The password while it is typed. It lies at one place in memory that is never written to a
//! disk, goes to the keeper from there, and is wiped as soon as it is not needed any more.

use crate::keymap::Sign;
use std::io::{self, Write};
use std::sync::atomic::{compiler_fence, Ordering};

/// As many letters as the installer and the keeper allow.
const MOST: usize = 128;
/// Stands for a letter that no password has.
const FOREIGN: u8 = 0x7f;
const START: &[u8] = br#"{"ask":"unlock","password":""#;
const USER: &[u8] = br#"","user":""#;
/// Names of accounts have small letters, numbers and dashes, see people.rs.
const LONGEST_USER: usize = 32;
/// Each letter can need a backslash before it.
const LONGEST: usize = START.len() + 2 * MOST + USER.len() + LONGEST_USER + 3;

struct Memory {
    letters: [u8; MOST],
    request: [u8; LONGEST],
}

/// The compiler may not leave this out, even though nobody reads the zeros.
pub fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

pub struct Secret {
    memory: Box<Memory>,
    length: usize,
    /// An accent that waits for its letter.
    accent: Option<Option<u8>>,
}

impl Secret {
    pub fn new() -> Self {
        let memory = Box::new(Memory { letters: [0; MOST], request: [0; LONGEST] });
        unsafe { libc::mlock(std::ptr::from_ref(&*memory).cast(), std::mem::size_of::<Memory>()) };
        Secret { memory, length: 0, accent: None }
    }

    pub fn len(&self) -> usize {
        self.length
    }

    /// False for a letter that cannot be typed at the start of the computer either.
    pub fn is_possible(&self) -> bool {
        !self.memory.letters[..self.length].contains(&FOREIGN)
    }

    pub fn clear(&mut self) {
        wipe(&mut self.memory.letters);
        (self.length, self.accent) = (0, None);
    }

    fn push(&mut self, letter: u8) {
        if self.length < MOST {
            self.memory.letters[self.length] = letter;
            self.length += 1;
        }
    }

    /// Takes a key that writes or deletes something.
    pub fn press(&mut self, sign: Sign) {
        let accent = self.accent.take();
        match (sign, accent) {
            (Sign::Backspace, None) => {
                self.length = self.length.saturating_sub(1);
                self.memory.letters[self.length] = 0;
            }
            (Sign::Letter(letter), None) => self.push(letter),
            (Sign::Letter(b' '), Some(accent)) => self.push(accent.unwrap_or(FOREIGN)),
            (Sign::Dead(new), None) => self.accent = Some(new),
            // Twice the same accent is that accent. For the other two it is not the one of ASCII.
            (Sign::Dead(Some(new @ (b'^' | b'`' | b'~'))), Some(Some(old))) if new == old => self.push(new),
            (Sign::Foreign, None) | (Sign::Letter(_) | Sign::Foreign | Sign::Dead(_), Some(_)) => self.push(FOREIGN),
            // Shift between an accent and its letter changes nothing.
            (Sign::Nothing, accent) => self.accent = accent,
            _ => {}
        }
    }

    /// Writes the question for the keeper, and forgets the password. Without a name it is about the
    /// person whose desktop this is.
    pub fn send(&mut self, to: &mut impl Write, user: &str) -> io::Result<()> {
        let request = &mut self.memory.request;
        request[..START.len()].copy_from_slice(START);
        let mut end = START.len();
        for letter in &self.memory.letters[..self.length] {
            if matches!(letter, b'"' | b'\\') {
                request[end] = b'\\';
                end += 1;
            }
            request[end] = *letter;
            end += 1;
        }
        let is_name = |letter: u8| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-';
        if !user.is_empty() && user.len() <= LONGEST_USER && user.bytes().all(is_name) {
            for part in [USER, user.as_bytes()] {
                request[end..end + part.len()].copy_from_slice(part);
                end += part.len();
            }
        }
        request[end..end + 3].copy_from_slice(b"\"}\n");
        let sent = to.write_all(&request[..end + 3]);
        wipe(&mut self.memory.request);
        self.clear();
        sent
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        wipe(&mut self.memory.request);
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(signs: &[Sign]) -> Secret {
        let mut secret = Secret::new();
        signs.iter().for_each(|sign| secret.press(*sign));
        secret
    }

    fn letters(text: &str) -> Vec<Sign> {
        text.bytes().map(Sign::Letter).collect()
    }

    #[test]
    fn the_keeper_gets_exactly_what_was_typed() {
        let text = r#"a: b\"'$#!~ "#;
        let mut secret = typed(&letters(text));
        let mut sent = Vec::new();
        secret.send(&mut sent, "").unwrap();
        assert!(sent.ends_with(b"\n"));
        let request: serde_json::Value = serde_json::from_slice(&sent).unwrap();
        assert_eq!(request, serde_json::json!({ "ask": "unlock", "password": text }));
        let long = "\\".repeat(200);
        let mut sent = Vec::new();
        typed(&letters(&long)).send(&mut sent, &"a".repeat(LONGEST_USER)).unwrap();
        let request: serde_json::Value = serde_json::from_slice(&sent).unwrap();
        assert_eq!(request["password"].as_str().unwrap().len(), MOST);
        for (user, known) in [("lina-2", Some("lina-2")), ("li\"na", None), ("", None)] {
            let mut sent = Vec::new();
            typed(&letters("secret 1")).send(&mut sent, user).unwrap();
            let request: serde_json::Value = serde_json::from_slice(&sent).unwrap();
            assert_eq!((request["user"].as_str(), request["password"].as_str()), (known, Some("secret 1")));
        }
    }

    #[test]
    fn nothing_stays_in_memory() {
        let mut secret = typed(&letters("correct horse"));
        secret.press(Sign::Backspace);
        assert_eq!((secret.len(), secret.memory.letters[12]), (12, 0));
        secret.send(&mut Vec::new(), "lina").unwrap();
        assert_eq!(secret.len(), 0);
        assert!(secret.memory.letters.iter().chain(&secret.memory.request).all(|byte| *byte == 0));
        let mut secret = typed(&letters("again"));
        secret.clear();
        assert!(secret.memory.letters.iter().all(|byte| *byte == 0));
        // Deleting more than there is does no harm.
        secret.press(Sign::Backspace);
        assert_eq!(secret.len(), 0);
    }

    #[test]
    fn accents_wait_for_their_letter() {
        let dead = Sign::Dead(Some(b'^'));
        let sent = |signs: &[Sign]| typed(signs).memory.letters[..2].to_vec();
        assert_eq!(sent(&[dead, Sign::Letter(b' ')]), b"^\0");
        assert_eq!(sent(&[dead, dead]), b"^\0");
        assert_eq!(sent(&[dead, Sign::Nothing, Sign::Letter(b' '), Sign::Letter(b'a')]), b"^a");
        assert_eq!(typed(&[dead]).len(), 0);
        // An accent that was a mistake.
        assert_eq!(sent(&[Sign::Letter(b'a'), dead, Sign::Backspace]), b"a\0");
        for foreign in [&[dead, Sign::Letter(b'e')][..], &[Sign::Foreign], &[Sign::Dead(None), Sign::Letter(b' ')]] {
            let secret = typed(foreign);
            assert!(secret.len() == 1 && !secret.is_possible());
        }
    }
}
