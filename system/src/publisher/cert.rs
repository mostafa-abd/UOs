//! Certificates: whose name is in one, whether it signed something, and whether the system trusts
//! who gave it out. The chain is followed by rustls-webpki, which checks servers as well.

use super::der::{list, part, Item, Reader, BITS, BYTES, LIST, NUMBER, OID, SET};
use ring::digest;
use ring::signature::{self, UnparsedPublicKey, VerificationAlgorithm};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, SignatureVerificationAlgorithm, TrustAnchor, UnixTime};
use std::time::Duration;

const ROOTS: &str = "/etc/ssl/certs/ca-certificates.crt";
/// A chain has two or three. Nobody needs more than this.
pub const MOST: usize = 40;

const ORGANIZATION: &[u8] = &[0x55, 4, 10];
const COMMON_NAME: &[u8] = &[0x55, 4, 3];
const PURPOSES: &[u8] = &[0x55, 0x1D, 0x25];
/// 1.3.6.1.5.5.7.3.3 and .8
pub const SIGNS_CODE: &[u8] = &[0x2B, 6, 1, 5, 5, 7, 3, 3];
pub const SIGNS_TIME: &[u8] = &[0x2B, 6, 1, 5, 5, 7, 3, 8];

const RSA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 1, 1];
const CURVE: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 2, 1];
const P256: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 3, 1, 7];
const P384: &[u8] = &[0x2B, 0x81, 4, 0, 0x22];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sum {
    Sha256,
    Sha384,
    Sha512,
}

impl Sum {
    /// Older ones can be imitated, so they say nothing here.
    pub fn read(oid: &[u8]) -> Option<Self> {
        match oid {
            [0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, 1] => Some(Sum::Sha256),
            [0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, 2] => Some(Sum::Sha384),
            [0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, 3] => Some(Sum::Sha512),
            _ => None,
        }
    }

    pub fn start(self) -> digest::Context {
        digest::Context::new(match self {
            Sum::Sha256 => &digest::SHA256,
            Sum::Sha384 => &digest::SHA384,
            Sum::Sha512 => &digest::SHA512,
        })
    }

    pub fn of(self, bytes: &[u8]) -> digest::Digest {
        let mut sum = self.start();
        sum.update(bytes);
        sum.finish()
    }
}

/// What is needed of a certificate.
pub struct Cert<'a> {
    pub whole: &'a [u8],
    pub serial: &'a [u8],
    /// The names as they are written, with their type and length.
    pub issuer: &'a [u8],
    subject: Item<'a>,
    /// The key with its kind.
    pub key: &'a [u8],
    more: Option<Reader<'a>>,
}

impl<'a> Cert<'a> {
    pub fn read(whole: &'a [u8]) -> Option<Self> {
        let mut inside = list(list(whole)?.one(LIST)?.whole)?;
        inside.one(part(0));
        let serial = inside.one(NUMBER)?.body;
        inside.one(LIST)?;
        let issuer = inside.one(LIST)?.whole;
        inside.one(LIST)?;
        let subject = inside.one(LIST)?;
        let key = inside.one(LIST)?.whole;
        let more = inside.find(|item| item.tag == part(3)).and_then(|item| list(item.body));
        Some(Cert { whole, serial, issuer, subject, key, more })
    }

    /// Whom it belongs to: the organization, or else the plain name.
    pub fn name(&self) -> Option<String> {
        let find = |wanted: &[u8]| {
            self.subject.inside().filter(|set| set.tag == SET).flat_map(|set| set.inside().take(5)).find_map(|pair| {
                let mut pair = pair.inside();
                let is_it = pair.one(OID)?.body == wanted;
                let words = pair.next().filter(|_| is_it)?;
                Some(words_of(&words)).filter(|name| !name.is_empty())
            })
        };
        find(ORGANIZATION).or_else(|| find(COMMON_NAME))
    }

