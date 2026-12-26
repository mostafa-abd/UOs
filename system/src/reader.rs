//! Files that come from outside are read in a process of their own. Some of them are damaged on
//! purpose or by accident in a way that nobody has thought of, and then that process ends and not the
//! desktop: such a file has no words, and everything goes on.
//!
//! It is this same program with "--reader". It gets a line of JSON for each file, { work, path, about },
//! and answers with a line. One that has nothing to do ends after a while. It starts no other programs.

use crate::publisher;
use crate::search::words;
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// So long a reader waits for the next file.
const PATIENCE: Duration = Duration::from_secs(30);
/// So long the words of one file may take.
const LIMIT: Duration = Duration::from_secs(60);
/// The maker is known only after the whole program was read, and some are very large.
const LONG: Duration = Duration::from_secs(900);
/// A document that unpacks to more than this is no document.
const MEMORY: u64 = 1 << 30;

/* ---------- The process that reads ---------- */

/// Reads one file. Everything here only looks at the file and says what is in it.
fn work(request: &Value) -> Value {
    let path = Path::new(request["path"].as_str().unwrap_or_default());
    let about = &request["about"];
    match request["work"].as_str() {
        Some("words") => {
            let reader = words::reader(about["end"].as_str().unwrap_or_default());
            reader.and_then(|reader| words::whole(path, about["size"].as_u64()?, reader)).into()
        }
        Some("maker") => match publisher::maker_of(path) {
            Ok(maker) => maker.view(),
            Err(error) => json!({ "error": crate::files::why(error) }),
        },
        _ => Value::Null,
    }
}

pub fn main() {
    // The words of a mistake can hold words of the file. Only the place is written down.
    std::panic::set_hook(Box::new(|about| {
        eprintln!("A file was not read: {}", about.location().map(ToString::to_string).unwrap_or_default());
    }));
    unsafe {
        let most = |most| libc::rlimit { rlim_cur: most, rlim_max: most };
        libc::setrlimit(libc::RLIMIT_DATA, &most(MEMORY));
        libc::setrlimit(libc::RLIMIT_CORE, &most(0));
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
        // Nothing of a file stays behind in a picture of the memory.
        libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0);
    }
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let answer = serde_json::from_str(&line).map_or(Value::Null, |request| work(&request));
        if out.write_all(format!("{answer}\n").as_bytes()).and_then(|()| out.flush()).is_err() {
            return;
        }
    }
}

/* ---------- The desktop, which asks ---------- */

struct Reader {
    child: Child,
    door: ChildStdin,
    answers: ChildStdout,
    /// How much it gives way to others. One of a search is slower than one for a preview.
    nice: i32,
    used: Instant,
}

/// Those that wait for the next file, and whether somebody looks after them.
static FREE: Mutex<(Vec<Reader>, bool)> = Mutex::new((Vec::new(), false));

fn own_nice() -> i32 {
    unsafe { libc::getpriority(libc::PRIO_PROCESS, 0) }
}

impl Reader {
    fn start(command: &mut Command) -> Option<Reader> {
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok()?;
        let (door, answers) = (child.stdin.take()?, child.stdout.take()?);
        Some(Reader { child, door, answers, nice: own_nice(), used: Instant::now() })
    }

