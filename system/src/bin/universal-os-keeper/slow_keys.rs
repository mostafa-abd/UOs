//! For hands that tremble: a key counts only after it was held for a while ("slow"), or not a second
//! time right after the first ("bounce"). The compositor cannot do that, so a program stands between
//! the keyboards and everything else: it takes their keys, and gives on the ones that count with a
//! keyboard of its own. It runs only while somebody wants it. When it ends, for whatever reason, the
//! kernel gives the keyboards back.
//!
//! What each person wants lies in /run, and counts while the desktop of this person is shown, also
//! on its locked screen.

use crate::run::{run, Answer};
use crate::sessions;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FOLDER: &str = "/run/universal-os/keys";
const NOW: &str = "/run/universal-os/keys/now";
const UNIT: &str = "universal-os-keys.service";
/// Two seconds for one letter is as slow as it gets.
const MOST: u64 = 2000;

/* ---------- What is wanted ---------- */

/// Both in milliseconds. 0 is off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Wish {
    slow: u64,
    bounce: u64,
}

impl Wish {
    fn read(text: &str) -> Option<Self> {
        let mut numbers = text.split_whitespace().map(|number| number.parse().ok().filter(|number| *number <= MOST));
        Some(Wish { slow: numbers.next()??, bounce: numbers.next()?? })
    }

    fn of(path: &str) -> Self {
        fs::read_to_string(path).ok().and_then(|text| Wish::read(&text)).unwrap_or_default()
    }

    fn keep(self, path: &str) -> Answer<()> {
        let text = format!("{} {}\n", self.slow, self.bounce);
        fs::create_dir_all(FOLDER).and_then(|()| fs::write(path, text)).map_err(|error| error.to_string())
    }
}

fn file(uid: u32) -> String {
    format!("{FOLDER}/{uid}")
}

pub fn set(uid: u32, slow: Option<u64>, bounce: Option<u64>) -> Answer<()> {
    let wish = slow.zip(bounce).and_then(|(slow, bounce)| Wish::read(&format!("{slow} {bounce}"))).ok_or("Unknown request")?;
    wish.keep(&file(uid))?;
    if sessions::is_shown(uid) { follow(uid) } else { Ok(()) }
}

/// The desktop of this person is shown now.
pub fn follow(uid: u32) -> Answer<()> {
    let wish = Wish::of(&file(uid));
    if wish == Wish::of(NOW) {
        return Ok(());
    }
    wish.keep(NOW)?;
    let what = if wish == Wish::default() { "stop" } else { "restart" };
    run("systemctl", &[what, "--no-block", UNIT], 10).map(drop)
}

/* ---------- Which keys count ---------- */

#[derive(Default)]
struct Filter {
    wish: Wish,
    /// Keys that are held, but not for long enough yet, and when they are.
    waiting: BTreeMap<u16, u64>,
    down: BTreeSet<u16>,
    /// When keys that counted were let go.
    let_go: BTreeMap<u16, u64>,
}

impl Filter {
    /// What a key does to the others behind this. `now` is in milliseconds.
    fn key(&mut self, code: u16, is_down: bool, now: u64) -> Option<(u16, bool)> {
        if !is_down {
            self.waiting.remove(&code);
            if !self.down.remove(&code) {
                return None;
            }
            self.let_go.insert(code, now);
            return Some((code, false));
        }
        if self.let_go.get(&code).is_some_and(|last| now < last + self.wish.bounce) || self.down.contains(&code) {
            return None;
        }
        if self.wish.slow > 0 {
            self.waiting.entry(code).or_insert(now + self.wish.slow);
            return None;
        }
        self.down.insert(code);
        Some((code, true))
    }

    /// The keys that were held long enough now.
    fn ripe(&mut self, now: u64) -> Vec<u16> {
        let ripe: Vec<u16> = self.waiting.iter().filter(|(_, due)| **due <= now).map(|(code, _)| *code).collect();
        for code in &ripe {
            self.waiting.remove(code);
            self.down.insert(*code);
        }
        ripe
    }

