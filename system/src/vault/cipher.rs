//! gocryptfs, the program that keeps the files of a locked folder. It encrypts every file on its
//! own, so a crash can only ever touch the file that was being written, and there is no size that
//! has to be chosen before.
//!
//! The encrypted files lie in the locked folder itself, under ".locked", and the plain view is
//! mounted over that same folder. So the folder keeps its path, for every app, open or not.
//! A password only ever goes through a pipe.

use crate::files::why;
use crate::run::Answer;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PROGRAM: &str = "gocryptfs";
/// How our mounts are called in the list of the kernel.
const NAME: &str = "universal-os-locked";
const WRONG_PASSWORD: i32 = 12;
/// An old computer under load needs a while for the password alone.
const LONGEST: Duration = Duration::from_secs(90);

/// Why a folder did not open.
#[derive(Debug, PartialEq)]
pub enum Fail {
    Password,
    Other(String),
}

impl From<String> for Fail {
    fn from(reason: String) -> Self {
        Fail::Other(reason)
    }
}

impl From<&str> for Fail {
    fn from(reason: &str) -> Self {
        Fail::Other(reason.into())
    }
}

pub fn is_here() -> bool {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| folder.join(PROGRAM).is_file())
}

/// Whether this process gave up the right to start programs of root, as the desktop does.
fn is_bound() -> bool {
    unsafe { libc::prctl(libc::PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) == 1 }
}

/// A program that mounts needs fusermount3, which belongs to root. The desktop may not start that
/// itself, so the systemd of the user does it. The pipes go along, and the exit code comes back.
fn mounting(program: &str) -> Command {
    if !is_bound() {
        return Command::new(program);
    }
    let mut command = Command::new("systemd-run");
    command.args(["--user", "--quiet", "--collect", "--pipe", "--wait", "--expand-environment=no", "--description=A locked folder"]);
    // At the end of the session it gets time to write what is left.
    command.args(["--property=TimeoutStopSec=20", "--", program]);
    command
}

fn spawn(mut command: Command, input: Option<&str>) -> Answer<Child> {
    let mut child = command
        .env("LC_ALL", "C.UTF-8")
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => "The part of the system that locks folders is missing. An update of the system adds it".to_owned(),
            _ => format!("The folder cannot be locked or opened: {error}"),
        })?;
    if let (Some(text), Some(mut pipe)) = (input, child.stdin.take()) {
        // A program that ended already does not read it.
        let _ = pipe.write_all(text.as_bytes());
    }
    Ok(child)
}

/// The last line that a program wrote. Names of files never go into a log from here.
fn last_line(child: &mut Child) -> String {
    let mut text = String::new();
    if let Some(mut errors) = child.stderr.take() {
        let _ = errors.read_to_string(&mut text);
    }
    text.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("It failed for an unknown reason").trim().to_owned()
}

fn outcome(child: &mut Child) -> Result<(), Fail> {
    // Read first, so a program that writes a lot can end.
    let reason = last_line(child);
    let status = child.wait().map_err(|error| error.to_string())?;
    match status.code() {
        Some(0) => Ok(()),
        Some(WRONG_PASSWORD) => Err(Fail::Password),
        _ if reason.contains("no space left") => Err(Fail::Other("The disk is full".into())),
        _ => Err(Fail::Other(format!("The locked folder reports: {reason}"))),
    }
}

/// Runs gocryptfs for something other than mounting. Passwords go in one per line.
fn ask(args: &[&str], paths: &[&Path], lines: &str) -> Result<(), Fail> {
    let mut command = Command::new(PROGRAM);
    command.args(args).args(["-q", "-nosyslog", "--"]).args(paths);
    outcome(&mut spawn(command, Some(lines))?)
}

/// The processors of the first 64-bit computers have no instructions for AES. This cipher is three
/// times faster there.
fn is_without_aes() -> bool {
    let about = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    about.lines().find(|line| line.starts_with("flags") || line.starts_with("Features")).is_some_and(|line| !line.split_whitespace().any(|flag| flag == "aes"))
}

