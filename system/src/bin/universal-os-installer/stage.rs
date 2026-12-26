//! A new partition table that takes effect with one single write. While the new system is made, the
//! disk keeps the table that it has, and Windows would start as before. The new table is only on a
//! disk that is put together: its first and last sectors are files in memory, and everything between
//! them is the real disk. At the end these sectors are copied to the real one, the first one last.
//!
//! The old ones are kept in a folder on the partition of Windows. So the way back is there also when
//! the computer starts from the stick again, until Windows is erased.

use crate::plan::{Command, NewPart};
use crate::run::{run, Answer};
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// On the partition of Windows.
pub const UNDO: &str = "Universal OS Undo";
const NOTE: &str = "undo.json";
const FRONT: &str = "first.bin";
const BACK: &str = "last.bin";
/// The disk that is put together, /dev/mapper/<this>.
const NAME: &str = "universal-os-stage";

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

    pub fn write(&self, disk: &File, to: To) -> std::io::Result<()> {
        for (at, bytes) in self.steps(to) {
            disk.write_all_at(bytes, at)?;
            disk.sync_all()?;
            #[cfg(test)]
            crate::careful::tests::power()?;
        }
        Ok(())
    }

    fn lengths(&self) -> (u64, u64) {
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
    after.write(&file, to).map_err(|error| format!("The new partition table could not be written ({error})"))?;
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
    pub fn new(before: Ends, gpt: bool, parts: &[NewPart]) -> Self {
        Undo { before, gpt, parts: parts.iter().map(|part| part.uuid.clone()).collect() }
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

/* ---------- The disk that is put together ---------- */

pub struct Stage {
    /// The whole disk, with the new table on it, such as /dev/loop7.
    pub disk: String,
    folder: PathBuf,
    loops: Vec<String>,
}

fn words(parts: &[&str]) -> Command {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

/// Which part of it is what, for dmsetup. It counts in 512 bytes, whatever the sectors of the disk are.
fn table(disk: &str, front: &str, back: &str, ends: &Ends) -> String {
    let (first, last, all) = (ends.front.len() as u64 / 512, ends.back.len() as u64 / 512, ends.size / 512);
    let middle = all - first - last;
    format!("0 {first} linear {front} 0\n{first} {middle} linear {disk} {first}\n{} {last} linear {back} 0\n", first + middle)
}

fn attach(file: &str, sector: u64, parts: bool) -> Command {
    let mut attach = words(&["losetup", "--find", "--show", "--sector-size", &sector.to_string()]);
    if parts {
        // Straight to the disk, or everything would be in memory twice.
        attach.extend(words(&["--partscan", "--direct-io=on"]));
    }
    attach.push(file.to_owned());
    attach
}

fn do_it(command: &Command, input: Option<&str>) -> Answer<String> {
    let args: Vec<&str> = command[1..].iter().map(String::as_str).collect();
    crate::run::run_with(&command[0], &args, input, 60).map(|text| text.trim().to_owned()).map_err(|reason| format!("{}: {reason}", command[0]))
}

impl Stage {
    /// `folder` is in memory. Nothing is written to the disk.
    pub fn build(disk: &str, ends: &Ends, folder: &Path) -> Answer<Self> {
        clean_up();
        let mut stage = Stage { disk: String::new(), folder: folder.to_owned(), loops: Vec::new() };
        // On an error, what is there already goes with `stage`.
        fs::write(folder.join(FRONT), &ends.front).and_then(|()| fs::write(folder.join(BACK), &ends.back)).map_err(|error| error.to_string())?;
        for name in [FRONT, BACK] {
            stage.loops.push(do_it(&attach(&folder.join(name).to_string_lossy(), ends.sector, false), None)?);
        }
        let table = table(disk, &stage.loops[0], &stage.loops[1], ends);
        do_it(&words(&["dmsetup", "create", NAME]), Some(&table))?;
        stage.disk = do_it(&attach(&format!("/dev/mapper/{NAME}"), ends.sector, true), None)?;
        Ok(stage)
    }

    /// Takes it apart, and gives the ends as they became.
    pub fn finish(mut self, like: &Ends) -> Answer<Ends> {
        self.take_apart()?;
        let read = |name: &str| fs::read(self.folder.join(name)).map_err(|error| error.to_string());
        let ends = Ends { front: read(FRONT)?, back: read(BACK)?, ..like.clone() };
        if ends.lengths() != like.lengths() { Err("The new partition table is not complete".into()) } else { Ok(ends) }
    }

    fn take_apart(&mut self) -> Answer<()> {
        if !self.disk.is_empty() {
            run("blockdev", &["--flushbufs", &self.disk], 300)?;
            run("losetup", &["--detach", &self.disk], 60)?;
            self.disk.clear();
        }
        if Path::new("/dev/mapper").join(NAME).exists() {
            // The kernel may need a moment to let go of the last partition.
            run("dmsetup", &["remove", "--retry", NAME], 60)?;
        }
        while let Some(device) = self.loops.pop() {
            run("losetup", &["--detach", &device], 60)?;
        }
        Ok(())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if let Err(reason) = self.take_apart() {
            eprintln!("The disk in parts was not taken away: {reason}");
        }
    }
}

/// What an installer that was stopped has left.
fn clean_up() {
    let device = format!("/dev/mapper/{NAME}");
    if !Path::new(&device).exists() {
        return;
    }
    let real = fs::canonicalize(&device).unwrap_or_default();
    for file in [device.as_str(), &real.to_string_lossy()] {
        for line in run("losetup", &["--noheadings", "--output", "NAME", "--associated", file], 20).unwrap_or_default().lines() {
            let _ = run("losetup", &["--detach", line.trim()], 20);
        }
    }
    let _ = run("dmsetup", &["remove", "--retry", NAME], 60);
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::careful::tests::WRITES;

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
            assert!(ends(2).write(&disk, To::Gpt).is_err());
            assert_eq!(seen(&disk), now);
        }
        // Back to an MBR: with the first write, the whole old table is there.
        for (writes, now) in [(1, (2, 1, 1)), (2, (2, 2, 1)), (3, (2, 2, 2))] {
            let disk = disk(&folder, 1);
            WRITES.set(writes);
            assert!(ends(2).write(&disk, To::Mbr).is_err());
            assert_eq!(seen(&disk), now);
        }
        WRITES.set(u64::MAX);
    }

    #[test]
    fn what_was_kept_is_whole_or_does_not_count() {
        let folder = Folder::new("undo");
        let place = folder.0.join(UNDO);
        assert!(Undo::load(&place).is_none());
        let part = NewPart { role: crate::plan::Role::Boot, start: 1, size: 1, uuid: "ABC-1".into() };
        let undo = Undo::new(ends(7), false, &[part]);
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

    #[test]
    fn the_disk_in_parts_has_the_real_one_in_its_middle() {
        assert_eq!(
            table("/dev/sda", "/dev/loop1", "/dev/loop2", &Ends { size: 256_060_514_304, ..ends(0) }),
            "0 2048 linear /dev/loop1 0\n2048 500116111 linear /dev/sda 2048\n500118159 33 linear /dev/loop2 0\n"
        );
        assert!(attach("/x", 4096, true).contains(&"--partscan".to_owned()));
        assert!(!attach("/x", 512, false).contains(&"--partscan".to_owned()));
    }
}