    /// Whether it says that it is for this.
    fn is_for(&self, purpose: &[u8]) -> bool {
        self.more.into_iter().flatten().take(100).any(|one| {
            let mut one = one.inside();
            let is_it = one.one(OID).is_some_and(|name| name.body == PURPOSES);
            let bytes = one.find(|item| item.tag == BYTES).filter(|_| is_it);
            bytes.and_then(|bytes| list(bytes.body)).is_some_and(|mut list| list.any(|one| one.tag == OID && one.body == purpose))
        })
    }

    /// Whether its key made this signature. Nothing when the kind of key is not known here.
    pub fn signed(&self, sum: Sum, is_pss: bool, message: &[u8], made: &[u8]) -> Option<bool> {
        signed_by(self.key, sum, is_pss, message, made)
    }
}

/// The same with a key as it lies in a certificate.
pub fn signed_by(key: &[u8], sum: Sum, is_pss: bool, message: &[u8], made: &[u8]) -> Option<bool> {
    let mut about = list(key)?;
    let mut kind = about.one(LIST)?.inside();
    let name = kind.one(OID)?.body;
    // The first byte says how many bits at the end are not used.
    let key = about.one(BITS)?.body.strip_prefix(&[0])?;
    let way: &'static dyn VerificationAlgorithm = match (name, sum, is_pss) {
        (RSA, Sum::Sha256, false) => &signature::RSA_PKCS1_2048_8192_SHA256,
        (RSA, Sum::Sha384, false) => &signature::RSA_PKCS1_2048_8192_SHA384,
        (RSA, Sum::Sha512, false) => &signature::RSA_PKCS1_2048_8192_SHA512,
        (RSA, Sum::Sha256, true) => &signature::RSA_PSS_2048_8192_SHA256,
        (RSA, Sum::Sha384, true) => &signature::RSA_PSS_2048_8192_SHA384,
        (RSA, Sum::Sha512, true) => &signature::RSA_PSS_2048_8192_SHA512,
        (CURVE, ..) => match (kind.one(OID)?.body, sum) {
            (P256, Sum::Sha256) => &signature::ECDSA_P256_SHA256_ASN1,
            (P256, Sum::Sha384) => &signature::ECDSA_P256_SHA384_ASN1,
            (P384, Sum::Sha256) => &signature::ECDSA_P384_SHA256_ASN1,
            (P384, Sum::Sha384) => &signature::ECDSA_P384_SHA384_ASN1,
            _ => return None,
        },
        _ => return None,
    };
    // A short key would look like a wrong signature, but it only cannot be checked.
    if name == RSA && list(key)?.one(NUMBER)?.body.len() < 256 {
        return None;
    }
    Some(UnparsedPublicKey::new(way, key).verify(message, made).is_ok())
}

/// The words of a name, without anything that could change how the line around them looks.
fn words_of(item: &Item) -> String {
    let text: String = match item.tag {
        0x0C | 0x13 | 0x16 => String::from_utf8_lossy(item.body).into_owned(),
        0x14 => item.body.iter().map(|byte| char::from(*byte)).collect(),
        0x1E => char::decode_utf16(item.body.chunks_exact(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]]))).map(|letter| letter.unwrap_or('\u{FFFD}')).collect(),
        _ => String::new(),
    };
    plain(&text)
}

pub fn plain(text: &str) -> String {
    let is_odd = |letter: &char| letter.is_control() || matches!(letter, '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}');
    text.chars().filter(|letter| !is_odd(letter)).take(100).collect::<String>().trim().to_owned()
}

/// The certificates that the system trusts.
pub fn roots() -> Vec<CertificateDer<'static>> {
    CertificateDer::pem_file_iter(ROOTS).into_iter().flatten().filter_map(Result::ok).collect()
}