/// Prepares an empty folder for encrypted files.
pub fn make(cipher: &Path, password: &str) -> Result<(), Fail> {
    let other = ["-init", "-xchacha"];
    ask(if is_without_aes() { &other } else { &other[..1] }, &[cipher], &format!("{password}\n"))
}

/// The main key lies in a small file, encrypted with the password. A second file holds the same
/// one, encrypted with the recovery key. This makes `to` from `from` with another password. What
/// was in `to` stays until the new file is complete and on the disk.
pub fn rewrap(cipher: &Path, from: &Path, old: &str, to: &Path, new: &str) -> Result<(), Fail> {
    let between = to.with_extension("new");
    let _ = fs::remove_file(&between);
    let done = (|| {
        fs::copy(from, &between).map_err(why)?;
        // The original can only be read.
        fs::set_permissions(&between, fs::Permissions::from_mode(0o600)).map_err(why)?;
        ask(&["-passwd", "-config", &between.to_string_lossy()], &[cipher], &format!("{old}\n{new}\n"))?;
        File::open(&between).and_then(|file| file.sync_all()).map_err(why)?;
        fs::rename(&between, to).map_err(why)?;
        let folder = to.parent().ok_or("This place cannot be used")?;
        File::open(folder).and_then(|folder| folder.sync_all()).map_err(why)?;
        Ok(())
    })();
    if done.is_err() {
        let _ = fs::remove_file(&between);
    }
    done
}

/* ---------- Mounting ---------- */

#[derive(Clone, Copy, Default)]
pub struct How {
    pub read_only: bool,
    /// Closes by itself after this many minutes in which nobody used it.
    pub minutes: Option<u64>,
}

/// The view of a locked folder that is open. Its program ends when the view is unmounted.
pub struct View {
    child: Child,
    pub place: PathBuf,
}

