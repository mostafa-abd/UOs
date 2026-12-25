//! Looking into the backup. While somebody goes back in time, all its versions are there as folders,
//! next to those on this computer (past.rs). After some minutes of rest they are put away again.

use super::store::{time_of, Store};
use crate::files::why;
use crate::run::{run, Answer};
use std::fs;
use std::path::PathBuf;
use std::process::Child;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const REST: Duration = Duration::from_secs(10 * 60);

struct Shelf {
    child: Child,
    used: Instant,
}

static SHELF: Mutex<Option<Shelf>> = Mutex::new(None);

fn folder() -> PathBuf {
    let run = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(|| PathBuf::from("/run/user/1000"), PathBuf::from);
    run.join("universal-os-backup")
}

fn take_down() {
    let _ = run("fusermount3", &["-u", "-z", "--", &folder().to_string_lossy()], 10);
}

pub fn open(store: &Store) -> Answer<()> {
    let mut shelf = SHELF.lock().unwrap();
    if let Some(open) = shelf.as_mut() {
        open.used = Instant::now();
        if matches!(open.child.try_wait(), Ok(None)) {
            return Ok(());
        }
    }
    // One that crashed leaves a folder that nobody can open.
    take_down();
    fs::create_dir_all(folder()).map_err(why)?;
    let is_first = shelf.is_none();
    *shelf = Some(Shelf { child: store.show(&folder())?, used: Instant::now() });
    if is_first {
        std::thread::spawn(rest);
    }
    Ok(())
}

fn rest() {
    loop {
        std::thread::sleep(Duration::from_secs(60));
        let is_done = SHELF.lock().unwrap().as_ref().is_none_or(|shelf| shelf.used.elapsed() > REST);
        if is_done {
            return close();
        }
    }
}

pub fn is_open() -> bool {
    SHELF.lock().unwrap().is_some()
}

/// Before the disk goes, and before old versions are deleted.
pub fn close() {
    let mut shelf = SHELF.lock().unwrap();
    let Some(mut open) = shelf.take() else { return };
    unsafe { libc::kill(open.child.id() as i32, libc::SIGINT) };
    for _ in 0..50 {
        if !matches!(open.child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = open.child.kill();
    let _ = open.child.wait();
    take_down();
}

/// The times and places of the versions, or nothing while nobody looks.
pub fn versions() -> Vec<(u64, PathBuf)> {
    match SHELF.lock().unwrap().as_mut() {
        Some(open) => open.used = Instant::now(),
        None => return Vec::new(),
    }
    let one = |entry: fs::DirEntry| Some((time_of(entry.file_name().to_str()?)?, entry.path()));
    fs::read_dir(folder()).into_iter().flatten().flatten().filter_map(one).collect()
}