/// Whether one of the roots stands for this certificate, at this time (in seconds since 1970).
/// Nobody is asked whether it was taken back since then.
pub fn is_trusted(cert: &Cert, others: &[&[u8]], roots: &[CertificateDer], time: u64, purpose: &'static [u8]) -> bool {
    use webpki::ring as ways;
    // Both are asked: those between it and the root may say nothing about what they are for.
    if !cert.is_for(purpose) {
        return false;
    }
    const WAYS: &[&dyn SignatureVerificationAlgorithm] = &[
        ways::RSA_PKCS1_2048_8192_SHA256, ways::RSA_PKCS1_2048_8192_SHA384, ways::RSA_PKCS1_2048_8192_SHA512,
        ways::ECDSA_P256_SHA256, ways::ECDSA_P256_SHA384, ways::ECDSA_P384_SHA256, ways::ECDSA_P384_SHA384,
        ways::RSA_PSS_2048_8192_SHA256_LEGACY_KEY, ways::RSA_PSS_2048_8192_SHA384_LEGACY_KEY, ways::RSA_PSS_2048_8192_SHA512_LEGACY_KEY,
    ];
    let whole = CertificateDer::from(cert.whole);
    let Ok(end) = webpki::EndEntityCert::try_from(&whole) else { return false };
    let anchors: Vec<TrustAnchor> = roots.iter().filter_map(|root| webpki::anchor_from_trusted_cert(root).ok()).collect();
    let between: Vec<CertificateDer> = others.iter().take(MOST).map(|bytes| CertificateDer::from(*bytes)).collect();
    let time = UnixTime::since_unix_epoch(Duration::from_secs(time));
    let usage = webpki::KeyUsage::required_if_present(purpose);
    end.verify_for_usage(WAYS, &anchors, &between, time, usage, None, None).is_ok()
}

#[cfg(test)]
mod tests {
    use super::super::der::write;
    use super::*;

    #[test]
    fn a_name_cannot_play_tricks() {
        let name = |tag: u8, words: &[u8]| words_of(&Reader(&write(tag, words)).next().unwrap());
        assert_eq!(name(0x0C, "Good\u{202E} Makers\n\u{200B} Ltd ".as_bytes()), "Good Makers Ltd");
        assert_eq!(name(0x1E, &[0, b'A', 0x06, 0x27]), "Aا");
        assert_eq!(name(0x14, &[b'M', 0xFC]), "Mü");
        assert_eq!(name(0x13, &[b'a'; 500]).len(), 100);
        assert_eq!(name(0x02, b"abc"), "");
    }

    #[test]
    fn a_certificate_tells_its_name() {
        let made = |fields: &[(rcgen::DnType, &str)]| {
            let mut wish = rcgen::CertificateParams::default();
            wish.distinguished_name = rcgen::DistinguishedName::new();
            fields.iter().for_each(|(kind, text)| wish.distinguished_name.push(kind.clone(), *text));
            wish.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::CodeSigning];
            wish.self_signed(&rcgen::KeyPair::generate().unwrap()).unwrap().der().to_vec()
        };
        let whole = made(&[(rcgen::DnType::CommonName, "Anna"), (rcgen::DnType::OrganizationName, "Good Makers")]);
        let cert = Cert::read(&whole).unwrap();
        assert_eq!(cert.name().as_deref(), Some("Good Makers"));
        assert!(cert.is_for(SIGNS_CODE) && !cert.is_for(SIGNS_TIME));
        assert_eq!(Cert::read(&made(&[(rcgen::DnType::CommonName, "Anna")])).unwrap().name().as_deref(), Some("Anna"));
        assert_eq!(Cert::read(&made(&[])).unwrap().name(), None);
        for at in 0..whole.len() {
            let _ = Cert::read(&whole[..at]);
            let mut bad = whole.clone();
            bad[at] ^= 0xFF;
            if let Some(cert) = Cert::read(&bad) {
                let _ = (cert.name(), cert.is_for(SIGNS_CODE), cert.signed(Sum::Sha256, false, b"", b""));
            }
        }
    }
}
