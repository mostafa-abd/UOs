//! The signature of an Android app. Android itself checks it, and lets an update in only when the
//! same maker signed it. But the certificate is made by the maker, so the name in it is only what
//! the maker says, and many write nothing useful there.
//!
//! The format: https://source.android.com/docs/security/features/apksigning/v2

use super::cert::{signed_by, Cert, Sum};
use super::{huge, long, short, Maker, Source};

const MAGIC: &[u8] = b"APK Sig Block 42";
const SECOND: u32 = 0x7109_871A;
const THIRD: u32 = 0xF053_68C0;
const CHUNK: u64 = 1 << 20;
/// Names that the tools of developers write by themselves.
const EMPTY: [&str; 8] = ["android", "android debug", "unknown", "google", "test", "none", "null", "cn"];

/// Takes a part with its length before it.
fn part<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let size = long(rest, 0)? as usize;
    let part = rest.get(4..size.checked_add(4)?)?;
    *rest = &rest[4 + size..];
    Some(part)
}

fn parts(mut list: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || part(&mut list)).take(100)
}

/// The kinds of signature that can be checked here: the sum, and whether it is RSA-PSS.
fn way(kind: u32) -> Option<(Sum, bool)> {
    match kind {
        0x0101 => Some((Sum::Sha256, true)),
        0x0102 => Some((Sum::Sha512, true)),
        0x0103 | 0x0201 => Some((Sum::Sha256, false)),
        0x0104 => Some((Sum::Sha512, false)),
        _ => None,
    }
}

struct Places {
    block: u64,
    list: u64,
    end: u64,
}

/// Where the list of a zip file begins and ends.
fn list_of(file: &Source) -> Option<(u64, u64)> {
    let size = file.size.min(65_557);
    let tail = file.take(file.size - size, size as usize)?;
    let at = tail.windows(4).rposition(|part| part == b"PK\x05\x06")?;
    Some((long(&tail, at + 16)?.into(), file.size - size + at as u64))
}

/// Whether it has a signature of the first kind, which is a file in it. That one signs each file
/// alone, and Android takes it only for old apps, so it is not checked here.
fn has_first(file: &Source) -> Option<bool> {
    let (list, end) = list_of(file)?;
    let bytes = file.take(list, end.checked_sub(list)? as usize)?;
    let mut rest = &bytes[..];
    while rest.starts_with(b"PK\x01\x02") {
        let size = |at: usize| short(rest, at).map(usize::from);
        let (name, more) = (size(28)?, size(30)? + size(32)?);
        let name = rest.get(46..46 + name)?;
        if name.starts_with(b"META-INF/") && [&b".RSA"[..], b".DSA", b".EC"].iter().any(|end| name.ends_with(end)) {
            return Some(true);
        }
        rest = rest.get(46 + name.len() + more..)?;
    }
    Some(false)
}

/// Where the parts of the zip file are, and what is in the block before its list.
fn places(file: &Source) -> Option<(Places, Vec<u8>)> {
    let (list, end) = list_of(file)?;
    let foot = file.take(list.checked_sub(24)?, 24)?;
    if &foot[8..] != MAGIC || list > end {
        return None;
    }
    let length = huge(&foot, 0)?;
    let block = list.checked_sub(length.checked_add(8)?)?;
    // The length is there twice, and does not count the first one.
    if huge(&file.take(block, 8)?, 0)? != length {
        return None;
    }
    let inside = file.take(block + 8, usize::try_from(length.checked_sub(24)?).ok()?)?;
    Some((Places { block, list, end }, inside))
}

/// The scheme with this number in the block.
fn scheme(mut block: &[u8], wanted: u32) -> Option<&[u8]> {
    while !block.is_empty() {
        let size = usize::try_from(huge(block, 0)?).ok()?;
        let pair = block.get(8..size.checked_add(8)?)?;
        if long(pair, 0)? == wanted {
            return pair.get(4..);
        }
        block = &block[8 + size..];
    }
    None
}

/// The sum of the whole file without the block, in pieces of one megabyte.
fn sum_of(file: &Source, places: &Places, kind: Sum) -> Option<Vec<u8>> {
    let mut end = file.take(places.end, (file.size - places.end) as usize)?;
    // As if the block had never been put in.
    end.get_mut(16..20)?.copy_from_slice(&u32::try_from(places.block).ok()?.to_le_bytes());
    let (mut count, mut sums) = (0u32, Vec::<u8>::new());
    let mut start = |size: u64| {
        let mut sum = kind.start();
        sum.update(&[0xA5]);
        sum.update(&(size as u32).to_le_bytes());
        count += 1;
        sum
    };
    for (from, to) in [(0, places.block), (places.list, places.end)] {
        let mut at = from;
        while at < to {
            let size = CHUNK.min(to - at);
            let mut sum = start(size);
            file.add(&mut sum, at, at + size)?;
            sums.extend(sum.finish().as_ref());
            at += size;
        }
    }
    let mut sum = start(end.len() as u64);
    sum.update(&end);
    sums.extend(sum.finish().as_ref());
    let mut all = kind.start();
    all.update(&[0x5A]);
    all.update(&count.to_le_bytes());
    all.update(&sums);
    Some(all.finish().as_ref().to_vec())
}

