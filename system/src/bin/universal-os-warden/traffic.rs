//! Counts what each app sends and receives, while the window of Activity is open. Two small
//! programs in the kernel add up the bytes for each group of processes. They hang on open files of
//! this helper, so they are gone with it, whatever ends it. They only count: nothing is looked into
//! and nothing is held back. A caller hears about its own apps, and one sum for the system.

use crate::password;
use crate::run::Answer;
use crate::socket::Caller;
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

const GROUPS: &str = "/sys/fs/cgroup";
const EVERY: Duration = Duration::from_secs(2);
/// More groups than any computer has. The oldest ones give way.
const MOST: u32 = 4096;

/* ---------- The programs in the kernel ---------- */

const MAP_CREATE: u32 = 0;
const MAP_LOOKUP: u32 = 1;
const MAP_NEXT: u32 = 4;
const PROG_LOAD: u32 = 5;
const LINK_CREATE: u32 = 28;
const LRU_HASH: u32 = 9;
const CGROUP_SKB: u32 = 8;
/// Which way a program looks. The same numbers are the places in a pair of sums.
const WAYS: [u32; 2] = [0, 1];

fn bpf(command: u32, words: &mut [u64]) -> io::Result<i64> {
    let result = unsafe { libc::syscall(libc::SYS_bpf, command, words.as_mut_ptr(), std::mem::size_of_val(words)) };
    if result < 0 { Err(io::Error::last_os_error()) } else { Ok(result) }
}

fn opened(command: u32, words: &mut [u64]) -> io::Result<OwnedFd> {
    bpf(command, words).map(|file| unsafe { OwnedFd::from_raw_fd(file as i32) })
}

/// Two numbers of 32 bits, the first one in front.
const fn pair(first: u32, second: u32) -> u64 {
    first as u64 | (second as u64) << 32
}

/// One instruction: what to do, the two registers, how far, and a number.
const fn step(code: u8, to: u8, from: u8, far: i16, number: i32) -> u64 {
    code as u64 | ((from << 4 | to) as u64) << 8 | (far as u16 as u64) << 16 | (number as u32 as u64) << 32
}

/// Adds the length of each packet to the sum of the group whose program sends or receives it.
fn program(sums: i32, way: u32) -> Vec<u64> {
    const CALL: u8 = 0x85;
    const LOOKUP: i32 = 1;
    const UPDATE: i32 = 2;
    const GROUP_OF: i32 = 79;
    let map = [step(0x18, 1, 1, 0, sums), 0];
    let key = [step(0xbf, 2, 10, 0, 0), step(0x07, 2, 0, 0, -8)];
    let mut steps = vec![
        step(0xbf, 6, 1, 0, 0),
        // What a computer says to itself is no traffic. That device is always the first one.
        step(0x61, 2, 6, 40, 0),
        step(0x15, 2, 0, 26, 1),
        step(0x61, 7, 6, 0, 0),
        step(CALL, 0, 0, 0, GROUP_OF),
        step(0x7b, 10, 0, -8, 0),
    ];
    steps.extend(key);
    steps.extend(map);
    steps.extend([
        step(CALL, 0, 0, 0, LOOKUP),
        step(0x55, 0, 0, 16, 0),
        // The first packet of a group: its sums begin with nothing.
        step(0x7a, 10, 0, -24, 0),
        step(0x7a, 10, 0, -16, 0),
    ]);
    steps.extend(key);
    steps.extend([step(0xbf, 3, 10, 0, 0), step(0x07, 3, 0, 0, -24), step(0xb7, 4, 0, 0, 1)]);
    steps.extend(map);
    steps.push(step(CALL, 0, 0, 0, UPDATE));
    steps.extend(key);
    steps.extend(map);
    steps.extend([
        step(CALL, 0, 0, 0, LOOKUP),
        step(0x15, 0, 0, 1, 0),
        step(0xdb, 0, 7, way as i16 * 8, 0),
        // Every packet goes on.
        step(0xb7, 0, 0, 0, 1),
        step(0x95, 0, 0, 0, 0),
    ]);
    steps
}

struct Counter {
    sums: OwnedFd,
    _links: Vec<OwnedFd>,
}

impl Counter {
    /// Counts for all groups below this one.
    fn begin(groups: &Path) -> io::Result<Self> {
        let sums = opened(MAP_CREATE, &mut [pair(LRU_HASH, 8), pair(16, MOST), 0, 0, 0, 0])?;
        let place = File::open(groups)?;
        let links = WAYS.map(|way| {
            let steps = program(sums.as_raw_fd(), way);
            let license = c"Proprietary";
            let mut load = [pair(CGROUP_SKB, steps.len() as u32), steps.as_ptr() as u64, license.as_ptr() as u64, 0, 0, 0, 0, 0, pair(0, way)];
            let program = opened(PROG_LOAD, &mut load)?;
            opened(LINK_CREATE, &mut [pair(program.as_raw_fd() as u32, place.as_raw_fd() as u32), pair(way, 0)])
        });
        Ok(Counter { sums, _links: links.into_iter().collect::<io::Result<_>>()? })
    }