    fn next(&self) -> Option<u64> {
        self.waiting.values().min().copied()
    }

    /// A keyboard was pulled out, and nobody will let go of its keys.
    fn forget(&mut self) -> Vec<u16> {
        self.waiting.clear();
        std::mem::take(&mut self.down).into_iter().collect()
    }
}

/* ---------- The devices ---------- */

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_LED: u16 = 17;
/// Made by a program, such as our own.
const BUS_VIRTUAL: u16 = 6;
const KEY_A: usize = 30;
const KEY_KP1: usize = 79;
const BTN_LEFT: usize = 0x110;
const KEY_BYTES: usize = 0x300 / 8;

/// The numbers of the requests, as linux/input.h and linux/uinput.h make them.
const fn request(way: u64, group: u8, number: u64, size: usize) -> libc::Ioctl {
    (way << 30 | (size as u64) << 16 | (group as u64) << 8 | number) as libc::Ioctl
}
const fn write_int(group: u8, number: u64) -> libc::Ioctl {
    request(1, group, number, 4)
}
const GRAB: libc::Ioctl = write_int(b'E', 0x90);
const GET_ID: libc::Ioctl = request(2, b'E', 0x02, 8);
const GET_PRESSED: libc::Ioctl = request(2, b'E', 0x18, KEY_BYTES);
const GET_KEYS: libc::Ioctl = request(2, b'E', 0x20 + EV_KEY as u64, KEY_BYTES);
const CREATE: libc::Ioctl = request(0, b'U', 1, 0);
const SETUP: libc::Ioctl = request(1, b'U', 3, size_of::<Setup>());
const SET_KIND: libc::Ioctl = write_int(b'U', 100);
const SET_KEY: libc::Ioctl = write_int(b'U', 101);
const SET_LED: libc::Ioctl = write_int(b'U', 105);

#[repr(C)]
struct Setup {
    /// Bus, maker, product and version.
    id: [u16; 4],
    name: [u8; 80],
    effects: u32,
}

/// An event is the time in 16 bytes, its kind, its code and its value.
const EVENT: usize = 24;

fn event(kind: u16, code: u16, value: i32) -> [u8; EVENT] {
    let mut bytes = [0; EVENT];
    bytes[16..18].copy_from_slice(&kind.to_ne_bytes());
    bytes[18..20].copy_from_slice(&code.to_ne_bytes());
    bytes[20..].copy_from_slice(&value.to_ne_bytes());
    bytes
}

fn parse(bytes: &[u8]) -> (u16, u16, i32) {
    let two = |at: usize| u16::from_ne_bytes([bytes[at], bytes[at + 1]]);
    (two(16), two(18), i32::from_ne_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]))
}

fn send(file: &mut File, kind: u16, code: u16, value: i32) -> std::io::Result<()> {
    file.write_all(&[event(kind, code, value), event(EV_SYN, 0, 0)].concat())
}

/// Reads what is there. None when the device is gone.
fn receive(file: &mut File) -> Option<Vec<(u16, u16, i32)>> {
    let mut bytes = [0; EVENT * 64];
    match file.read(&mut bytes) {
        Ok(0) => None,
        Ok(length) => Some(bytes[..length].chunks_exact(EVENT).map(parse).collect()),
        Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => Some(Vec::new()),
        Err(_) => None,
    }
}

fn open(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(path)
}

fn tell(file: &File, request: libc::Ioctl, value: libc::c_ulong) -> std::io::Result<()> {
    let done = unsafe { libc::ioctl(file.as_raw_fd(), request, value) };
    if done < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
}

