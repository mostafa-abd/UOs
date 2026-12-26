//! Who this computer is for other devices: a key that is made once, and a certificate that the key
//! signed itself. Linked devices remember each other's certificate, so nobody else can take the
//! place of one of them.

use crate::run::Answer;
use ring::digest::{digest, SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

pub struct Keys {
    /// 32 letters and digits that belong to the key.
    pub id: String,
    pub certificate: Vec<u8>,
    /// In the form PKCS #8.
    pub key: Vec<u8>,
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect()
}

pub fn sha256(parts: &[&[u8]]) -> Vec<u8> {
    digest(&SHA256, &parts.concat()).as_ref().to_vec()
}

/// Letters and digits that nobody can guess.
pub fn secret(bytes: usize) -> String {
    let mut secret = vec![0; bytes];
    SystemRandom::new().fill(&mut secret).expect("the kernel always has random numbers");
    hex(&secret)
}

/* ---------- The certificate ---------- */

/// One value in the form that certificates have: what it is, how long it is, and the value.
fn der(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let size: usize = parts.iter().map(|part| part.len()).sum();
    let mut bytes = vec![kind];
    if size < 128 {
        bytes.push(size as u8);
    } else {
        let length: Vec<u8> = size.to_be_bytes().into_iter().skip_while(|byte| *byte == 0).collect();
        bytes.push(0x80 | length.len() as u8);
        bytes.extend(length);
    }
    parts.iter().for_each(|part| bytes.extend(*part));
    bytes
}

const LIST: u8 = 0x30;
const SET: u8 = 0x31;
const NUMBER: u8 = 0x02;
const BITS: u8 = 0x03;
const NAME: u8 = 0x06;
const TEXT: u8 = 0x0c;
const TIME: u8 = 0x17;

const ECDSA_WITH_SHA256: [u8; 8] = [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
const EC_KEY: [u8; 7] = [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
const P256: [u8; 8] = [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];

fn public_key(point: &[u8]) -> Vec<u8> {
    let kind = der(LIST, &[&der(NAME, &[&EC_KEY]), &der(NAME, &[&P256])]);
    der(LIST, &[&kind, &der(BITS, &[&[0], point])])
}

fn certify(pair: &EcdsaKeyPair, id: &str) -> Answer<Vec<u8>> {
    let random = SystemRandom::new();
    let mut serial = [0u8; 9];
    random.fill(&mut serial).map_err(|_| "No random numbers")?;
    // Never negative, and without zeros in front.
    serial[0] = 1;
    let signed_with = der(LIST, &[&der(NAME, &[&ECDSA_WITH_SHA256])]);
    let part = |kind: u8, text: &str| der(SET, &[&der(LIST, &[&der(NAME, &[&[0x55, 0x04, kind]]), &der(TEXT, &[text.as_bytes()])])]);
    let name = der(LIST, &[&part(10, "Universal OS"), &part(11, "Phone"), &part(3, id)]);
    // The clock of a computer can be wrong when this is made, so the dates do not depend on it.
    let valid = der(LIST, &[&der(TIME, &[b"200101000000Z"]), &der(TIME, &[b"491231235959Z"])]);
    let content = der(LIST, &[
        &der(0xa0, &[&der(NUMBER, &[&[2]])]),
        &der(NUMBER, &[&serial]),
        &signed_with,
        &name,
        &valid,
        &name,
        &public_key(pair.public_key().as_ref()),
    ]);
    let signature = pair.sign(&random, &content).map_err(|_| "The certificate was not signed")?;
    Ok(der(LIST, &[&content, &signed_with, &der(BITS, &[&[0], signature.as_ref()])]))
}

/* ---------- Keeping it ---------- */

impl Keys {
    fn read(key: Vec<u8>, certificate: Option<Vec<u8>>) -> Answer<Keys> {
        let broken = |_| "The key of this computer cannot be read".to_owned();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &key, &SystemRandom::new()).map_err(broken)?;
        let id = hex(&sha256(&[pair.public_key().as_ref()])[..16]);
        let certificate = match certificate {
            Some(certificate) => certificate,
            None => certify(&pair, &id)?,
        };
        Ok(Keys { id, certificate, key })
    }

    pub fn new() -> Answer<Keys> {
        let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &SystemRandom::new());
        Keys::read(key.map_err(|_| "The key could not be created")?.as_ref().to_vec(), None)
    }

    /// The key of this computer. The first time it is made.
    pub fn load(folder: &Path) -> Answer<Keys> {
        let (key, certificate) = (folder.join("key"), folder.join("certificate"));
        if let (Ok(key), Ok(certificate)) = (fs::read(&key), fs::read(&certificate)) {
            if let Ok(keys) = Keys::read(key, Some(certificate)) {
                return Ok(keys);
            }
        }
        let keys = Keys::new()?;
        write(&key, &keys.key)?;
        write(&certificate, &keys.certificate)?;
        Ok(keys)
    }
}

pub fn prepare(folder: &Path) -> Answer<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(|error| error.to_string())
}

/// Writes a new file next to the old one first, so a full disk or a crash loses nothing.
pub fn write(path: &Path, bytes: &[u8]) -> Answer<()> {
    let new = path.with_extension("new");
    let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&new);
    let written = file.as_mut().map_err(|error| error.to_string()).and_then(|file| {
        file.write_all(bytes).and_then(|()| file.sync_all()).map_err(|error| error.to_string())
    });
    written.and_then(|()| fs::rename(&new, path).map_err(|error| error.to_string())).map_err(|error| format!("The change was not saved: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::pki_types::CertificateDer;
    use rustls::server::ParsedCertificate;

    #[test]
    fn a_certificate_can_be_read_by_others() {
        let keys = Keys::new().unwrap();
        assert_eq!((keys.id.len(), Keys::new().unwrap().id == keys.id), (32, false));
        let certificate = CertificateDer::from(keys.certificate.clone());
        let parsed = ParsedCertificate::try_from(&certificate).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &keys.key, &SystemRandom::new()).unwrap();
        assert_eq!(parsed.subject_public_key_info().as_ref(), public_key(pair.public_key().as_ref()));
    }

    #[test]
    fn the_key_stays_the_same() {
        let folder = std::env::temp_dir().join(format!("uos-phone-keys-{}", std::process::id()));
        prepare(&folder).unwrap();
        let (first, second) = (Keys::load(&folder).unwrap(), Keys::load(&folder).unwrap());
        assert_eq!((first.id, first.certificate), (second.id, second.certificate));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn long_values_say_their_length() {
        assert_eq!(der(LIST, &[&[7; 3]]), [0x30, 3, 7, 7, 7]);
        assert_eq!(der(LIST, &[&[0; 300]])[..4], [0x30, 0x82, 1, 44]);
        assert_eq!(from_hex(&hex(&[0, 255, 16])), Some(vec![0, 255, 16]));
        assert_eq!((from_hex("abc"), from_hex("zz")), (None, None));
    }
}
