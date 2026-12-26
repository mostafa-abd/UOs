//! Looks into an .apk before Android gets it: whether it is an app at all, and for which
//! processors it was made. An .apk is a zip file, and only its list of names is read.

use crate::run::Answer;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

const LIST_END: &[u8] = b"PK\x05\x06";
const LIST_ENTRY: &[u8] = b"PK\x01\x02";
const LONGEST_LIST: u64 = 64_000_000;

fn number(bytes: &[u8], at: usize, size: usize) -> Option<u64> {
    let part = bytes.get(at..at + size)?;
    Some(part.iter().rev().fold(0, |all, byte| all << 8 | u64::from(*byte)))
}

fn names(mut file: impl Read + Seek) -> Option<Vec<String>> {
    let size = file.seek(SeekFrom::End(0)).ok()?;
    // The end of the list is followed by a remark of at most 65535 bytes.
    file.seek(SeekFrom::Start(size.saturating_sub(65_557))).ok()?;
    let mut end = Vec::new();
    file.by_ref().take(65_557).read_to_end(&mut end).ok()?;
    let place = end.windows(4).rposition(|part| part == LIST_END)?;
    let (length, start) = (number(&end, place + 12, 4)?, number(&end, place + 16, 4)?);
    if length > LONGEST_LIST || start + length > size {
        return None;
    }
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut list = Vec::new();
    file.take(length).read_to_end(&mut list).ok()?;

    let mut found = Vec::new();
    let mut at = 0;
    while list.get(at..at + 4) == Some(LIST_ENTRY) {
        let part = |offset| number(&list, at + offset, 2).map(|size| size as usize);
        let (name, extra, remark) = (part(28)?, part(30)?, part(32)?);
        found.push(String::from_utf8_lossy(list.get(at + 46..at + 46 + name)?).into_owned());
        at += 46 + name + extra + remark;
    }
    Some(found)
}

/// Fails with a reason when Android on this computer cannot run the app.
fn check_names(names: &[String], wide: bool) -> Answer<()> {
    if !names.iter().any(|name| name == "AndroidManifest.xml") {
        return Err("This is not an Android app, or the file is damaged".into());
    }
    let mut processors = names.iter().filter_map(|name| name.strip_prefix("lib/")?.split_once('/')).map(|(name, _)| name).peekable();
    // An app without such a folder has no parts that depend on the processor.
    if processors.peek().is_none() || processors.any(|name| name == "x86" || (wide && name == "x86_64")) {
        return Ok(());
    }
    Err("This app was made only for the processors of phones (ARM). Search for a version for x86 or x86_64".into())
}

pub fn check(file: File, wide: bool) -> Answer<()> {
    let names = names(file).ok_or("This is not an Android app, or the file is damaged")?;
    check_names(&names, wide)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn zip(names: &[&str]) -> Vec<u8> {
        let mut bytes = b"PK\x03\x04 the files".to_vec();
        let start = bytes.len() as u32;
        for name in names {
            let mut entry = vec![0; 46];
            entry[..4].copy_from_slice(LIST_ENTRY);
            entry[28] = name.len() as u8;
            entry[30] = 3;
            entry.extend(name.as_bytes());
            entry.extend([7; 3]);
            bytes.extend(entry);
        }
        let mut end = vec![0; 22];
        end[..4].copy_from_slice(LIST_END);
        end[12..16].copy_from_slice(&(bytes.len() as u32 - start).to_le_bytes());
        end[16..20].copy_from_slice(&start.to_le_bytes());
        bytes.extend(end);
        bytes
    }

    fn look(files: &[&str], wide: bool) -> Answer<()> {
        check_names(&names(Cursor::new(zip(files))).unwrap(), wide)
    }

    #[test]
    fn apps_for_other_processors_are_known_before_anything_is_downloaded() {
        assert_eq!(look(&["AndroidManifest.xml", "classes.dex"], true), Ok(()));
        assert_eq!(look(&["lib/arm64-v8a/a.so", "lib/x86_64/a.so", "AndroidManifest.xml"], true), Ok(()));
        assert_eq!(look(&["lib/x86/a.so", "AndroidManifest.xml"], false), Ok(()));
        assert!(look(&["lib/x86_64/a.so", "AndroidManifest.xml"], false).is_err());
        assert!(look(&["lib/arm64-v8a/a.so", "AndroidManifest.xml"], true).unwrap_err().contains("ARM"));
        assert!(look(&["readme.txt"], true).unwrap_err().contains("not an Android app"));
    }

    #[test]
    fn damaged_files_are_refused() {
        for bytes in [&b""[..], b"PK", b"MZ no zip at all"] {
            assert_eq!(names(Cursor::new(bytes)), None);
        }
        let whole = zip(&["AndroidManifest.xml", "a"]);
        for at in 0..whole.len() {
            let mut bytes = whole.clone();
            bytes[at] = 0xff;
            // It may still find something, but it never fails in another way.
            let _ = names(Cursor::new(bytes));
            let _ = names(Cursor::new(&whole[..at]));
        }
    }
}
