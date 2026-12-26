//! The first and last sectors of a disk, where its partition table is. A new table takes over with a
//! few short writes, in an order that leaves a whole table after each of them. The old one is kept in
//! a folder, so that it can come back. The installer uses this, and the keeper when Windows goes.

use crate::run::{run, Answer};
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::Path;

/// On the partition of Windows.
pub const UNDO: &str = "Universal OS Undo";
const NOTE: &str = "undo.json";
pub const FRONT: &str = "first.bin";
pub const BACK: &str = "last.bin";

/// The sectors before the first partition and behind the last one.
#[derive(Clone, Debug, PartialEq)]
pub struct Ends {
    pub front: Vec<u8>,
    pub back: Vec<u8>,
    /// Bytes of the disk, and of one sector.
    pub size: u64,
    pub sector: u64,
}

/// The table of which kind takes over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum To {
    /// Its first sector only says that the table lies behind it, so it goes last.
    Gpt,
    /// All of it is in the first sector, and what lies behind does not matter. So it goes first.
    Mbr,
}

impl Ends {
    /// `front` and `back` are numbers of sectors.
    pub fn read(disk: &File, size: u64, sector: u64, (front, back): (u64, u64)) -> std::io::Result<Self> {
        let mut ends = Ends { front: vec![0; (front * sector) as usize], back: vec![0; (back * sector) as usize], size, sector };
        disk.read_exact_at(&mut ends.front, 0)?;
        disk.read_exact_at(&mut ends.back, size - back * sector)?;
        Ok(ends)
    }

    /// What is written, one after the other. The disk has to say that it holds one of them before the
    /// next one begins. After each of them, the old or the new table is whole.
    fn steps(&self, to: To) -> [(u64, &[u8]); 3] {
        let (first, rest) = self.front.split_at(self.sector as usize);
        let back = (self.size - self.back.len() as u64, &self.back[..]);
        let rest = (self.sector, rest);
        match to {
            To::Gpt => [back, rest, (0, first)],
            To::Mbr => [(0, first), rest, back],
        }
    }

    /// Writes only the sectors that are different from those of `now`, so each step is as short as it
    /// can be.
    pub fn write(&self, disk: &File, now: &Ends, to: To) -> std::io::Result<()> {
        let sector = self.sector as usize;
        for ((at, new), (_, old)) in self.steps(to).into_iter().zip(now.steps(to)) {
            let is_new = |number: &usize| new[number * sector..][..sector] != old[number * sector..][..sector];
            let count = new.len() / sector;
            let (Some(first), Some(last)) = ((0..count).find(is_new), (0..count).rev().find(is_new)) else { continue };
            disk.write_all_at(&new[first * sector..(last + 1) * sector], at + (first * sector) as u64)?;
            disk.sync_all()?;
            #[cfg(test)]
            tests::power()?;
        }
        Ok(())
    }

    pub fn lengths(&self) -> (u64, u64) {
        (self.front.len() as u64 / self.sector, self.back.len() as u64 / self.sector)
    }
}

/// Past the memory of the kernel, which may know these sectors from before.
fn open(disk: &str, write: bool) -> Answer<File> {
    run("blockdev", &["--flushbufs", disk], 60)?;
    OpenOptions::new().read(true).write(write).custom_flags(libc::O_CLOEXEC).open(disk).map_err(|error| format!("The disk could not be opened ({error})"))
}

pub fn ends_of(disk: &str, size: u64, sector: u64, lengths: (u64, u64)) -> Answer<Ends> {
    Ends::read(&open(disk, false)?, size, sector, lengths).map_err(|error| format!("The disk could not be read ({error})"))
}

/// Lets the new ends take over. The disk must still have those that were there before.
pub fn switch(disk: &str, before: &Ends, after: &Ends, to: To) -> Answer<()> {
    let file = open(disk, true)?;
    let now = Ends::read(&file, before.size, before.sector, before.lengths()).map_err(|error| error.to_string())?;
    if now != *before || after.lengths() != before.lengths() || after.size != before.size {
        return Err("The partition table has changed in the meantime".into());
    }
    after.write(&file, &now, to).map_err(|error| format!("The new partition table could not be written ({error})"))?;
    if Ends::read(&file, after.size, after.sector, after.lengths()).ok().as_ref() != Some(after) {
        return Err("The disk does not hold the partition table that was written".into());
    }
    Ok(())
}

