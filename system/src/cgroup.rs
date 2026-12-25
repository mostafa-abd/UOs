//! The groups that the kernel keeps of processes ("cgroups"). systemd makes one for each app, and
//! it belongs to the user, so the bridge reads and changes it without more rights.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const ROOT: &str = "/sys/fs/cgroup";
const DEEPEST: usize = 6;

/// "0::/user.slice/…/app-x.scope" is "/user.slice/…/app-x.scope".
pub fn path_in(text: &str) -> &str {
    text.lines().find_map(|line| line.strip_prefix("0::")).unwrap_or_default().trim()
}

/// Where a process is.
pub fn path_of(number: u32) -> String {
    path_in(&fs::read_to_string(format!("/proc/{number}/cgroup")).unwrap_or_default()).to_owned()
}

pub fn read(path: &str, file: &str) -> String {
    fs::read_to_string(folder(path).join(file)).unwrap_or_default()
}

/// Whether the kernel took it. A file that is not there is no error for whoever asks.
pub fn write(path: &str, file: &str, text: &str) -> bool {
    fs::OpenOptions::new().write(true).open(folder(path).join(file)).is_ok_and(|mut file| file.write_all(text.as_bytes()).is_ok())
}

/// The groups at or below this one whose processes were stopped.
pub fn frozen(path: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut waiting = vec![path.to_owned()];
    while let Some(path) = waiting.pop() {
        if read(&path, "cgroup.freeze").trim() == "1" {
            found.push(path.clone());
        }
        for entry in fs::read_dir(folder(&path)).into_iter().flatten().flatten() {
            if let (Ok(true), Some(name)) = (entry.file_type().map(|kind| kind.is_dir()), entry.file_name().to_str()) {
                waiting.push(format!("{path}/{name}"));
            }
        }
    }
    found
}

/// The path comes from the kernel, and never leaves the folder of the groups.
pub fn folder(path: &str) -> PathBuf {
    let path = Path::new(path.trim_start_matches('/'));
    let is_inside = path.components().all(|part| matches!(part, std::path::Component::Normal(_)));
    Path::new(ROOT).join(if is_inside { path } else { Path::new("none") })
}

/// Everything in a group and in the groups below it.
pub fn numbers(path: &str) -> Vec<u32> {
    fn collect(folder: &Path, depth: usize, found: &mut Vec<u32>) {
        let own = fs::read_to_string(folder.join("cgroup.procs")).unwrap_or_default();
        found.extend(own.lines().filter_map(|line| line.parse::<u32>().ok()));
        if depth == 0 {
            return;
        }
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                collect(&entry.path(), depth - 1, found);
            }
        }
    }
    let mut found = Vec::new();
    collect(&folder(path), DEEPEST, &mut found);
    found
}

/// A disk that can be touched, and not a name for a part of one, or for memory. What goes to one of
/// those arrives here too, and would count twice.
pub fn is_disk(numbers: &str) -> bool {
    Path::new("/sys/dev/block").join(numbers).join("device").exists()
}

/// Bytes read and written, from "io.stat". None when the kernel does not count them here.
pub fn moved(path: &str) -> Option<(u64, u64)> {
    fs::read_to_string(folder(path).join("io.stat")).ok().map(|text| moved_in(&text, is_disk))
}

fn moved_in(text: &str, is_disk: impl Fn(&str) -> bool) -> (u64, u64) {
    let lines = text.lines().filter_map(|line| line.split_once(' ')).filter(|(disk, _)| is_disk(disk));
    lines.fold((0, 0), |(read, written), (_, line)| {
        let bytes = |key: &str| line.split(' ').find_map(|part| part.strip_prefix(key)?.parse::<u64>().ok()).unwrap_or(0);
        (read + bytes("rbytes="), written + bytes("wbytes="))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_kernel_writes_is_read() {
        assert_eq!(path_in("1:name=systemd:/old\n0::/user.slice/a.scope\n"), "/user.slice/a.scope");
        assert_eq!(path_in(""), "");
        let text = "8:0 rbytes=100 wbytes=7 rios=1 wios=1 dbytes=0 dios=0\n253:0 rbytes=100 wbytes=7 rios=1 wios=1\n259:0 rbytes=1 wbytes=2 rios=0 wios=0\n252:0 \n";
        assert_eq!(moved_in(text, |disk| disk == "8:0" || disk == "259:0"), (101, 9));
    }

    #[test]
    fn a_path_stays_among_the_groups() {
        assert_eq!(folder("/a.slice/b.scope"), Path::new("/sys/fs/cgroup/a.slice/b.scope"));
        assert_eq!(folder("/../../etc"), Path::new("/sys/fs/cgroup/none"));
        assert!(numbers("/not/there").is_empty());
    }
}