/// Nothing when it makes no sense.
fn check(file: &Source, places: &Places, scheme: &[u8], is_third: bool) -> Option<Maker> {
    let mut scheme = scheme;
    let mut signers = parts(part(&mut scheme)?);
    let mut signer = signers.next()?;
    if signers.next().is_some() {
        return Some(Maker::Unknown);
    }
    let signed = part(&mut signer)?;
    // For which versions of Android it is. That is there twice, and only one of them is signed.
    let versions = if is_third { signer.get(..8)? } else { &[] };
    signer = &signer[versions.len()..];
    let (signatures, key) = (part(&mut signer)?, part(&mut signer)?);
    let mut inside = signed;
    let (sums, certs) = (part(&mut inside)?, part(&mut inside)?);
    let cert = Cert::read(parts(certs).next()?)?;
    if cert.key != key || !inside.starts_with(versions) {
        return None;
    }
    for one in parts(signatures) {
        let kind = long(one, 0)?;
        let Some((sum, is_pss)) = way(kind) else { continue };
        let mut made = one.get(4..)?;
        match signed_by(key, sum, is_pss, signed, part(&mut made)?) {
            Some(true) => {}
            Some(false) => return None,
            None => continue,
        }
        let written = parts(sums).find(|one| long(one, 0) == Some(kind))?;
        if part(&mut written.get(4..)?)? != sum_of(file, places, sum)? {
            return None;
        }
        let name = cert.name().filter(|name| name.chars().count() > 1 && !EMPTY.contains(&name.to_lowercase().as_str()));
        return Some(name.map_or(Maker::Unknown, Maker::Claims));
    }
    Some(Maker::Unknown)
}

pub fn maker(file: &Source) -> Maker {
    let Some((places, block)) = places(file) else {
        return if has_first(file) == Some(false) { Maker::Unsigned } else { Maker::Unknown };
    };
    let (scheme, is_third) = match (scheme(&block, THIRD), scheme(&block, SECOND)) {
        (Some(third), _) => (third, true),
        (None, Some(second)) => (second, false),
        _ => return Maker::Unknown,
    };
    check(file, &places, scheme, is_third).unwrap_or(Maker::Broken)
}

#[cfg(test)]
mod tests {
    use super::super::tests::source;
    use super::*;
    use rcgen::{CertificateParams, DnType, KeyPair, SigningKey};

    fn sized(parts: &[&[u8]]) -> Vec<u8> {
        let all = parts.concat();
        [&(all.len() as u32).to_le_bytes()[..], &all].concat()
    }

    /// A zip file with nothing in it that matters, signed by somebody with this name.
    fn app(name: &str, is_third: bool) -> Vec<u8> {
        let (files, list) = (vec![1; 1_200_000], vec![2; 300]);
        let mut end = vec![0; 22];
        end[..4].copy_from_slice(b"PK\x05\x06");
        end[16..20].copy_from_slice(&(files.len() as u32).to_le_bytes());
        let plain = source("plain", &[&files[..], &list, &end].concat());
        let places = Places { block: files.len() as u64, list: files.len() as u64, end: (files.len() + list.len()) as u64 };
        let sum = sum_of(&plain, &places, Sum::Sha256).unwrap();

        let key = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let mut wish = CertificateParams::default();
        wish.distinguished_name = rcgen::DistinguishedName::new();
        wish.distinguished_name.push(DnType::CommonName, name);
        let cert = wish.self_signed(&key).unwrap().der().to_vec();
        let versions: &[u8] = if is_third { &[24, 0, 0, 0, 40, 0, 0, 0] } else { &[] };
        let kind = 0x0201u32.to_le_bytes();
        let signed = [sized(&[&sized(&[&kind, &sized(&[&sum])])]), sized(&[&sized(&[&cert])]), versions.to_vec(), sized(&[])].concat();
        let made = sized(&[&sized(&[&kind, &sized(&[&key.sign(&signed).unwrap()])])]);
        let public = Cert::read(&cert).unwrap().key.to_vec();
        let signer = sized(&[&sized(&[&signed]), versions, &made, &sized(&[&public])]);
        let scheme = [&(if is_third { THIRD } else { SECOND }).to_le_bytes()[..], &sized(&[&signer])].concat();
        let pair = [&(scheme.len() as u64).to_le_bytes()[..], &scheme].concat();
        let length = (pair.len() as u64 + 24).to_le_bytes();
        let block = [&length[..], &pair, &length, MAGIC].concat();
        end[16..20].copy_from_slice(&((files.len() + block.len()) as u32).to_le_bytes());
        [&files[..], &block, &list, &end].concat()
    }

    #[test]
    fn an_app_tells_what_its_maker_says() {
        for is_third in [false, true] {
            let mut bytes = app("Good Makers", is_third);
            assert_eq!(maker(&source("apk", &bytes)), Maker::Claims("Good Makers".into()));
            bytes[1_100_000] = 9;
            assert_eq!(maker(&source("apk", &bytes)), Maker::Broken);
        }
        for name in ["Android Debug", "Unknown", "x"] {
            assert_eq!(maker(&source("apk", &app(name, false))), Maker::Unknown, "{name}");
        }
        assert_eq!(maker(&source("apk", b"PK\x03\x04 nothing")), Maker::Unknown);
    }

    #[test]
    fn an_app_without_a_block_may_have_the_first_kind() {
        let zip = |name: &str| {
            let mut entry = [&b"PK\x01\x02"[..], &[0; 42]].concat();
            entry[28] = name.len() as u8;
            let end = [&b"PK\x05\x06"[..], &[0; 18]].concat();
            source("zip", &[&entry[..], name.as_bytes(), &end].concat())
        };
        assert_eq!(maker(&zip("META-INF/CERT.RSA")), Maker::Unknown);
        assert_eq!(maker(&zip("classes.dex")), Maker::Unsigned);
    }

    #[test]
    fn a_damaged_block_does_no_harm() {
        let whole = app("Good Makers", true);
        let start = 1_200_000;
        for at in (start..whole.len()).step_by(7) {
            let mut bytes = whole.clone();
            bytes[at] ^= 0xFF;
            assert_ne!(maker(&source("bad", &bytes)), Maker::Claims("Good Makers".into()), "byte {at}");
        }
    }
}