    /// Bytes that came in and went out since the beginning, by the number of the group.
    fn read(&self) -> HashMap<u64, [u64; 2]> {
        let map = pair(self.sums.as_raw_fd() as u32, 0);
        let mut found = HashMap::new();
        let mut key: Option<u64> = None;
        for _ in 0..MOST {
            let mut next = 0_u64;
            let before = key.as_ref().map_or(0, |key| std::ptr::from_ref(key) as u64);
            if bpf(MAP_NEXT, &mut [map, before, std::ptr::from_mut(&mut next) as u64, 0]).is_err() {
                break;
            }
            let mut sums = [0_u64; 2];
            if bpf(MAP_LOOKUP, &mut [map, std::ptr::from_ref(&next) as u64, std::ptr::from_mut(&mut sums) as u64, 0]).is_ok() {
                found.insert(next, sums);
            }
            key = Some(next);
        }
        found
    }
}

/* ---------- Whose group it is ---------- */

/// The paths of the groups below a folder, by the number that the kernel gives them.
fn below(root: &Path, folder: &Path, depth: usize, found: &mut Vec<(u64, String)>) {
    let Ok(about) = fs::symlink_metadata(folder) else { return };
    if let Ok(path) = folder.strip_prefix(root) {
        found.push((about.ino(), format!("/{}", path.display())));
    }
    if depth == 0 {
        return;
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            below(root, &entry.path(), depth - 1, found);
        }
    }
}

/// `{ "/user.slice/…/app-x.scope": [come, gone] }` for the groups of one person, and one sum for
/// each of "system" and "android". Other people are left out.
fn told(root: &Path, uid: u32, sums: &HashMap<u64, [u64; 2]>) -> Value {
    let mut answer = Map::new();
    let mut own = Vec::new();
    below(root, &root.join(format!("user.slice/user-{uid}.slice")), 8, &mut own);
    for (number, path) in own {
        if let Some(sum) = sums.get(&number) {
            answer.insert(path, json!(sum));
        }
    }
    let mut together = |name: &str, folders: &[&str]| {
        let mut all = Vec::new();
        folders.iter().for_each(|folder| below(root, &root.join(folder), 8, &mut all));
        let sum = all.iter().filter_map(|(number, _)| sums.get(number)).fold([0, 0], |sum, one| [sum[0] + one[0], sum[1] + one[1]]);
        answer.insert(name.into(), json!(sum));
    };
    together("system", &["system.slice", "init.scope"]);
    together("android", &["lxc.payload.waydroid"]);
    Value::Object(answer)
}

/// Tells the caller every two seconds, until it leaves or locks the screen.
pub fn follow(caller: &mut Caller) -> Answer<Value> {
    static WATCHING: Mutex<BTreeSet<u32>> = Mutex::new(BTreeSet::new());
    struct Place(u32);
    impl Drop for Place {
        fn drop(&mut self) {
            WATCHING.lock().unwrap().remove(&self.0);
        }
    }
    // One for each person is enough, and nobody can fill the kernel with more.
    if !WATCHING.lock().unwrap().insert(caller.uid) {
        return Err("This is already being counted".into());
    }
    let _place = Place(caller.uid);
    let root = Path::new(GROUPS);
    let counter = Counter::begin(root).map_err(|error| format!("This system does not count the network of each app: {error}"))?;
    while caller.tell(told(root, caller.uid, &counter.read())) && !password::is_locked(caller.uid) {
        std::thread::sleep(EVERY);
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::UdpSocket;

    #[test]
    fn everybody_hears_only_about_their_own_groups() {
        let root = std::env::temp_dir().join(format!("uos-traffic-{}", std::process::id()));
        let mut sums = HashMap::new();
        for (i, path) in ["user.slice/user-1000.slice/user@1000.service/app.slice/a.scope", "user.slice/user-1001.slice/session-3.scope", "system.slice/ssh.service", "system.slice/cups.service"].iter().enumerate() {
            fs::create_dir_all(root.join(path)).unwrap();
            sums.insert(fs::metadata(root.join(path)).unwrap().ino(), [10 * (i as u64 + 1), 1]);
        }
        let answer = told(&root, 1000, &sums);
        assert_eq!(answer, json!({ "/user.slice/user-1000.slice/user@1000.service/app.slice/a.scope": [10, 1], "system": [70, 2], "android": [0, 0] }));
        fs::remove_dir_all(&root).unwrap();
    }

    /// Needs root and a kernel that has this, as the computer has that runs the checks of the tree.
    #[test]
    fn the_kernel_counts_and_stops_with_us() {
        let root = Path::new(GROUPS);
        let counter = match Counter::begin(root) {
            Ok(counter) => counter,
            Err(error) => return eprintln!("The programs in the kernel were not tried: {error}"),
        };
        let own = fs::read_to_string("/proc/self/cgroup").unwrap();
        let own = own.lines().find_map(|line| line.strip_prefix("0::/")).unwrap().to_owned();
        let number = fs::metadata(root.join(&own)).unwrap().ino();
        let sent = || counter.read().get(&number).map_or(0, |sums| sums[1]);
        let socket = UdpSocket::bind("0.0.0.0:0").unwrap();
        let before = sent();
        socket.send_to(&[0; 5000], "127.0.0.1:9").unwrap();
        assert!(sent() - before < 5000, "what stays on the computer does not count");
        // An address that is kept for examples, so nobody gets this.
        if socket.send_to(&[0; 1000], "192.0.2.1:9").is_ok() {
            assert!(sent() - before >= 1028, "{}", sent() - before);
        }
    }
}
