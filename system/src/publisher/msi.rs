//! The signature of a Windows installer (.msi). Such a file is a small disk of its own, with folders
//! and files in it ("Compound File Binary"), and the signature is one of the files. The sum is that
//! of all others in the order of their names.

use super::cert::Sum;
use super::{cms, long, short, Maker, Source};
use ring::digest::Context;
use rustls::pki_types::CertificateDer;
use std::collections::HashSet;

const ENTRY: usize = 128;
const MOST_ENTRIES: usize = 200_000;
/// The list of all sectors. This is enough for a file of 8 GB.
const LONGEST_LIST: usize = 64 << 20;
const DEEPEST: usize = 20;
const LAST: u32 = 0xFFFF_FFFA;
const NONE: u32 = 0xFFFF_FFFF;

struct Disk<'a> {
    file: &'a Source,
    /// How large a sector is, as a power of two.
    shift: u32,
    small_shift: u32,
    /// Smaller files lie in smaller sectors, all together in one file.
    small_below: u32,
    next: Vec<u32>,
    small_next: Vec<u32>,
    small_files: Vec<u32>,
    entries: Vec<u8>,
}

struct Entry<'a> {
    bytes: &'a [u8],
}

impl Entry<'_> {
    /// With the zero at its end, which counts for the order.
    fn name(&self) -> &[u8] {
        let size = usize::from(short(self.bytes, 64).unwrap_or(0)).min(64);
        &self.bytes[..size]
    }
    fn is(&self, name: &str) -> bool {
        self.name().chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).eq(name.encode_utf16().chain([0]))
    }
    fn kind(&self) -> u8 {
        self.bytes[66]
    }
    fn number(&self, at: usize) -> u32 {
        long(self.bytes, at).unwrap_or(NONE)
    }
    fn size(&self) -> u32 {
        self.number(120)
    }
    fn add_facts(&self, sum: &mut Context) {
        let (name, bytes) = (self.name(), self.bytes);
        if self.kind() != ROOT {
            sum.update(&name[..name.len().saturating_sub(2)]);
        }
        sum.update(if self.kind() == STREAM { &bytes[120..124] } else { &bytes[80..96] });
        sum.update(&bytes[96..100]);
        if self.kind() != ROOT {
            sum.update(&bytes[100..116]);
        }
    }
}

const FOLDER: u8 = 1;
const STREAM: u8 = 2;
const ROOT: u8 = 5;

fn numbers(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    bytes.chunks_exact(4).map(|part| u32::from_le_bytes([part[0], part[1], part[2], part[3]]))
}

/// The sectors of one file, one after the other. No chain is longer than the list, so a ring ends.
fn chain(next: &[u32], first: u32, most: usize) -> Option<Vec<u32>> {
    let mut all = Vec::new();
    let mut at = first;
    while at < LAST {
        if all.len() >= most.min(next.len()) {
            return None;
        }
        all.push(at);
        at = *next.get(at as usize)?;
    }
    Some(all)
}

impl<'a> Disk<'a> {
    fn sector(&self, number: u32) -> u64 {
        (u64::from(number) + 1) << self.shift
    }

    fn read(file: &'a Source) -> Option<Self> {
        let head = file.take(0, 512)?;
        let (shift, small_shift) = (u32::from(short(&head, 30)?), u32::from(short(&head, 32)?));
        if ![9, 12].contains(&shift) || small_shift != 6 {
            return None;
        }
        let size = 1usize << shift;
        let mut disk = Disk { file, shift, small_shift, small_below: long(&head, 56)?, next: Vec::new(), small_next: Vec::new(), small_files: Vec::new(), entries: Vec::new() };
        let part = |disk: &Disk, number: u32| file.take(disk.sector(number), size);
        // Where the list lies: the first places are in the head, more of them in a chain.
        let mut places: Vec<u32> = numbers(&head[76..]).filter(|place| *place < LAST).collect();
        let mut more = long(&head, 68)?;
        // Bounded, because a chain that leads back to itself would have no end.
        for _ in 0..LONGEST_LIST / size {
            if more >= LAST {
                break;
            }
            let list = part(&disk, more)?;
            let (here, others) = list.split_at(size - 4);
            places.extend(numbers(here).filter(|place| *place < LAST));
            more = numbers(others).next()?;
        }
        if places.len() * size > LONGEST_LIST {
            return None;
        }
        for place in places {
            let list = part(&disk, place)?;
            disk.next.extend(numbers(&list));
        }
        let most = MOST_ENTRIES * ENTRY / size;
        for place in chain(&disk.next, long(&head, 48)?, most)? {
            disk.entries.extend(part(&disk, place)?);
        }
        for place in chain(&disk.next, long(&head, 60)?, LONGEST_LIST / size)? {
            let list = part(&disk, place)?;
            disk.small_next.extend(numbers(&list));
        }
        let root = disk.entry(0).filter(|root| root.kind() == ROOT)?.number(116);
        disk.small_files = chain(&disk.next, root, usize::MAX)?;
        Some(disk)
    }

