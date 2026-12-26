//! Who made a downloaded program. Its signature says so, and a name counts only when everything
//! behind it is right: the file is the one that was signed, and somebody whom the system trusts has
//! checked the maker. Android apps and AppImages have only what their maker says, because nobody
//! checks it, and the page has other words for that. The files come from anywhere, so nothing in
//! them is run, every place and length is checked, and each part that is read has a limit.

mod apk;
mod appimage;
mod cert;
mod cms;
mod der;
mod msi;
mod pe;

use crate::files::existing;
use crate::reader;
use crate::run::Answer;
use ring::digest::Context;
use serde_json::{json, Value};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// More is never needed in one piece.
const LARGEST: usize = 64 << 20;
const PIECE: usize = 1 << 20;

#[derive(Clone, Debug, PartialEq)]
pub enum Maker {
    /// A name that somebody has checked.
    Known(String),
    /// A name that the maker gave to itself.
    Claims(String),
    Unsigned,
    /// The file is not the one that was signed, or the signature makes no sense.
    Broken,
    /// Signed, but by nobody whom this computer can check.
    Unknown,
}

impl Maker {
    pub fn view(&self) -> Value {
        match self {
            Maker::Known(name) => json!({ "is": "known", "name": name }),
            Maker::Claims(name) => json!({ "is": "claims", "name": name }),
            Maker::Unsigned => json!({ "is": "unsigned" }),
            Maker::Broken => json!({ "is": "broken" }),
            Maker::Unknown => json!({ "is": "unknown" }),
        }
    }
}

/// A file that is read in parts.
struct Source {
    file: File,
    size: u64,
}

impl Source {
    fn open(path: &Path) -> std::io::Result<Self> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        Ok(Source { file, size })
    }

    fn take(&self, at: u64, size: usize) -> Option<Vec<u8>> {
        if size > LARGEST || at.checked_add(size as u64)? > self.size {
            return None;
        }
        let mut bytes = vec![0; size];
        self.file.read_exact_at(&mut bytes, at).ok()?;
        Some(bytes)
    }

    /// Adds a part of the file to a sum.
    fn add(&self, sum: &mut Context, from: u64, to: u64) -> Option<()> {
        if from > to || to > self.size {
            return None;
        }
        let mut bytes = vec![0; PIECE.min((to - from) as usize)];
        let mut at = from;
        while at < to {
            let size = (PIECE as u64).min(to - at) as usize;
            self.file.read_exact_at(&mut bytes[..size], at).ok()?;
            sum.update(&bytes[..size]);
            at += size as u64;
        }
        Some(())
    }
}

fn short(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn long(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn huge(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

pub fn maker_of(path: &Path) -> std::io::Result<Maker> {
    let source = Source::open(path)?;
    let start = source.take(0, 16.min(source.size as usize)).unwrap_or_default();
    Ok(match start.as_slice() {
        [b'M', b'Z', ..] => pe::maker(&source, &cert::roots(), now()),
        [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, ..] => msi::maker(&source, &cert::roots(), now()),
        [b'P', b'K', 3, 4, ..] => apk::maker(&source),
        [0x7F, b'E', b'L', b'F', ..] => appimage::maker(&source),
        // A script, or something else that has no place for a signature.
        _ => Maker::Unsigned,
    })
}

/// The SHA-256 of a whole file.
pub fn sum(path: &Path) -> std::io::Result<String> {
    let source = Source::open(path)?;
    let mut sum = cert::Sum::Sha256.start();
    source.add(&mut sum, 0, source.size).ok_or(std::io::ErrorKind::UnexpectedEof)?;
    Ok(sum.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// { is, name } for the page.
pub fn of(path: &str) -> Answer<Value> {
    let file = existing(path)?;
    if !file.is_file() {
        return Err("This is not a file".into());
    }
    let maker = reader::maker(&file).ok_or("This file could not be read")?;
    maker["error"].as_str().map_or(Ok(maker.clone()), |reason| Err(reason.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A file with these bytes, only as long as the test needs it.
    pub fn source(name: &str, bytes: &[u8]) -> Source {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!("uos-publisher-{}-{}-{name}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        std::fs::write(&path, bytes).unwrap();
        let source = Source::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        source
    }

    #[test]
    fn nothing_is_read_behind_the_end() {
        let file = source("end", b"0123456789");
        assert_eq!(file.take(8, 2).unwrap(), b"89");
        assert!(file.take(9, 2).is_none() && file.take(u64::MAX, 2).is_none() && file.take(0, LARGEST + 1).is_none());
        let mut sum = Context::new(&ring::digest::SHA256);
        assert!(file.add(&mut sum, 3, 11).is_none() && file.add(&mut sum, 5, 4).is_none());
        file.add(&mut sum, 0, 10).unwrap();
        assert_eq!(sum.finish().as_ref(), ring::digest::digest(&ring::digest::SHA256, b"0123456789").as_ref());
    }

    /// Real programs, when somebody names them: UOS_PROGRAMS="/a/x.exe:/b/y.msi" cargo test real -- --nocapture
    #[test]
    fn real_programs_can_be_tried() {
        for path in std::env::var("UOS_PROGRAMS").unwrap_or_default().split(':').filter(|path| !path.is_empty()) {
            println!("{path}: {:?}", maker_of(Path::new(path)));
        }
    }
}