/// The keyboard that everything else sees instead of the real ones.
fn make_keyboard() -> std::io::Result<File> {
    let file = open(Path::new("/dev/uinput"))?;
    for kind in [EV_KEY, EV_LED] {
        tell(&file, SET_KIND, kind.into())?;
    }
    // Without the buttons of mice and joysticks, or it would pass for one.
    for key in (1..=255).chain(0x160..=0x21f) {
        tell(&file, SET_KEY, key)?;
    }
    for light in 0..=10 {
        tell(&file, SET_LED, light)?;
    }
    let mut setup = Setup { id: [BUS_VIRTUAL, 1, 1, 1], name: [0; 80], effects: 0 };
    let name = b"Universal OS keys that count";
    setup.name[..name.len()].copy_from_slice(name);
    let done = unsafe { libc::ioctl(file.as_raw_fd(), SETUP, &setup) };
    if done < 0 {
        return Err(std::io::Error::last_os_error());
    }
    tell(&file, CREATE, 0)?;
    Ok(file)
}

fn bits(file: &File, request: libc::Ioctl) -> Option<[u8; KEY_BYTES]> {
    let mut bytes = [0u8; KEY_BYTES];
    let done = unsafe { libc::ioctl(file.as_raw_fd(), request, bytes.as_mut_ptr()) };
    (done >= 0).then_some(bytes)
}

fn has(bytes: &[u8; KEY_BYTES], key: usize) -> bool {
    bytes[key / 8] & 1 << (key % 8) != 0
}

/// Letters or a number pad, and no mouse. Keys for sound and brightness often are a device of
/// their own, which stays as it is.
fn is_keyboard(file: &File) -> bool {
    let mut id = [0u16; 4];
    let done = unsafe { libc::ioctl(file.as_raw_fd(), GET_ID, id.as_mut_ptr()) };
    done >= 0
        && id[0] != BUS_VIRTUAL
        && bits(file, GET_KEYS).is_some_and(|keys| (has(&keys, KEY_A) || has(&keys, KEY_KP1)) && !has(&keys, BTN_LEFT))
}

struct Keyboard {
    path: PathBuf,
    file: File,
    /// Its keys come to us alone.
    is_ours: bool,
}

impl Keyboard {
    /// Not while a key is down: the others would never hear that it was let go.
    fn take(&mut self) {
        let is_free = bits(&self.file, GET_PRESSED).is_some_and(|keys| keys.iter().all(|byte| *byte == 0));
        self.is_ours = is_free && tell(&self.file, GRAB, 1).is_ok();
    }
}

fn find_new(keyboards: &mut Vec<Keyboard>) {
    let entries = fs::read_dir("/dev/input").into_iter().flatten().flatten();
    for path in entries.filter(|entry| entry.file_name().to_string_lossy().starts_with("event")).map(|entry| entry.path()) {
        if keyboards.iter().any(|keyboard| keyboard.path == path) {
            continue;
        }
        if let Some(file) = open(&path).ok().filter(is_keyboard) {
            keyboards.push(Keyboard { path, file, is_ours: false });
        }
    }
}

/// Says when a device comes.
fn watch() -> std::io::Result<File> {
    let number = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if number < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let file = unsafe { File::from_raw_fd(number) };
    unsafe { libc::inotify_add_watch(number, c"/dev/input".as_ptr(), libc::IN_CREATE | libc::IN_ATTRIB) };
    Ok(file)
}

/* ---------- The program ---------- */

