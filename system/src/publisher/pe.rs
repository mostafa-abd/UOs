//! The signature of a Windows program (.exe). It lies at the end of the file, and the sum is that of
//! everything else, without the two places in the head that change when it is put there.

use super::{cms, long, short, Maker, Source};
use rustls::pki_types::CertificateDer;

/// The table can hold more than the signature, but not this much.
const LARGEST: u32 = 32 << 20;
/// PKCS #7
const KIND: u16 = 2;

struct Places {
    /// The control sum of the head, and the line that says where the signature lies.
    control: u64,
    line: u64,
    table: u64,
    size: u32,
}

/// Nothing when this is no program for Windows, such as one for DOS.
fn places(file: &Source) -> Option<Places> {
    let at = u64::from(long(&file.take(0, 64)?, 60)?);
    let head = file.take(at, 24 + 2)?;
    if !head.starts_with(b"PE\0\0") {
        return None;
    }
    let options = at + 24;
    // The lists are further back in 64-bit programs. The fifth one is that of signatures.
    let lists = match short(&head, 24)? {
        0x10B => 96,
        0x20B => 112,
        _ => return None,
    };
    let control = options + 64;
    let line = options + lists + 4 * 8;
    let count = long(&file.take(options + lists - 4, 4)?, 0)?;
    let line_ends = lists + 5 * 8 <= u64::from(short(&head, 20)?);
    if count < 5 || !line_ends {
        return Some(Places { control, line, table: 0, size: 0 });
    }
    let place = file.take(line, 8)?;
    Some(Places { control, line, table: long(&place, 0)?.into(), size: long(&place, 4)? })
}

pub fn maker(file: &Source, roots: &[CertificateDer], now: u64) -> Maker {
    let Some(places) = places(file) else { return Maker::Unsigned };
    let Places { control, line, table, size } = places;
    if size == 0 {
        return Maker::Unsigned;
    }
    let end = table + u64::from(size);
    if table < line + 8 || end > file.size || !(8..=LARGEST).contains(&size) {
        return Maker::Broken;
    }
    let signature = || {
        let head = file.take(table, 8)?;
        let length = long(&head, 0)?;
        if short(&head, 6)? != KIND || length < 8 || length > size {
            return None;
        }
        file.take(table + 8, length as usize - 8)
    };
    let Some(signature) = signature() else { return Maker::Broken };
    let sum_of = |sum: super::cert::Sum| {
        let mut all = sum.start();
        for (from, to) in [(0, control), (control + 4, line), (line + 8, table), (end, file.size)] {
            file.add(&mut all, from, to)?;
        }
        Some(all.finish().as_ref().to_vec())
    };
    cms::maker(&signature, &sum_of, roots, now)
}

#[cfg(test)]
mod tests {
    use super::super::cert::Sum;
    use super::super::cms::tests::{Trial, NOW};
    use super::super::tests::source;
    use super::*;

    /// A program with only a head, for 64 or 32 bits, and with a signature at its end.
    fn program(wide: bool, sign: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let mut bytes = vec![0; 64 + 24 + 240 + 72];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60] = 64;
        bytes[64..68].copy_from_slice(b"PE\0\0");
        bytes[84] = 240;
        let kind: u16 = if wide { 0x20B } else { 0x10B };
        bytes[88..90].copy_from_slice(&kind.to_le_bytes());
        let lists = 88 + if wide { 112 } else { 96 };
        bytes[lists - 4] = 16;
        let line = lists + 32;
        let sum = Sum::Sha256.of(&[&bytes[..88 + 64], &bytes[88 + 68..line], &bytes[line + 8..]].concat());
        let signature = sign(sum.as_ref());
        if signature.is_empty() {
            return bytes;
        }
        let (table, size) = (bytes.len() as u32, signature.len() as u32 + 8);
        bytes[line..line + 4].copy_from_slice(&table.to_le_bytes());
        bytes[line + 4..line + 8].copy_from_slice(&size.to_le_bytes());
        bytes.extend(size.to_le_bytes());
        bytes.extend([0, 2, 2, 0]);
        bytes.extend(signature);
        bytes
    }

    #[test]
    fn a_program_tells_who_signed_it() {
        let trial = Trial::new();
        let look = |bytes: &[u8]| maker(&source("pe", bytes), &trial.roots(), NOW);
        for wide in [true, false] {
            let mut bytes = program(wide, |sum| trial.signature(sum));
            assert_eq!(look(&bytes), Maker::Known("Good Makers".into()));
            // The control sum may change, and nothing else.
            bytes[88 + 64] = 9;
            assert_eq!(look(&bytes), Maker::Known("Good Makers".into()));
            assert_eq!(look(&[&bytes[..], b"more"].concat()), Maker::Broken);
            assert_eq!(look(&bytes[..bytes.len() - 1]), Maker::Broken);
            bytes[70] = 9;
            assert_eq!(look(&bytes), Maker::Broken);
            assert_eq!(look(&program(wide, |_| Vec::new())), Maker::Unsigned);
        }
        assert_eq!(look(b"MZ"), Maker::Unsigned);
    }

    #[test]
    fn odd_heads_do_no_harm() {
        let trial = Trial::new();
        let whole = program(true, |sum| trial.signature(sum));
        for at in 0..400 {
            for value in [0, 0x7F, 0xFF] {
                let mut bytes = whole.clone();
                bytes[at] = value;
                if let Maker::Known(name) = maker(&source("odd", &bytes), &trial.roots(), NOW) {
                    assert_eq!(name, "Good Makers");
                }
            }
        }
    }
}