/* ---------- What is kept to go back ---------- */

/// What the folder on the partition of Windows says.
#[derive(Clone, Debug)]
pub struct Undo {
    pub before: Ends,
    /// Whether the table from before is a GPT.
    pub gpt: bool,
    /// The names of the partitions that Universal OS made. A disk that has one was switched.
    pub parts: Vec<String>,
}

fn sum(bytes: &[u8]) -> String {
    digest(&SHA256, bytes).as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Writes a file and waits until the disk has it.
fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let file = File::create(path)?;
    file.write_all_at(bytes, 0)?;
    file.sync_all()
}

impl Undo {
    pub fn new(before: Ends, gpt: bool, parts: Vec<String>) -> Self {
        Undo { before, gpt, parts }
    }

    fn note(&self) -> Value {
        json!({
            "version": 1, "size": self.before.size, "sector": self.before.sector, "table": if self.gpt { "gpt" } else { "dos" },
            "parts": self.parts, "first": sum(&self.before.front), "last": sum(&self.before.back),
        })
    }

    /// The note comes last, so a folder without one is not complete and does not count.
    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        match fs::remove_file(folder.join(NOTE)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => fs::create_dir_all(folder)?,
        }
        put(&folder.join(FRONT), &self.before.front)?;
        put(&folder.join(BACK), &self.before.back)?;
        put(&folder.join(NOTE), format!("{}\n", self.note()).as_bytes())
    }

    /// Nothing when there is none, or when it is damaged.
    pub fn load(folder: &Path) -> Option<Self> {
        let note: Value = serde_json::from_str(&fs::read_to_string(folder.join(NOTE)).ok()?).ok()?;
        let (front, back) = (fs::read(folder.join(FRONT)).ok()?, fs::read(folder.join(BACK)).ok()?);
        let (size, sector) = (note["size"].as_u64()?, note["sector"].as_u64()?);
        let good = note["version"] == 1
            && note["first"] == sum(&front).as_str()
            && note["last"] == sum(&back).as_str()
            && sector.is_power_of_two()
            && (512..=4096).contains(&sector)
            && front.len() as u64 > sector
            && [&front, &back].iter().all(|bytes| !bytes.is_empty() && bytes.len() as u64 % sector == 0 && bytes.len() <= 1 << 20)
            && size > (front.len() + back.len()) as u64;
        let parts = note["parts"].as_array()?.iter().filter_map(|part| part.as_str().map(str::to_owned)).collect();
        good.then_some(Undo { before: Ends { front, back, size, sector }, gpt: note["table"] == "gpt", parts })
    }

    /// Whether the table on the disk, from "sfdisk --json", is the one that Universal OS made.
    pub fn is_switched(&self, table: &Value) -> bool {
        let entries = table["partitiontable"]["partitions"].as_array().into_iter().flatten();
        entries.filter_map(|entry| entry["uuid"].as_str()).any(|uuid| self.parts.iter().any(|part| part.eq_ignore_ascii_case(uuid)))
    }

    /// Puts the old table back. The disk must be the one that it was taken from.
    pub fn go_back(&self, disk: &str, size: u64) -> Answer<()> {
        if size != self.before.size {
            return Err("What was kept to go back belongs to another disk".into());
        }
        let now = ends_of(disk, size, self.before.sector, self.before.lengths())?;
        switch(disk, &now, &self.before, if self.gpt { To::Gpt } else { To::Mbr })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::cell::Cell;
    use std::path::PathBuf;

    thread_local! {
        /// After this many writes the power is gone.
        pub static WRITES: Cell<u64> = const { Cell::new(u64::MAX) };
    }

    pub fn power() -> std::io::Result<()> {
        // In a trial on a whole disk, the program ends there, as it does without power.
        static ALL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        if let Some(last) = std::env::var("UOS_POWER").ok().and_then(|last| last.parse::<u64>().ok()) {
            let now = ALL.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            if now >= last {
                eprintln!("The power is gone after {now} writes");
                std::process::exit(9);
            }
        }
        let left = WRITES.get();
        if left != u64::MAX {
            WRITES.set(left.saturating_sub(1));
        }
        if left <= 1 { Err(std::io::Error::other("The power is gone")) } else { Ok(()) }
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("uos-stage-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Folder(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const SIZE: u64 = 4 << 20;

    fn disk(folder: &Folder, byte: u8) -> File {
        let path = folder.0.join("disk");
        fs::write(&path, vec![byte; SIZE as usize]).unwrap();
        OpenOptions::new().read(true).write(true).open(path).unwrap()
    }

    fn ends(byte: u8) -> Ends {
        Ends { front: vec![byte; 1 << 20], back: vec![byte; 33 * 512], size: SIZE, sector: 512 }
    }

    /// The first sector, the rest of the front, and the back. The middle has to be 1 for ever.
    fn seen(disk: &File) -> (u8, u8, u8) {
        let now = Ends::read(disk, SIZE, 512, (2048, 33)).unwrap();
        let one = |bytes: &[u8]| {
            assert!(bytes.iter().all(|byte| *byte == bytes[0]));
            bytes[0]
        };
        let mut middle = vec![0; SIZE as usize - (1 << 20) - 33 * 512];
        disk.read_exact_at(&mut middle, 1 << 20).unwrap();
        assert_eq!(one(&middle), 1, "a partition was written");
        (one(&now.front[..512]), one(&now.front[512..]), one(&now.back))
    }

    #[test]
    fn the_first_sector_decides_and_is_written_alone() {
        let folder = Folder::new("power");
        // From an MBR to a GPT: until the last write, the first sector is the old one, and it is the
        // whole old table. Afterwards everything new is there.
        for (writes, now) in [(1, (1, 1, 2)), (2, (1, 2, 2)), (3, (2, 2, 2))] {
            let disk = disk(&folder, 1);
            WRITES.set(writes);
            assert!(ends(2).write(&disk, &ends(1), To::Gpt).is_err());
            assert_eq!(seen(&disk), now);
        }
        // Back to an MBR: with the first write, the whole old table is there.
        for (writes, now) in [(1, (2, 1, 1)), (2, (2, 2, 1)), (3, (2, 2, 2))] {
            let disk = disk(&folder, 1);
            WRITES.set(writes);
            assert!(ends(2).write(&disk, &ends(1), To::Mbr).is_err());
            assert_eq!(seen(&disk), now);
        }
        WRITES.set(u64::MAX);
    }


    #[test]
    fn what_was_kept_is_whole_or_does_not_count() {
        let folder = Folder::new("undo");
        let place = folder.0.join(UNDO);
        assert!(Undo::load(&place).is_none());
        let undo = Undo::new(ends(7), false, vec!["ABC-1".into()]);
        undo.save(&place).unwrap();
        let read = Undo::load(&place).unwrap();
        assert_eq!((&read.before, read.gpt), (&undo.before, false));
        assert!(read.is_switched(&json!({ "partitiontable": { "partitions": [{ "uuid": "x" }, { "uuid": "abc-1" }] } })));
        assert!(!read.is_switched(&json!({ "partitiontable": { "partitions": [{ "uuid": "x" }, {}] } })));

        fs::write(place.join(BACK), vec![8; 33 * 512]).unwrap();
        assert!(Undo::load(&place).is_none(), "one byte is different");
        undo.save(&place).unwrap();
        fs::write(place.join(FRONT), b"").unwrap();
        assert!(Undo::load(&place).is_none());
        undo.save(&place).unwrap();
        fs::remove_file(place.join(NOTE)).unwrap();
        assert!(Undo::load(&place).is_none());
    }
}
