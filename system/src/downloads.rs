//! Sorts new files in Downloads by their kind, when the user switched that on: pictures into
//! Downloads/Pictures and so on. The kernel tells about new files, so nothing runs in between.

use crate::files::{home, kind_of, move_into};
use crate::run::Answer;
use crate::save_places;
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static IS_ON: AtomicBool = AtomicBool::new(false);
static IS_RUNNING: AtomicBool = AtomicBool::new(false);
/// A file that changed a moment ago can still be on its way.
const QUIET: Duration = Duration::from_secs(8);
/// A file that still grows after this time stays where it is.
const LONGEST: Duration = Duration::from_secs(60 * 60);

/// The folder for a file, or nothing when it stays where it is: unknown kinds, and what a browser
/// has not finished yet.
fn folder_for(name: &str) -> Option<&'static str> {
    if name.starts_with('.') {
        return None;
    }
    let end = Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
    match end.as_str() {
        "crdownload" | "part" | "partial" | "tmp" | "download" => None,
        "heic" | "heif" | "tif" | "tiff" => Some("Pictures"),
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "csv" | "ppt" | "pptx" | "odp" | "epub" | "txt" | "md" => Some("Documents"),
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst" | "iso" => Some("Archives"),
        "exe" | "msi" | "apk" | "deb" | "appimage" | "flatpakref" => Some("Apps"),
        _ => match kind_of(Path::new(name), false) {
            "picture" => Some("Pictures"),
            "audio" => Some("Music"),
            "video" => Some("Videos"),
            _ => None,
        },
    }
}

pub fn set(on: bool) -> Answer<Value> {
    IS_ON.store(on, Ordering::Relaxed);
    if on && !IS_RUNNING.swap(true, Ordering::Relaxed) {
        std::thread::spawn(|| {
            if let Err(error) = work() {
                eprintln!("Downloads are not sorted: {error}");
            }
            IS_RUNNING.store(false, Ordering::Relaxed);
        });
    }
    Ok(Value::Null)
}

/// The names in what the kernel wrote: 16 bytes about each change, the last 4 of them say how long
/// the name after them is.
fn names_in(mut bytes: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    while let Some(long) = bytes.get(12..16).map(|long| u32::from_ne_bytes([long[0], long[1], long[2], long[3]]) as usize) {
        let Some(name) = bytes.get(16..16 + long) else { break };
        let name = name.split(|byte| *byte == 0).next().unwrap_or_default();
        names.extend(std::str::from_utf8(name).ok().filter(|name| !name.is_empty()).map(str::to_owned));
        bytes = &bytes[16 + long..];
    }
    names
}

fn work() -> io::Result<()> {
    let place = save_places::downloads();
    let folder = home().join(&place);
    let path = CString::new(folder.as_os_str().as_bytes())?;
    let number = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if number < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut news = unsafe { File::from_raw_fd(number) };
    if unsafe { libc::inotify_add_watch(news.as_raw_fd(), path.as_ptr(), libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut room = [0; 8192];
    let mut waiting = Waiting::default();
    loop {
        if has_news(&news, (!waiting.0.is_empty()).then_some(QUIET)) {
            let size = news.read(&mut room)?;
            if size == 0 || !IS_ON.load(Ordering::Relaxed) {
                return Ok(());
            }
            waiting.add(names_in(&room[..size]), Instant::now());
        }
        if !IS_ON.load(Ordering::Relaxed) {
            waiting.0.clear();
        }
        waiting.look(Instant::now(), |name| sort(&place, name));
    }
}

/// Waits until the kernel has something to tell, or for so long.
fn has_news(news: &File, longest: Option<Duration>) -> bool {
    let mut wait = libc::pollfd { fd: news.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let time = longest.map_or(-1, |time| time.as_millis() as i32);
    unsafe { libc::poll(&mut wait, 1, time) > 0 }
}

/// Files that are not sorted yet, and when the kernel told about each. None waits for another.
#[derive(Default)]
struct Waiting(BTreeMap<String, Instant>);

impl Waiting {
    fn add(&mut self, names: Vec<String>, now: Instant) {
        self.0.extend(names.into_iter().filter(|name| folder_for(name).is_some()).map(|name| (name, now)));
    }

    /// `sort` answers false when a file still grows.
    fn look(&mut self, now: Instant, mut sort: impl FnMut(&str) -> bool) {
        self.0.retain(|name, told| {
            let age = now.duration_since(*told);
            age < QUIET || !(sort(name) || age > LONGEST)
        });
    }
}

/// Moves one file. False when it has to be looked at again later.
fn sort(place: &str, name: &str) -> bool {
    let full = home().join(place).join(name);
    let Ok(about) = full.symlink_metadata() else { return true };
    // A browser holds the name with an empty file until everything has arrived.
    let is_new = about.modified().ok().and_then(|time| time.elapsed().ok()).is_some_and(|age| age < QUIET);
    if !about.is_file() || about.len() == 0 {
        return true;
    }
    if is_new {
        return false;
    }
    let Some(folder) = folder_for(name) else { return true };
    let to = format!("{place}/{folder}");
    let moved = fs::create_dir_all(home().join(&to)).map_err(|error| error.to_string()).and_then(|()| move_into(&format!("{place}/{name}"), &to, ""));
    if let Err(reason) = moved {
        eprintln!("A download was not sorted: {reason}");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_folder() {
        for (name, folder) in [
            ("IMG_1.JPG", Some("Pictures")), ("song.mp3", Some("Music")), ("film.mkv", Some("Videos")), ("Bill.pdf", Some("Documents")),
            ("data.zip", Some("Archives")), ("setup.exe", Some("Apps")), ("Unconfirmed 1.crdownload", None), ("film.mkv.part", None),
            (".hidden.pdf", None), ("README", None), ("strange.xyz", None),
        ] {
            assert_eq!(folder_for(name), folder, "{name}");
        }
    }

    #[test]
    fn a_file_that_grows_holds_up_no_other() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut waiting = Waiting::default();
        waiting.add(vec!["film.mkv".into(), "README".into()], start);
        waiting.look(after(1), |_| panic!("this is too early"));
        waiting.look(after(9), |name| name != "film.mkv");
        waiting.add(vec!["bill.pdf".into()], after(10));
        let mut sorted = Vec::new();
        waiting.look(after(19), |name| {
            sorted.push(name.to_owned());
            name != "film.mkv"
        });
        assert_eq!(sorted, ["bill.pdf", "film.mkv"]);
        assert_eq!(waiting.0.keys().collect::<Vec<_>>(), ["film.mkv"]);
        waiting.look(after(3700), |_| false);
        assert!(waiting.0.is_empty(), "it is not looked at for ever");
    }

    #[test]
    fn the_words_of_the_kernel_are_read() {
        let mut bytes = Vec::new();
        for name in ["a.pdf", "Größe.zip"] {
            let mut text = name.as_bytes().to_vec();
            text.resize(16, 0);
            bytes.extend([0; 12]);
            bytes.extend(16u32.to_ne_bytes());
            bytes.extend(text);
        }
        assert_eq!(names_in(&bytes), ["a.pdf", "Größe.zip"]);
        assert!(names_in(&bytes[..20]).is_empty() && names_in(&[]).is_empty());
    }
}