    fn entry(&self, number: u32) -> Option<Entry<'_>> {
        let start = (number as usize).checked_mul(ENTRY)?;
        Some(Entry { bytes: self.entries.get(start..start.checked_add(ENTRY)?)? })
    }

    /// What is in a folder, in the order in which it is signed.
    fn inside(&self, folder: &Entry, seen: &mut HashSet<u32>) -> Option<Vec<Entry<'_>>> {
        let mut found = Vec::new();
        let mut waiting = vec![folder.number(76)];
        while let Some(number) = waiting.pop() {
            if number == NONE {
                continue;
            }
            // Each entry is in one place only.
            if !seen.insert(number) {
                return None;
            }
            let entry = self.entry(number)?;
            waiting.extend([entry.number(68), entry.number(72)]);
            if ![FOLDER, STREAM].contains(&entry.kind()) {
                return None;
            }
            found.push(entry);
        }
        found.sort_by(|one, other| one.name().cmp(other.name()));
        Some(found)
    }

    /// Calls `tell` with where the parts of a stream lie in the file.
    fn parts(&self, stream: &Entry, mut tell: impl FnMut(u64, u64) -> Option<()>) -> Option<()> {
        let mut left = u64::from(stream.size());
        if left == 0 {
            return Some(());
        }
        let is_small = stream.size() < self.small_below;
        let (next, shift) = if is_small { (&self.small_next, self.small_shift) } else { (&self.next, self.shift) };
        for number in chain(next, stream.number(116), usize::MAX)? {
            let start = if is_small {
                let place = u64::from(number) << shift;
                self.sector(*self.small_files.get((place >> self.shift) as usize)?) + place % (1 << self.shift)
            } else {
                self.sector(number)
            };
            let size = left.min(1 << shift);
            tell(start, start + size)?;
            left -= size;
            if left == 0 {
                return Some(());
            }
        }
        None
    }

    fn bytes(&self, stream: &Entry, most: u32) -> Option<Vec<u8>> {
        if stream.size() > most {
            return None;
        }
        let mut all = Vec::new();
        self.parts(stream, |from, to| Some(all.extend(self.file.take(from, (to - from) as usize)?)))?;
        Some(all)
    }

    /// Adds up all streams of a folder, and after them its own number.
    fn add(&self, sum: &mut Context, folder: &Entry, depth: usize, seen: &mut HashSet<u32>) -> Option<()> {
        for entry in self.inside(folder, seen)? {
            match entry.kind() {
                FOLDER if depth < DEEPEST => self.add(sum, &entry, depth + 1, seen)?,
                FOLDER => return None,
                _ if depth == 0 && (entry.is(SIGNATURE) || entry.is(MORE)) => {}
                _ => self.add_stream(sum, &entry)?,
            }
        }
        sum.update(&folder.bytes[80..96]);
        Some(())
    }

    /// Most streams lie in one piece, which is read as one.
    fn add_stream(&self, sum: &mut Context, stream: &Entry) -> Option<()> {
        let mut run = (0, 0);
        self.parts(stream, |from, to| {
            if from != run.1 {
                self.file.add(sum, run.0, run.1)?;
                run.0 = from;
            }
            run.1 = to;
            Some(())
        })?;
        self.file.add(sum, run.0, run.1)
    }

    /// Newer signatures are also for names, sizes and times.
    fn add_facts(&self, sum: &mut Context, folder: &Entry, depth: usize, seen: &mut HashSet<u32>) -> Option<()> {
        folder.add_facts(sum);
        for entry in self.inside(folder, seen)? {
            match entry.kind() {
                FOLDER if depth < DEEPEST => self.add_facts(sum, &entry, depth + 1, seen)?,
                FOLDER => return None,
                _ if depth == 0 && (entry.is(SIGNATURE) || entry.is(MORE)) => {}
                _ => entry.add_facts(sum),
            }
        }
        Some(())
    }

    fn sum(&self, sum: Sum, with_facts: bool) -> Option<Vec<u8>> {
        let root = self.entry(0)?;
        let mut all = sum.start();
        if with_facts {
            let mut facts = sum.start();
            self.add_facts(&mut facts, &root, 0, &mut HashSet::new())?;
            all.update(facts.finish().as_ref());
        }
        self.add(&mut all, &root, 0, &mut HashSet::new())?;
        Some(all.finish().as_ref().to_vec())
    }
}

