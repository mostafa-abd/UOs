//! Boxes for secrets: something small is closed with a key, or a key with a password.

use crate::run::Answer;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{json, Value};
use std::num::NonZeroU32;

/// How often a password is mixed, so that guessing is slow for a program too. The box says how
/// often it was, so this number can grow later. A build for tests is slow by itself.
const ROUNDS: u32 = if cfg!(test) { 2_000 } else { 600_000 };

pub fn random<const SIZE: usize>() -> Answer<[u8; SIZE]> {
    let mut bytes = [0; SIZE];
    SystemRandom::new().fill(&mut bytes).map_err(|_| "Random numbers are not available on this system")?;
    Ok(bytes)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || text.len() % 2 != 0 {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect()
}

fn cipher(key: &[u8; 32]) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).expect("the key has the right size"))
}

/// `what` keeps one box from being put into the place of another one.
pub fn seal(key: &[u8; 32], what: &str, plain: &[u8]) -> Answer<String> {
    let nonce = random::<NONCE_LEN>()?;
    let mut text = plain.to_vec();
    cipher(key).seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(what.as_bytes()), &mut text)
        .map_err(|_| "The password could not be stored")?;
    Ok(hex(&nonce) + &hex(&text))
}

pub fn unseal(key: &[u8; 32], what: &str, text: &str) -> Option<Vec<u8>> {
    let mut bytes = unhex(text).filter(|bytes| bytes.len() > NONCE_LEN)?;
    let mut rest = bytes.split_off(NONCE_LEN);
    let nonce = Nonce::try_assume_unique_for_key(&bytes).ok()?;
    let plain = cipher(key).open_in_place(nonce, Aad::from(what.as_bytes()), &mut rest).ok()?;
    Some(plain.to_vec())
}

pub fn stretch(password: &str, salt: &[u8], rounds: u32) -> [u8; 32] {
    let mut key = [0; 32];
    let rounds = NonZeroU32::new(rounds).unwrap_or(NonZeroU32::MIN);
    ring::pbkdf2::derive(ring::pbkdf2::PBKDF2_HMAC_SHA256, rounds, salt, password.as_bytes(), &mut key);
    key
}

/// { salt, rounds, box }: a key that is closed with a password.
pub fn wrap(secret: &[u8; 32], what: &str, password: &str) -> Answer<Value> {
    let salt = random::<16>()?;
    let sealed = seal(&stretch(password, &salt, ROUNDS), what, secret)?;
    Ok(json!({ "salt": hex(&salt), "rounds": ROUNDS, "box": sealed }))
}

/// The key in what `wrap` made, or nothing when the password is another one.
pub fn unwrap(part: &Value, what: &str, password: &str) -> Option<[u8; 32]> {
    let salt = part["salt"].as_str().and_then(unhex)?;
    let rounds = part["rounds"].as_u64().filter(|rounds| (1..=20_000_000).contains(rounds))?;
    unseal(&stretch(password, &salt, rounds as u32), what, part["box"].as_str()?)?.try_into().ok()
}
