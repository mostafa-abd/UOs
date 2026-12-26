//! A new partition table that takes effect with one single write. While the new system is made, the
//! disk keeps the table that it has, and Windows would start as before. The new table is only on a
//! disk that is put together: its first and last sectors are files in memory, and everything between
//! them is the real disk. At the end these sectors are copied to the real one, the first one last.

use crate::plan::Command;
use crate::run::{run, Answer};
use crate::undo::{Ends, BACK, FRONT};
use std::fs;
use std::path::{Path, PathBuf};

/// The disk that is put together, /dev/mapper/<this>.
const NAME: &str = "universal-os-stage";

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
mod tests {
    use super::*;

    #[test]
    fn the_disk_in_parts_has_the_real_one_in_its_middle() {
        assert_eq!(
            table("/dev/sda", "/dev/loop1", "/dev/loop2", &Ends { front: vec![0; 1 << 20], back: vec![0; 33 * 512], size: 256_060_514_304, sector: 512 }),
            "0 2048 linear /dev/loop1 0\n2048 500116111 linear /dev/sda 2048\n500118159 33 linear /dev/loop2 0\n"
        );
        assert!(attach("/x", 4096, true).contains(&"--partscan".to_owned()));
        assert!(!attach("/x", 512, false).contains(&"--partscan".to_owned()));
    }
}
