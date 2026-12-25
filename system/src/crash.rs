//! Writes a note when a program of ours stops by itself, so that the desktop can tell about it
//! and offer a report. See report.rs. Nothing of it leaves the computer.
//!
//! The note is one line of JSON in ~/.local/state/universal-os/crashes: { program, time, version,
//! what }. The services of the system have no notes: systemd writes down how they end, see
//! trouble.rs.

use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// A program that stops at each start does not fill the disk with notes.
const MOST: u64 = 64 << 10;
const LONGEST: usize = 400;
/// What the kernel sends to a program that did something impossible.
const SIGNALS: [(i32, &str); 4] =
    [(libc::SIGSEGV, "SIGSEGV"), (libc::SIGBUS, "SIGBUS"), (libc::SIGILL, "SIGILL"), (libc::SIGFPE, "SIGFPE")];

struct Notes {
    file: File,
    /// What stands before and after the time, ready to be written. Nothing can be made any more
    /// when a signal comes.
    lines: Vec<(i32, Vec<u8>, Vec<u8>, libc::sigaction)>,
}

static NOTES: OnceLock<Notes> = OnceLock::new();

pub fn notes_file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state/universal-os/crashes"))
}

/// Has to come before a program gives up its rights for files: the file stays open.
pub fn watch(program: &'static str) {
    if let Some(file) = notes_file() {
        watch_in(&file, program);
    }
}

fn watch_in(path: &Path, program: &'static str) {
    if fs::metadata(path).is_ok_and(|about| about.len() > MOST) {
        let _ = fs::remove_file(path);
    }
    let _ = path.parent().map(fs::create_dir_all);
    let Ok(file) = OpenOptions::new().create(true).append(true).mode(0o600).open(path) else { return };
    let version = fs::read_to_string("/usr/share/universal-os/version").unwrap_or_default().trim().to_owned();
    let lines = SIGNALS.iter().map(|(signal, name)| {
        let end = format!(",\"what\":\"The program was stopped by the kernel ({name})\",\"version\":{}}}\n", json!(version));
        let start = format!("{{\"program\":{},\"time\":", json!(program));
        (*signal, start.into_bytes(), end.into_bytes(), unsafe { std::mem::zeroed() })
    });
    let mut notes = Notes { file, lines: lines.collect() };
    for (signal, .., before) in &mut notes.lines {
        unsafe { libc::sigaction(*signal, std::ptr::null(), before) };
    }
    if NOTES.set(notes).is_err() {
        return;
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |about| {
        let words = about.payload().downcast_ref::<&str>().map(|words| (*words).to_owned());
        let words = words.or_else(|| about.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = about.location().map(ToString::to_string).unwrap_or_default();
        let what: String = format!("{place}: {words}").chars().take(LONGEST).collect();
        let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        if let Some(notes) = NOTES.get() {
            let note = json!({ "program": program, "time": time, "what": what, "version": version });
            let _ = (&notes.file).write_all(format!("{note}\n").as_bytes());
        }
        before(about);
    }));
    for (signal, _) in SIGNALS {
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = fell as extern "C" fn(i32, *mut libc::siginfo_t, *mut libc::c_void) as usize;
            // The place of Rust for signals: the usual one may be what is full.
            action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

/// Only what is allowed in a signal: no memory, no locks.
extern "C" fn fell(signal: i32, about: *mut libc::siginfo_t, _: *mut libc::c_void) {
    let line = NOTES.get().and_then(|notes| Some((notes.file.as_raw_fd(), notes.lines.iter().find(|line| line.0 == signal)?)));
    unsafe {
        let Some((file, (_, start, end, before))) = line else {
            libc::signal(signal, libc::SIG_DFL);
            return;
        };
        let mut now: libc::timespec = std::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut now);
        let mut digits = [0u8; 20];
        let mut from = digits.len();
        let mut rest = now.tv_sec as u64;
        while from > 0 && (rest > 0 || from == digits.len()) {
            from -= 1;
            digits[from] = b'0' + (rest % 10) as u8;
            rest /= 10;
        }
        let parts = [&start[..], &digits[from..], &end[..]].map(|part| libc::iovec { iov_base: part.as_ptr() as *mut _, iov_len: part.len() });
        libc::writev(file, parts.as_ptr(), 3);
        // What the program did is done once more after this, and ends it the usual way.
        libc::sigaction(signal, before, std::ptr::null_mut());
        if (*about).si_code <= 0 {
            // Another program has sent it, so nothing comes again by itself.
            libc::signal(signal, libc::SIG_DFL);
            libc::raise(signal);
        }
    }
}

/// The notes of the last time, the oldest first.
#[allow(dead_code)]
pub fn read(text: &str) -> Vec<Value> {
    text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter(|note| note["program"].is_string() && note["time"].is_u64()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    /// Runs only as the program that falls, which the other test starts.
    #[test]
    fn falls() {
        let Ok(way) = std::env::var("UOS_FALLS") else { return };
        watch_in(Path::new(&std::env::var("UOS_NOTES").unwrap()), "test");
        match way.as_str() {
            "panic" => panic!("It fell"),
            "memory" => unsafe { std::ptr::null_mut::<u8>().wrapping_add(8).write_volatile(1) },
            _ => unsafe {
                libc::raise(libc::SIGBUS);
            },
        }
        // Nobody comes here after a signal.
        std::process::exit(0);
    }

    #[test]
    fn a_program_that_falls_leaves_a_note() {
        if std::env::var_os("UOS_FALLS").is_some() {
            return;
        }
        let folder = std::env::temp_dir().join(format!("uos-crash-{}-{}", std::process::id(), env!("CARGO_CRATE_NAME")));
        let file = folder.join("state/crashes");
        for way in ["panic", "memory", "sent"] {
            let end = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "crash::tests::falls", "--test-threads=1"])
                .envs([("UOS_FALLS", way), ("UOS_NOTES", file.to_str().unwrap())])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap();
            assert!(!end.success(), "{way}");
        }
        let notes = read(&fs::read_to_string(&file).unwrap());
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(notes.len(), 3);
        assert!(notes.iter().all(|note| note["program"] == "test" && note["time"].as_u64().unwrap() > 1_700_000_000));
        let what: Vec<&str> = notes.iter().map(|note| note["what"].as_str().unwrap()).collect();
        assert!(what[0].contains("crash.rs:") && what[0].ends_with(": It fell"), "{}", what[0]);
        assert!(what[1].contains("SIGSEGV") && what[2].contains("SIGBUS"));
    }

    #[test]
    fn broken_notes_are_left_out() {
        let text = "{\"program\":\"mail\",\"time\":5,\"what\":\"x\"}\n{\"program\":\"ma\nno\n{\"time\":6}\n";
        assert_eq!(read(text).len(), 1);
    }
}