fn work(wish: Wish) -> std::io::Result<()> {
    let mut ours = make_keyboard()?;
    let mut news = watch()?;
    // The compositor has to know the new keyboard before the old ones fall silent.
    std::thread::sleep(Duration::from_millis(700));
    let mut keyboards = Vec::new();
    find_new(&mut keyboards);
    let mut filter = Filter { wish, ..Filter::default() };
    let start = Instant::now();
    let now = || start.elapsed().as_millis() as u64;
    loop {
        keyboards.iter_mut().filter(|keyboard| !keyboard.is_ours).for_each(Keyboard::take);
        let is_waiting = keyboards.iter().any(|keyboard| !keyboard.is_ours);
        let next = filter.next().map(|due| due.saturating_sub(now())).into_iter().chain(is_waiting.then_some(50)).min();
        let numbers = [ours.as_raw_fd(), news.as_raw_fd()].into_iter().chain(keyboards.iter().map(|keyboard| keyboard.file.as_raw_fd()));
        let mut asked: Vec<libc::pollfd> = numbers.map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }).collect();
        unsafe { libc::poll(asked.as_mut_ptr(), asked.len() as libc::nfds_t, next.map_or(-1, |time| time as i32 + 1)) };

        // Caps Lock and its friends have their lights on the real keyboards.
        for (kind, code, value) in receive(&mut ours).unwrap_or_default() {
            if kind == EV_LED {
                keyboards.iter_mut().for_each(|keyboard| drop(send(&mut keyboard.file, EV_LED, code, value)));
            }
        }
        let mut heard = Vec::new();
        let count = keyboards.len();
        keyboards.retain_mut(|keyboard| {
            let events = receive(&mut keyboard.file);
            // Before it is ours, the others hear it, too.
            heard.extend(events.iter().flatten().filter(|_| keyboard.is_ours).copied());
            events.is_some()
        });
        for (kind, code, value) in heard {
            // 2 is a key that repeats. Whoever gets our keys repeats them.
            if let Some((code, is_down)) = (kind == EV_KEY && value < 2).then(|| filter.key(code, value == 1, now())).flatten() {
                send(&mut ours, EV_KEY, code, is_down.into())?;
            }
        }
        for code in filter.ripe(now()) {
            send(&mut ours, EV_KEY, code, 1)?;
        }
        if keyboards.len() < count {
            for code in filter.forget() {
                send(&mut ours, EV_KEY, code, 0)?;
            }
        }
        let mut names = [0; 4096];
        if news.read(&mut names).is_ok() {
            find_new(&mut keyboards);
        }
    }
}

/// universal-os-keeper --keys
pub fn main() -> i32 {
    let wish = Wish::of(NOW);
    if wish == Wish::default() {
        return 0;
    }
    match work(wish) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Slow keys and bounce keys do not work: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(slow: u64, bounce: u64) -> Filter {
        Filter { wish: Wish { slow, bounce }, ..Filter::default() }
    }

    #[test]
    fn a_wish_is_two_small_numbers() {
        assert_eq!(Wish::read("300 0\n"), Some(Wish { slow: 300, bounce: 0 }));
        assert!(["", "300", "300 2001", "-1 0", "a b"].iter().all(|text| Wish::read(text).is_none()));
    }

    #[test]
    fn a_slow_key_counts_after_its_time() {
        let mut keys = filter(300, 0);
        // Touched by mistake.
        assert_eq!((keys.key(30, true, 0), keys.key(30, false, 100)), (None, None));
        assert!(keys.ripe(500).is_empty());
        assert_eq!((keys.key(30, true, 1000), keys.next()), (None, Some(1300)));
        assert!(keys.ripe(1299).is_empty());
        assert_eq!(keys.ripe(1300), [30]);
        assert_eq!((keys.next(), keys.key(30, false, 1500)), (None, Some((30, false))));
    }

    #[test]
    fn a_key_that_bounces_counts_once() {
        let mut keys = filter(0, 300);
        assert_eq!(keys.key(30, true, 0), Some((30, true)));
        assert_eq!(keys.key(30, false, 50), Some((30, false)));
        assert_eq!((keys.key(30, true, 100), keys.key(30, false, 150)), (None, None));
        // Another key is no mistake.
        assert_eq!(keys.key(48, true, 160), Some((48, true)));
        assert_eq!(keys.key(30, true, 351), Some((30, true)));
    }

    #[test]
    fn a_keyboard_that_is_gone_holds_nothing() {
        let mut keys = filter(0, 100);
        keys.key(42, true, 0);
        keys.key(30, true, 10);
        assert_eq!(keys.forget(), [30, 42]);
        assert_eq!(keys.key(30, false, 20), None);
    }

    #[test]
    fn the_numbers_of_the_kernel_are_right() {
        assert_eq!((GRAB as u32, SETUP as u32, CREATE as u32), (0x4004_4590, 0x405c_5503, 0x5501));
        assert_eq!((GET_ID as u32, SET_KEY as u32), (0x8008_4502, 0x4004_5565));
        assert_eq!(parse(&event(EV_KEY, 30, -1)), (EV_KEY, 30, -1));
    }
}