const SIGNATURE: &str = "\u{5}DigitalSignature";
const MORE: &str = "\u{5}MsiDigitalSignatureEx";

pub fn maker(file: &Source, roots: &[CertificateDer], now: u64) -> Maker {
    let Some(disk) = Disk::read(file) else { return Maker::Broken };
    let first = disk.entry(0).and_then(|root| disk.inside(&root, &mut HashSet::new()));
    let Some(first) = first else { return Maker::Broken };
    let Some(signature) = first.iter().find(|entry| entry.is(SIGNATURE)) else { return Maker::Unsigned };
    let Some(signature) = disk.bytes(signature, 32 << 20) else { return Maker::Broken };
    let with_facts = first.iter().any(|entry| entry.is(MORE));
    // A file whose parts do not fit together is not the one that was signed.
    let sum_of = |sum: Sum| Some(disk.sum(sum, with_facts).unwrap_or_default());
    cms::maker(&signature, &sum_of, roots, now)
}

#[cfg(test)]
mod tests {
    use super::super::cms::tests::{Trial, NOW};
    use super::super::tests::source;
    use super::*;

    /// The smallest such disk: head, list of sectors, entries, list of small sectors, small files.
    /// One stream is large and has sectors of its own.
    fn disk(streams: &[(&str, &[u8])]) -> Vec<u8> {
        const SIZE: usize = 512;
        let small: Vec<bool> = streams.iter().map(|(_, bytes)| bytes.len() < 4096).collect();
        let folders = (streams.len() + 1).div_ceil(4);
        let (mut small_next, mut small_files) = (Vec::<u32>::new(), Vec::<u8>::new());
        let mut starts = vec![0u32; streams.len()];
        for (i, (_, bytes)) in streams.iter().enumerate().filter(|(i, _)| small[*i]) {
            let count = bytes.len().div_ceil(64) as u32;
            starts[i] = small_next.len() as u32;
            (1..count).for_each(|_| small_next.push(small_next.len() as u32 + 1));
            small_next.push(0xFFFF_FFFE);
            small_files.extend(*bytes);
            small_files.resize(small_next.len() * 64, 0);
        }
        // The sectors: 0 the list, then the entries, the small list, the small files, the others.
        let small_list = small_next.len().div_ceil(128).max(1);
        let small_sectors = small_files.len().div_ceil(SIZE).max(1);
        let mut next = vec![0xFFFF_FFFD];
        let mut take = |count: usize| {
            let start = next.len() as u32;
            (1..count).for_each(|_| next.push(next.len() as u32 + 1));
            next.push(0xFFFF_FFFE);
            start
        };
        let (entries_at, list_at, files_at) = (take(folders), take(small_list), take(small_sectors));
        for (i, (_, bytes)) in streams.iter().enumerate().filter(|(i, _)| !small[*i]) {
            starts[i] = take(bytes.len().div_ceil(SIZE));
        }
        assert!(next.len() <= 128);
        let entry = |name: &str, kind: u8, right: u32, child: u32, start: u32, size: usize| {
            let mut bytes = vec![0; ENTRY];
            let name: Vec<u8> = name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            bytes[..name.len()].copy_from_slice(&name);
            bytes[64] = name.len() as u8;
            bytes[66] = kind;
            for (at, value) in [(68, NONE), (72, right), (76, child), (116, start), (120, size as u32)] {
                bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
            bytes[80] = kind;
            bytes
        };
        let mut head = vec![0; SIZE];
        head[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        (head[30], head[32]) = (9, 6);
        for (at, value) in [(44, 1), (48, entries_at), (56, 4096), (60, list_at), (64, small_list as u32), (68, 0xFFFF_FFFE), (76, 0)] {
            head[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        head[80..].fill(0xFF);
        let mut entries = entry("Root Entry", ROOT, NONE, if streams.is_empty() { NONE } else { 1 }, files_at, small_files.len());
        for (i, (name, bytes)) in streams.iter().enumerate() {
            let right = if i + 1 < streams.len() { i as u32 + 2 } else { NONE };
            entries.extend(entry(name, STREAM, right, NONE, starts[i], bytes.len()));
        }
        let sector = |mut bytes: Vec<u8>, count: usize| {
            bytes.resize(count * SIZE, 0);
            bytes
        };
        let words = |list: &[u32]| list.iter().flat_map(|one| one.to_le_bytes()).collect::<Vec<u8>>();
        let mut list = words(&next);
        list.resize(SIZE, 0xFF);
        let mut all = [head, list, sector(entries, folders), sector(words(&small_next), small_list), sector(small_files, small_sectors)].concat();
        for (_, bytes) in streams.iter().filter(|(_, bytes)| bytes.len() >= 4096) {
            all.extend(sector(bytes.to_vec(), bytes.len().div_ceil(SIZE)));
        }
        all
    }

    fn sum(bytes: &[u8], with_facts: bool) -> Vec<u8> {
        let file = source("sum", bytes);
        Disk::read(&file).unwrap().sum(Sum::Sha256, with_facts).unwrap()
    }

    #[test]
    fn an_installer_tells_who_signed_it() {
        let trial = Trial::new();
        let large = vec![5; 9000];
        let look = |bytes: &[u8]| maker(&source("msi", bytes), &trial.roots(), NOW);
        let plain = [("b", &b"second"[..]), ("a", &large[..]), ("c", &[3; 100][..])];
        assert_eq!(look(&disk(&plain)), Maker::Unsigned);
        // By hand: the streams by their names, and the number of the root.
        let mut root = [0; 16];
        root[0] = ROOT;
        assert_eq!(sum(&disk(&plain), false), Sum::Sha256.of(&[&large[..], b"second", &[3; 100], &root].concat()).as_ref());

        for with_facts in [false, true] {
            let mut all = plain.to_vec();
            if with_facts {
                all.push((MORE, &[0; 32]));
            }
            let signature = trial.signature(&sum(&disk(&all), with_facts));
            all.push((SIGNATURE, &signature));
            let whole = disk(&all);
            assert_eq!(look(&whole), Maker::Known("Good Makers".into()));
            let mut bad = whole.clone();
            let at = bad.windows(6).position(|part| part == b"second").unwrap();
            bad[at] = b'S';
            assert_eq!(look(&bad), Maker::Broken);
        }
    }

    #[test]
    fn a_damaged_disk_does_no_harm() {
        let trial = Trial::new();
        let whole = disk(&[("a", b"one"), (SIGNATURE, &trial.signature(&[0; 32]))]);
        for at in 0..1536 {
            for value in [0, 1, 0xFF] {
                let mut bytes = whole.clone();
                bytes[at] = value;
                assert!(!matches!(maker(&source("bad", &bytes), &trial.roots(), NOW), Maker::Known(_)));
            }
        }
        for size in [8, 511, 600, 1400] {
            assert_eq!(maker(&source("cut", &whole[..size]), &trial.roots(), NOW), Maker::Broken);
        }
    }
}