    /// Nothing when it has ended, when it takes too long, or when nobody wants to know any more.
    fn ask(&mut self, request: &Value, stop: &AtomicBool, limit: Duration) -> Option<Value> {
        self.door.write_all(format!("{request}\n").as_bytes()).ok()?;
        let end = Instant::now() + limit;
        let (mut line, mut part) = (Vec::new(), vec![0; 64 << 10]);
        loop {
            if stop.load(Ordering::Relaxed) || Instant::now() > end {
                return None;
            }
            let mut wait = libc::pollfd { fd: self.answers.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            if unsafe { libc::poll(&mut wait, 1, 20) } < 1 {
                continue;
            }
            match self.answers.read(&mut part) {
                Ok(0) | Err(_) => return None,
                Ok(size) => line.extend(&part[..size]),
            }
            if line.last() == Some(&b'\n') {
                self.used = Instant::now();
                return serde_json::from_slice(&line).ok();
            }
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn rest(reader: Reader) {
    let mut all = FREE.lock().unwrap();
    all.0.push(reader);
    if !std::mem::replace(&mut all.1, true) {
        std::thread::spawn(|| loop {
            std::thread::sleep(PATIENCE / 3);
            let mut all = FREE.lock().unwrap();
            all.0.retain(|reader| reader.used.elapsed() < PATIENCE);
            if all.0.is_empty() {
                all.1 = false;
                return;
            }
        });
    }
}

/// Lets a process of its own do one of the works above. Nothing when the file could not be read.
fn ask(work_name: &str, path: &Path, about: Value, stop: &AtomicBool, limit: Duration) -> Option<Value> {
    let request = json!({ "work": work_name, "path": path.to_str()?, "about": about });
    // The program of a test does not know this work.
    if cfg!(test) {
        return Some(work(&request));
    }
    let nice = own_nice();
    let free = {
        let free = &mut FREE.lock().unwrap().0;
        free.iter().position(|reader| reader.nice == nice).map(|at| free.swap_remove(at))
    };
    let mut reader = free.or_else(|| Reader::start(Command::new("/proc/self/exe").arg("--reader")))?;
    let answer = reader.ask(&request, stop, limit);
    if answer.is_some() {
        rest(reader);
    }
    answer
}

/// The text of a file as it is written. `end` is the end of its name.
pub fn words(path: &Path, size: u64, end: &str, stop: &AtomicBool) -> Option<String> {
    match words::reader(end)? {
        // The tool for these has a closed room already.
        words::Reader::Pdf => words::from_pdf(path, size, stop),
        _ => match ask("words", path, json!({ "size": size, "end": end }), stop, LIMIT)? {
            Value::String(text) => Some(text),
            _ => None,
        },
    }
}

/// { is, name } of whoever made a program, or { error }.
pub fn maker(path: &Path) -> Option<Value> {
    ask("maker", path, Value::Null, &AtomicBool::new(false), LONG)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pretend(script: &str) -> Reader {
        Reader::start(Command::new("sh").args(["-c", script])).unwrap()
    }

    #[test]
    fn a_reader_that_ends_or_hangs_holds_nobody_up() {
        let (stop, long) = (AtomicBool::new(false), Duration::from_secs(20));
        let mut good = pretend("while read -r line; do printf '%s\\n' \"$line\"; done");
        for text in ["one", "two\nlines, and \"more\""] {
            assert_eq!(good.ask(&json!(text), &stop, long), Some(json!(text)));
        }
        let start = Instant::now();
        assert_eq!(pretend("read -r line; echo '\"half'; exit 1").ask(&json!(1), &stop, long), None);
        assert_eq!(pretend("read -r line; printf '\"half'; exit 1").ask(&json!(1), &stop, long), None);
        assert_eq!(pretend("exec sleep 60").ask(&json!(1), &stop, Duration::from_millis(50)), None);
        stop.store(true, Ordering::Relaxed);
        assert_eq!(pretend("exec sleep 60").ask(&json!(1), &stop, long), None);
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_reader_knows_its_work() {
        let file = std::env::temp_dir().join(format!("uos-reader-{}.txt", std::process::id()));
        std::fs::write(&file, "Words مرحبا").unwrap();
        let stop = AtomicBool::new(false);
        assert_eq!(words(&file, 16, "txt", &stop).as_deref(), Some("Words مرحبا"));
        assert_eq!(words(&file, 16, "docx", &stop), None);
        assert_eq!(words(&file, 16, "exe", &stop), None);
        assert_eq!(maker(&file).unwrap()["is"], "unsigned");
        std::fs::remove_file(&file).unwrap();
        assert!(maker(&file).unwrap()["error"].is_string());
        assert_eq!(work(&json!({ "work": "other" })), Value::Null);
    }
}