/// Mounts the plain view of the encrypted files. `place` can be the folder around them, so they are
/// opened before anything lies above.
pub fn mount(cipher: &Path, config: &Path, place: &Path, password: &str, how: How) -> Result<View, Fail> {
    const OPEN_FIRST: &str = r#"exec 7< "$1" 8< "$2" && shift 2 && exec gocryptfs "$@""#;
    let mut command = mounting("/bin/sh");
    command.args(["-c", OPEN_FIRST, "locked"]).args([cipher, config]);
    command.args(["-fg", "-q", "-nosyslog", "-nonempty", "-fsname", NAME, "-config", "/proc/self/fd/8"]);
    if how.read_only {
        command.arg("-ro");
    }
    if let Some(minutes) = how.minutes {
        command.args(["-idle", &format!("{minutes}m")]);
    }
    command.args(["--", "/proc/self/fd/7"]).arg(place);
    let place = place.canonicalize().map_err(why)?;
    let mut child = spawn(command, Some(&format!("{password}\n")))?;
    let end = Instant::now() + LONGEST;
    loop {
        if is_open(&place) {
            // Nobody reads what it says from now on, and a full pipe would stop it.
            if let Some(mut errors) = child.stderr.take() {
                std::thread::spawn(move || std::io::copy(&mut errors, &mut std::io::sink()));
            }
            return Ok(View { child, place });
        }
        if child.try_wait().map_err(|error| error.to_string())?.is_some() {
            outcome(&mut child)?;
            return Err(Fail::Other("The folder closed immediately after it was opened".into()));
        }
        if Instant::now() > end {
            let _ = child.kill();
            let _ = child.wait();
            let _ = unmount(&place, true);
            return Err(Fail::Other("The folder took too long to open".into()));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl View {
    /// Closes a view that only we use, and waits until everything is written.
    pub fn close(mut self) -> Answer<()> {
        unmount(&self.place, false)?;
        self.child.wait().map(drop).map_err(|error| error.to_string())
    }

    /// Lets the view live on by itself.
    pub fn leave(mut self) {
        std::thread::spawn(move || self.child.wait());
    }
}

pub const BUSY: &str = "Something is still using this folder";

/// `anyway` takes the folder away also from programs that use it. What they have open they can
/// still write to the end.
pub fn unmount(place: &Path, anyway: bool) -> Answer<()> {
    // A preview that was just closed needs a moment.
    for wait in [100, 200, 400, 0] {
        let mut command = mounting("fusermount3");
        command.arg(if anyway { "-uz" } else { "-u" }).arg("--").arg(place);
        let mut child = spawn(command, None)?;
        let reason = last_line(&mut child);
        let is_good = child.wait().is_ok_and(|status| status.success());
        if is_good || !is_open(place) {
            return Ok(());
        }
        if !reason.contains("busy") {
            return Err(format!("The folder could not be closed: {reason}"));
        }
        std::thread::sleep(Duration::from_millis(wait));
    }
    Err(BUSY.into())
}

/// The places of the locked folders that are open, as the kernel knows them.
pub fn all_open() -> Vec<PathBuf> {
    read_mounts(&fs::read("/proc/self/mountinfo").unwrap_or_default())
}

pub fn is_open(place: &Path) -> bool {
    all_open().iter().any(|open| open == place)
}

/// Everything that is mounted at a place or below it, of any kind.
pub fn mounted_below(place: &Path) -> Vec<PathBuf> {
    let text = fs::read("/proc/self/mountinfo").unwrap_or_default();
    text.split(|byte| *byte == b'\n').filter_map(place_in).filter(|mount| mount.starts_with(place)).collect()
}

fn place_in(line: &[u8]) -> Option<PathBuf> {
    line.split(|byte| *byte == b' ').nth(4).map(plain)
}

fn read_mounts(text: &[u8]) -> Vec<PathBuf> {
    let is_ours = |line: &&[u8]| {
        let line = String::from_utf8_lossy(line);
        let mut end = line.split_once(" - ").map_or("", |(_, end)| end).split(' ');
        end.next() == Some("fuse.gocryptfs") && end.next() == Some(NAME)
    };
    text.split(|byte| *byte == b'\n').filter(is_ours).filter_map(place_in).collect()
}

/// A space is written as "\040" in that list.
fn plain(text: &[u8]) -> PathBuf {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text;
    while let [first, after @ ..] = rest {
        let number = after.get(..3).filter(|_| *first == b'\\').and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok());
        bytes.push(number.unwrap_or(*first));
        rest = if number.is_some() { &after[3..] } else { after };
    }
    PathBuf::from(std::ffi::OsString::from_vec(bytes))
}

/// Waits until something is mounted or unmounted. The kernel wakes us up, so this costs nothing.
pub fn wait_for_change(mounts: &mut File) {
    let mut wait = libc::pollfd { fd: mounts.as_raw_fd(), events: libc::POLLPRI, revents: 0 };
    unsafe { libc::poll(&mut wait, 1, -1) };
}

/// Makes the next reading of these files come from the disk, and not from memory.
pub fn forget_cache(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            forget_cache(&path);
        } else if let Ok(file) = File::open(&path) {
            unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The tests with real encryption run where the program is. On GitHub it always is.
    pub fn is_missing() -> bool {
        let missing = !is_here();
        assert!(!missing || std::env::var_os("CI").is_none(), "gocryptfs has to be installed for the tests");
        missing
    }

    #[test]
    fn open_folders_are_found_in_the_list_of_the_kernel() {
        let text = concat!(
            "22 1 0:20 / / rw,relatime shared:1 - btrfs /dev/sda2 rw\n",
            "90 22 0:50 / /home/a/My\\040Secret rw,nosuid,nodev shared:9 - fuse.gocryptfs universal-os-locked rw,user_id=1000\n",
            "91 22 0:51 / /home/a/other rw - fuse.gocryptfs /home/a/cipher rw\n",
            "92 22 0:52 / /home/a/\\134040 rw - fuse.gocryptfs universal-os-locked rw\n",
            "93 22 0:53 / /home/a/fake rw - fuse.sshfs universal-os-locked rw\n",
        );
        assert_eq!(read_mounts(text.as_bytes()), [Path::new("/home/a/My Secret"), Path::new("/home/a/\\040")]);
    }
}
