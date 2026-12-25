//! Reads single parts of a ZIP file. Word, Excel, PowerPoint, LibreOffice and e-books keep their
//! text in such files, and a search must not start a program for each of them.

use miniz_oxide::inflate::decompress_to_vec_with_limit;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

/// The list of the parts is no larger than this in any real document.
const LARGEST_LIST: u64 = 8 << 20;
/// One part, unpacked.
const LARGEST_PART: usize = 24 << 20;

pub struct Part {
    pub name: String,
    method: u16,
    packed: u64,
    start: u64,
}

fn short(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn long(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as u64)
}

fn read(file: &mut File, at: u64, size: u64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(at)).ok()?;
    file.take(size).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 == size).then_some(bytes)
}

/// The parts of a file, in their order. A file that is no ZIP file has none.
pub fn parts(file: &mut File) -> Option<Vec<Part>> {
    let size = file.metadata().ok()?.len();
    // The end of the file says where the list is. A note of up to 64 KB can follow it.
    let tail = size.min(66_000);
    let end = read(file, size - tail, tail)?;
    let at = (0..end.len().saturating_sub(21)).rev().find(|at| end[*at..].starts_with(b"PK\x05\x06"))?;
    let (length, start) = (long(&end, at + 12)?, long(&end, at + 16)?);
    if length > LARGEST_LIST || start + length > size {
        return None;
    }
    let list = read(file, start, length)?;
    let (mut parts, mut at) = (Vec::new(), 0);
    while list.get(at..).is_some_and(|rest| rest.starts_with(b"PK\x01\x02")) {
        let (name, extra, note) = (short(&list, at + 28)?, short(&list, at + 30)?, short(&list, at + 32)?);
        parts.push(Part {
            name: String::from_utf8_lossy(list.get(at + 46..at + 46 + name)?).into_owned(),
            method: short(&list, at + 10)? as u16,
            packed: long(&list, at + 20)?,
            start: long(&list, at + 42)?,
        });
        at += 46 + name + extra + note;
    }
    Some(parts)
}

pub fn unpack(file: &mut File, part: &Part) -> Option<Vec<u8>> {
    let head = read(file, part.start, 30)?;
    let skip = 30 + short(&head, 26)? + short(&head, 28)?;
    if !head.starts_with(b"PK\x03\x04") || part.packed > LARGEST_PART as u64 {
        return None;
    }
    let bytes = read(file, part.start + skip as u64, part.packed)?;
    match part.method {
        0 => Some(bytes),
        8 => decompress_to_vec_with_limit(&bytes, LARGEST_PART).ok(),
        _ => None,
    }
}

/// Makes a small ZIP file. Only the tests need one.
#[cfg(test)]
pub fn pack(parts: &[(&str, &str)]) -> Vec<u8> {
    let (mut all, mut list) = (Vec::new(), Vec::new());
    for (at, (name, text)) in parts.iter().enumerate() {
        // Every second part is packed, the others are kept as they are.
        let packed = if at % 2 == 0 { miniz_oxide::deflate::compress_to_vec(text.as_bytes(), 6) } else { text.as_bytes().to_vec() };
        let start = all.len() as u32;
        let mut facts = Vec::new();
        for number in [20u16, 0, if at % 2 == 0 { 8 } else { 0 }, 0, 0] {
            facts.extend(number.to_le_bytes());
        }
        for number in [0u32, packed.len() as u32, text.len() as u32] {
            facts.extend(number.to_le_bytes());
        }
        facts.extend((name.len() as u16).to_le_bytes());
        facts.extend([0, 0]);
        all.extend([b"PK\x03\x04".as_slice(), &facts, name.as_bytes(), &packed].concat());
        list.extend([b"PK\x01\x02\x14\0".as_slice(), &facts, &[0; 10], &start.to_le_bytes(), name.as_bytes()].concat());
    }
    let start = all.len() as u32;
    all.extend(&list);
    all.extend(b"PK\x05\x06\0\0\0\0");
    all.extend([(parts.len() as u16).to_le_bytes(), (parts.len() as u16).to_le_bytes()].concat());
    all.extend([(list.len() as u32).to_le_bytes(), start.to_le_bytes()].concat());
    all.extend([0, 0]);
    all
}
