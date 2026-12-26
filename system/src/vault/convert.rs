//! Turns a folder into a locked one, and back. This is the only place where files of the user are
//! deleted by themselves, so the order is strict:
//!
//! 1. A note about the work is written, and a hidden folder is made next to the folder.
//! 2. The copy is made in it, closed, read back from the disk and compared with the originals.
//! 3. Both folders change places in one step. The kernel does that completely or not at all.
//! 4. Only when nothing has changed the originals since then, they are deleted.
//!
//! When the power fails, `resume` sees from the folders themselves how far it came: before step 3
//! the hidden folder is ours and goes, after it the hidden one holds what is not needed any more.
//! When it is not sure, both stay and the user is told.

use super::cipher::{self, Fail, How};
use super::twin::{self, Watch};
use crate::files::{free, why};
use crate::run::Answer;
use serde_json::{json, Value};
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Holds the encrypted files and the two wrapped keys. It begins with a dot, so a closed folder
/// looks empty in every app.
pub const HIDDEN: &str = ".locked";
const FILES: &str = "files";
const RECOVERY: &str = "recovery.conf";
const ABOUT: &str = "about.json";
const READ_ME: &str = "\
This folder is locked by Universal OS. Its files are encrypted with gocryptfs.

Open it in Files with its password. On another Linux computer with gocryptfs:
  gocryptfs .locked/files another-empty-folder
With the recovery key instead, as small letters without dashes:
  gocryptfs -config .locked/recovery.conf .locked/files another-empty-folder

Do not change or delete anything in here. Without these files nobody can open the folder.
";
const WORK: &str = ".universal-os-lock-";
const NOTE: &str = "job.json";
/// Stays free, so the computer goes on working while a folder is copied.
const ROOM: u64 = 200 << 20;

/// Where the notes about running work are, and where a copy is looked at.
pub struct Ground {
    pub jobs: PathBuf,
    pub views: PathBuf,
}

/// The parts of a locked folder, wherever it is.
pub struct Parts {
    pub files: PathBuf,
    pub config: PathBuf,
    pub recovery: PathBuf,
}

pub fn parts(folder: &Path) -> Parts {
    let hidden = folder.join(HIDDEN);
    let files = hidden.join(FILES);
    Parts { config: files.join("gocryptfs.conf"), recovery: hidden.join(RECOVERY), files }
}

fn about(folder: &Path) -> Option<Value> {
    let text = fs::read(folder.join(HIDDEN).join(ABOUT)).ok().filter(|text| text.len() < 1 << 16)?;
    serde_json::from_slice(&text).ok()
}

/// Whether this is a locked folder that is closed. An open one shows its files instead.
pub fn is_locked(folder: &Path) -> bool {
    folder.join(HIDDEN).join(ABOUT).symlink_metadata().is_ok_and(|about| about.is_file())
}

/// What lies beside the encrypted files of a closed folder. Such files are not encrypted. They come
/// from a program that works on the disk without this one, such as another system or a backup.
pub fn beside(folder: &Path) -> Answer<Vec<PathBuf>> {
    Ok(twin::names(folder)?.into_iter().filter(|name| name != HIDDEN).map(|name| folder.join(name)).collect())
}

/// The number that a locked folder got when it was locked.
pub fn id_of(folder: &Path) -> Option<String> {
    about(folder)?["id"].as_str().map(str::to_owned)
}

/// What is kept in `HIDDEN` and holds that number.
pub const ABOUT_INSIDE: &str = ".locked/about.json";

fn is_from(folder: &Path, id: &str) -> bool {
    about(folder).is_some_and(|about| about["id"] == id)
}

/* ---------- Small steps that reach the disk ---------- */

fn sync(folder: &Path) -> Answer<()> {
    File::open(folder).and_then(|folder| folder.sync_all()).map_err(why)
}

/// Writes a small file completely or not at all.
pub fn keep(file: &Path, text: &str) -> Answer<()> {
    let folder = file.parent().ok_or("This place cannot be used")?;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(why)?;
    let between = file.with_extension("new");
    let mut new = File::create(&between).map_err(why)?;
    new.write_all(text.as_bytes()).and_then(|()| new.sync_all()).map_err(why)?;
    fs::rename(&between, file).map_err(why)?;
    sync(folder)
}

pub fn set_mode(path: &Path, mode: u32) -> Answer<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(why)
}

/// Two folders on one disk change places.
fn exchange(one: &Path, other: &Path) -> io::Result<()> {
    let path = |path: &Path| CString::new(path.as_os_str().as_bytes()).unwrap_or_default();
    let (one, other) = (path(one), path(other));
    match unsafe { libc::renameat2(libc::AT_FDCWD, one.as_ptr(), libc::AT_FDCWD, other.as_ptr(), libc::RENAME_EXCHANGE) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/* ---------- The note about the work ---------- */

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Lock,
    Free,
}

struct Job {
    id: String,
    kind: Kind,
    folder: PathBuf,
    /// The hidden folder. "new" in it changes places with the folder.
    work: PathBuf,
    /// The state of what gets deleted, once the copy of it was found to be right.
    stamp: Option<String>,
    /// What is hidden is not needed any more, and deleting it can have begun.
    over: bool,
    note: PathBuf,
}

fn new_id() -> Answer<String> {
    let mut random = [0u8; 12];
    let size = unsafe { libc::getrandom(random.as_mut_ptr().cast(), random.len(), 0) };
    if size != random.len() as isize {
        return Err("Random numbers are not available on this system".into());
    }
    Ok(random.iter().map(|byte| format!("{byte:02x}")).collect())
}

impl Job {
    fn begin(ground: &Ground, kind: Kind, folder: &Path) -> Answer<Self> {
        let id = new_id()?;
        let work = folder.parent().ok_or("This folder cannot be locked")?.join(format!("{WORK}{id}"));
        let mut job = Job { note: ground.jobs.join(format!("{id}.json")), id, kind, folder: folder.into(), work, stamp: None, over: false };
        job.write()?;
        let made = fs::DirBuilder::new().mode(0o700).create(&job.work).map_err(why).and_then(|()| {
            keep(&job.work.join(NOTE), &json!({ "id": job.id }).to_string())?;
            fs::DirBuilder::new().mode(0o700).create(job.new_one()).map_err(why)?;
            sync(&job.work)
        });
        if let Err(reason) = made {
            let _ = job.clean();
            return Err(reason);
        }
        Ok(job)
    }

    fn new_one(&self) -> PathBuf {
        self.work.join("new")
    }

    fn write(&self) -> Answer<()> {
        let path = |path: &Path| path.to_str().map(str::to_owned).ok_or("This name cannot be used");
        let kind = if self.kind == Kind::Lock { "lock" } else { "free" };
        let note = json!({
            "id": self.id, "kind": kind, "folder": path(&self.folder)?, "work": path(&self.work)?, "stamp": self.stamp, "over": self.over,
        });
        keep(&self.note, &note.to_string())
    }

    fn read(note: &Path) -> Option<Self> {
        let about: Value = serde_json::from_slice(&fs::read(note).ok()?).ok()?;
        let text = |key: &str| about[key].as_str().map(str::to_owned);
        let kind = match about["kind"].as_str()? {
            "lock" => Kind::Lock,
            "free" => Kind::Free,
            _ => return None,
        };
        let (id, folder, work) = (text("id")?, PathBuf::from(text("folder")?), PathBuf::from(text("work")?));
        // A folder is only deleted under the name that we gave it.
        let is_ours = work.file_name()?.to_str()? == format!("{WORK}{id}") && work.parent() == folder.parent();
        is_ours.then(|| Job { id, kind, folder, work, stamp: text("stamp"), over: about["over"] == true, note: note.into() })
    }

    /// Deletes the hidden folder and the note. Only called when nothing in it is needed.
    fn clean(&mut self) -> Answer<()> {
        self.over = true;
        // On a full disk this fails, and then deleting is what helps.
        let _ = self.write();
        if self.work.symlink_metadata().is_ok() {
            // Last the note in it, so a second try still knows what this is.
            twin::remove(&self.new_one())?;
            twin::remove(&self.work)?;
        }
        match fs::remove_file(&self.note) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(why(error)),
            _ => Ok(()),
        }
    }

    /// Whether what is hidden is only our copy, so that it can go. A closed folder has its mark, and
    /// which one of the two has it tells how far the work came.
    fn is_untouched(&self) -> bool {
        // Written before the folders change places.
        self.stamp.is_none()
            || match self.kind {
                Kind::Lock => !is_locked(&self.folder) && is_from(&self.new_one(), &self.id),
                Kind::Free => is_locked(&self.folder) && !is_locked(&self.new_one()),
            }
    }

    fn is_swapped(&self) -> bool {
        match self.kind {
            Kind::Lock => is_from(&self.folder, &self.id) && !is_locked(&self.new_one()),
            Kind::Free => is_locked(&self.new_one()) && !is_locked(&self.folder) && self.folder.is_dir(),
        }
    }

    /// Whether the hidden folder is one that we made.
    fn is_ours(&self) -> bool {
        let note = fs::read(self.work.join(NOTE)).ok().and_then(|text| serde_json::from_slice::<Value>(&text).ok());
        note.is_some_and(|note| note["id"] == self.id.as_str())
    }
}

/* ---------- For tests: the power fails here ---------- */

#[cfg(test)]
thread_local!(pub static POWER_FAILS: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") });

#[cfg(test)]
const NO_POWER: &str = "the power failed";

#[allow(unused_variables)]
fn point(name: &str) -> Answer<()> {
    #[cfg(test)]
    if POWER_FAILS.with(|at| at.get() == name) {
        return Err(NO_POWER.into());
    }
    Ok(())
}

fn no_power<T>(result: &Result<T, Fail>) -> bool {
    #[cfg(test)]
    return matches!(result, Err(Fail::Other(reason)) if reason == NO_POWER);
    #[cfg(not(test))]
    {
        let _ = result;
        false
    }
}

/* ---------- Checks before anything happens ---------- */

/// What a folder has to be, so that it can be copied and replaced.
fn check(folder: &Path, needed: u64) -> Answer<()> {
    let users = twin::users(folder);
    if !users.is_empty() {
        return Err(format!("{} still uses files in this folder. Close them there and try again", twin::list_of(&users)));
    }
    if !cipher::mounted_below(folder).is_empty() {
        return Err("Something in this folder is still open. Close it first".into());
    }
    let parent = folder.parent().ok_or("This folder cannot be locked")?;
    let (own, around) = (folder.symlink_metadata().map_err(why)?, parent.metadata().map_err(why)?);
    if !own.is_dir() || own.dev() != around.dev() {
        return Err("This is not a folder on the disk of the system".into());
    }
    let free = twin::room(parent);
    if free < needed + ROOM {
        let gigabytes = |bytes: u64| format!("{:.1} GB", bytes as f64 / 1e9);
        return Err(format!(
            "There is not enough free space. A copy is made and checked before the old files are deleted. This requires {}, and {} are free",
            gigabytes(needed + ROOM), gigabytes(free)
        ));
    }
    Ok(())
}

/// Encrypted files are a little larger, and each one takes at least one block.
fn needed(size: twin::Size) -> u64 {
    size.bytes + size.bytes / 100 + size.files * 8192
}

pub struct Keys<'a> {
    pub password: &'a str,
    /// The recovery key, as the disk knows it.
    pub recovery: &'a str,
}

/// The part of the work that is done, from 0 to 1. Copying and comparing count the same.
fn progress<'a>(total: u64, tell: &'a dyn Fn(f64)) -> impl Fn(u64) + 'a {
    let done = std::cell::Cell::new(0u64);
    move |bytes| {
        done.set(done.get() + bytes);
        tell((done.get() as f64 / (2 * total.max(1)) as f64).min(1.0));
    }
}

fn view_of(ground: &Ground, job: &Job) -> Answer<PathBuf> {
    let place = ground.views.join(&job.id);
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&place).map_err(why)?;
    Ok(place)
}

fn unused(ground: &Ground, id: &str) {
    let place = ground.views.join(id);
    if cipher::is_open(&place) {
        let _ = cipher::unmount(&place, true);
    }
    let _ = fs::remove_dir(place);
}

/* ---------- Locking ---------- */

/// Encrypts a folder. When this fails for any reason, the folder is as it was before.
pub fn lock(ground: &Ground, folder: &Path, keys: &Keys, stop: &std::sync::atomic::AtomicBool, tell: &dyn Fn(f64)) -> Result<(), Fail> {
    let size = twin::measure(folder)?;
    check(folder, needed(size))?;
    let before = twin::stamp(folder)?;
    let mut job = Job::begin(ground, Kind::Lock, folder)?;
    let count = progress(size.bytes, tell);
    let watch = Watch { stop, tell: &count };
    let result = encrypt(ground, &mut job, keys, &before, &watch);
    finish(ground, job, result)
}

fn finish(ground: &Ground, mut job: Job, result: Result<(), Fail>) -> Result<(), Fail> {
    if no_power(&result) {
        return result;
    }
    unused(ground, &job.id);
    match result {
        Err(reason) => {
            // When the folders could not change back, `resume` looks at them again.
            if job.is_untouched() {
                let _ = job.clean();
            }
            Err(reason)
        }
        Ok(()) => job.clean().map_err(|reason| {
            Fail::Other(format!("It is done, but the old files could not be deleted yet: {reason}. Another attempt is made when the computer starts"))
        }),
    }
}

fn encrypt(ground: &Ground, job: &mut Job, keys: &Keys, before: &str, watch: &Watch) -> Result<(), Fail> {
    let folder = job.folder.clone();
    let new = job.new_one();
    let parts = parts(&new);
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&parts.files).map_err(why)?;
    cipher::make(&parts.files, keys.password)?;
    cipher::rewrap(&parts.files, &parts.config, keys.password, &parts.recovery, keys.recovery)?;
    fs::write(new.join(HIDDEN).join("read me.txt"), READ_ME).map_err(why)?;
    point("made")?;

    let place = view_of(ground, job)?;
    let view = cipher::mount(&parts.files, &parts.config, &place, keys.password, How::default())?;
    let copied = twin::copy(&folder, &place, watch);
    let closed = view.close();
    copied?;
    closed?;
    point("copied")?;

    // The proof is read from the disk, with the other key, so that one is known to work too.
    settle(&job.work)?;
    cipher::forget_cache(&parts.files);
    let view = cipher::mount(&parts.files, &parts.recovery, &place, keys.recovery, How { read_only: true, minutes: None })?;
    let same = twin::compare(&folder, &place, watch);
    let closed = view.close();
    same?;
    closed?;
    twin::copy_marks(&folder, &new).map_err(why)?;
    // From here on it counts as a locked folder.
    keep(&new.join(HIDDEN).join(ABOUT), &json!({ "version": 1, "id": job.id, "with": "gocryptfs" }).to_string())?;
    point("compared")?;
    swap(job, before)
}

/// Waits until everything has arrived on the disk itself.
fn settle(path: &Path) -> Answer<()> {
    crate::carry::settle(path)
}

/// Puts the finished copy in the place of the original.
fn swap(job: &mut Job, before: &str) -> Result<(), Fail> {
    let (folder, new) = (job.folder.clone(), job.new_one());
    let changed = "Something has changed in this folder in the meantime. Nothing was replaced. Close the apps that use it and try again";
    job.stamp = Some(before.to_owned());
    job.write()?;
    settle(&job.work)?;
    let is_same = || twin::stamp(&folder).is_ok_and(|now| now == before);
    if !is_same() || !twin::users(&folder).is_empty() {
        return Err(Fail::Other(changed.into()));
    }
    point("before")?;
    // A folder can only move when it may be written.
    let mode = folder.metadata().map_err(why)?.mode() & 0o7777;
    set_mode(&folder, mode | 0o700)?;
    let back = |from: io::Error| {
        let _ = set_mode(&folder, mode);
        match from.raw_os_error() {
            Some(libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP) => "The format of this disk does not allow replacing a folder in one step, so nothing was changed".into(),
            _ => why(from),
        }
    };
    exchange(&new, &folder).map_err(back)?;
    if job.kind == Kind::Lock {
        let _ = set_mode(&folder, 0o500);
    } else {
        let _ = set_mode(&folder, new_mode(&folder));
    }
    settle(&job.work)?;
    point("swapped")?;
    // A program could have been faster than us.
    let _ = set_mode(&new, mode);
    let is_same = twin::stamp(&new).is_ok_and(|now| now == before);
    if !is_same || !twin::users(&new).is_empty() {
        let _ = set_mode(&new, 0o700);
        let _ = set_mode(&folder, 0o700);
        exchange(&new, &folder).map_err(|error| format!("{}. The old files are still in “{}”", why(error), new.display()))?;
        let _ = set_mode(&folder, mode);
        job.stamp = None;
        job.write()?;
        return Err(Fail::Other(changed.into()));
    }
    point("sure")?;
    Ok(())
}

fn new_mode(folder: &Path) -> u32 {
    folder.metadata().map_or(0o755, |about| about.mode() & 0o7777 | 0o700)
}

/* ---------- Taking the lock away ---------- */

/// Puts plain files in the place of a locked folder that is closed. `config` is the wrapped key
/// that `password` opens. What lies beside the encrypted files comes along, because the old folder
/// is deleted afterwards.
pub fn free_again(ground: &Ground, folder: &Path, password: &str, recovery: bool, stop: &std::sync::atomic::AtomicBool, tell: &dyn Fn(f64)) -> Result<(), Fail> {
    let old = parts(folder);
    let config = if recovery { &old.recovery } else { &old.config };
    let mut job = Job::begin(ground, Kind::Free, folder)?;
    let result = (|| {
        let place = view_of(ground, &job)?;
        let how = How { read_only: true, minutes: None };
        let view = cipher::mount(&old.files, config, &place, password, how)?;
        let work = (|| {
            let mut size = twin::measure(&place)?;
            let beside = beside(folder)?;
            for item in &beside {
                let more = twin::measure(item)?;
                size = twin::Size { files: size.files + more.files, bytes: size.bytes + more.bytes };
            }
            check(folder, needed(size))?;
            let before = twin::stamp(folder)?;
            let count = progress(size.bytes, tell);
            let watch = Watch { stop, tell: &count };
            let new = job.new_one();
            twin::copy(&place, &new, &watch)?;
            point("copied")?;
            settle(&job.work)?;
            cipher::forget_cache(&new);
            twin::compare(&place, &new, &watch)?;
            for item in &beside {
                twin::copy_one(item, &free(&new, &item.file_name().unwrap_or_default().to_string_lossy()), &watch)?;
            }
            if !beside.is_empty() {
                settle(&job.work)?;
                twin::dress(&place, &new)?;
            }
            // A tag that was put on the closed folder is newer than the one in it.
            twin::copy_marks(folder, &new).map_err(why)?;
            point("compared")?;
            Ok::<_, String>(before)
        })();
        let closed = view.close();
        let before = work?;
        closed?;
        swap(&mut job, &before)
    })();
    finish(ground, job, result)
}

/* ---------- After a crash ---------- */

#[derive(Debug, PartialEq)]
pub enum Found {
    /// Nothing was replaced. The folder is as it was.
    AsBefore(PathBuf),
    /// It was replaced already, and the rest is done now.
    Finished(PathBuf),
    /// Both were kept, the second one under a new name.
    Both(PathBuf, PathBuf),
}

/// Ends the work that a crash interrupted. Nothing is deleted unless it is clear what it is.
pub fn resume(ground: &Ground) -> Vec<Found> {
    let mut found = Vec::new();
    for note in fs::read_dir(&ground.jobs).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if note.extension().is_none_or(|end| end != "json") {
            let _ = fs::remove_file(note);
            continue;
        }
        let Some(mut job) = Job::read(&note) else { continue };
        unused(ground, &job.id);
        match end(&mut job) {
            Ok(Some(what)) => found.push(what),
            Ok(None) => {}
            // It stays on the list and is tried again at the next start.
            Err(reason) => eprintln!("Work on a locked folder could not be ended: {reason}"),
        }
    }
    found
}

fn end(job: &mut Job) -> Answer<Option<Found>> {
    if job.work.symlink_metadata().is_err() {
        job.clean()?;
        return Ok(None);
    }
    let new = job.new_one();
    if !job.is_ours() {
        // The note is the first thing in it and the last to go, so there is nothing else.
        let _ = fs::remove_dir(&new);
        let _ = fs::remove_file(job.work.join("job.new"));
        let _ = fs::remove_file(job.work.join(NOTE));
        fs::remove_dir(&job.work).map_err(why)?;
        job.clean()?;
        return Ok(Some(Found::AsBefore(job.folder.clone())));
    }
    if job.over {
        job.clean()?;
        return Ok(None);
    }
    if job.is_untouched() {
        job.clean()?;
        return Ok(Some(Found::AsBefore(job.folder.clone())));
    }
    if job.is_swapped() {
        if job.kind == Kind::Lock {
            let _ = set_mode(&job.folder, 0o500);
        }
        // Deleting could have begun already. Then files are missing, but none has changed.
        if nothing_is_newer(job, &new) {
            job.clean()?;
            return Ok(Some(Found::Finished(job.folder.clone())));
        }
    }
    if new.symlink_metadata().is_err() {
        job.clean()?;
        return Ok(None);
    }
    // Not sure, so nothing is deleted. What was hidden gets a name that can be seen.
    let parent = job.folder.parent().ok_or("This folder no longer exists")?;
    let name = job.folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let kept = free(parent, &format!("{name} (before)"));
    let mode = new_mode(&new);
    set_mode(&new, mode)?;
    crate::carry::move_new(&new, &kept).map_err(why)?;
    if is_locked(&kept) {
        set_mode(&kept, 0o500)?;
    }
    job.clean()?;
    Ok(Some(Found::Both(job.folder.clone(), kept)))
}

/// Whether no file was written after the copy of it was compared. The stamp was put into the note
/// then, so its date is the moment.
fn nothing_is_newer(job: &Job, old: &Path) -> bool {
    let Ok(moment) = job.note.metadata().map(|about| (about.mtime(), about.mtime_nsec())) else { return false };
    let mut is_old = true;
    let looked = twin::each_file(old, &mut |about| is_old &= (about.mtime(), about.mtime_nsec()) <= moment);
    looked.is_ok() && is_old
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::cipher::tests::is_missing;
    use crate::vault::twin::tests::{fill_with_oddities, folder, quiet};
    use std::sync::atomic::{AtomicBool, Ordering};

    const PASSWORD: &str = "correct horse سرّ";
    const RECOVERY: &str = "bcdefbcdefbcdefbcdefbcdefbcdefbcdefbcdef";
    const KEYS: Keys = Keys { password: PASSWORD, recovery: RECOVERY };
    static GO_ON: AtomicBool = AtomicBool::new(false);

    struct Trial {
        top: PathBuf,
        ground: Ground,
        folder: PathBuf,
        /// The same files somewhere else, to compare with.
        same: PathBuf,
    }

    impl Trial {
        fn new(name: &str) -> Self {
            let top = folder(name);
            let ground = Ground { jobs: top.join("jobs"), views: top.join("views") };
            let (folder, same) = (top.join("files/My $HOME %h \"Secret\""), top.join("same"));
            fs::create_dir_all(&folder).unwrap();
            fs::create_dir_all(&same).unwrap();
            fill_with_oddities(&folder);
            twin::copy(&folder, &same, &quiet()).unwrap();
            Trial { top, ground, folder, same }
        }

        fn lock(&self) -> Result<(), Fail> {
            lock(&self.ground, &self.folder, &KEYS, &GO_ON, &|_| {})
        }

        fn free(&self) -> Result<(), Fail> {
            free_again(&self.ground, &self.folder, PASSWORD, false, &GO_ON, &|_| {})
        }

        fn is_plain(&self) {
            assert!(!is_locked(&self.folder));
            twin::compare(&self.same, &self.folder, &quiet()).unwrap();
        }

        /// It is locked, and both keys show every file as it was.
        fn is_encrypted(&self) {
            assert!(is_locked(&self.folder));
            assert_eq!(self.folder.metadata().unwrap().mode() & 0o777, 0o500);
            let names: Vec<_> = fs::read_dir(&self.folder).unwrap().map(|entry| entry.unwrap().file_name()).collect();
            assert_eq!(names, [HIDDEN]);
            let parts = parts(&self.folder);
            for (config, key) in [(&parts.config, PASSWORD), (&parts.recovery, RECOVERY)] {
                let place = self.top.join("look");
                fs::create_dir_all(&place).unwrap();
                let view = cipher::mount(&parts.files, config, &place, key, How { read_only: true, minutes: None }).unwrap();
                let same = twin::compare(&self.same, &place, &quiet());
                view.close().unwrap();
                same.unwrap();
            }
        }

        /// Nothing hidden is left next to the folder, and no note.
        fn is_tidy(&self) {
            let left = |folder: PathBuf| fs::read_dir(folder).into_iter().flatten().flatten().count();
            assert_eq!((left(self.top.join("files")), left(self.ground.jobs.clone()), left(self.ground.views.clone())), (1, 0, 0));
        }

        fn end(self) {
            twin::remove(&self.top).unwrap();
        }
    }

    fn with_a_crash<T>(at: &'static str, work: impl FnOnce() -> T) -> T {
        POWER_FAILS.with(|point| point.set(at));
        let result = work();
        POWER_FAILS.with(|point| point.set(""));
        result
    }

    #[test]
    fn a_folder_is_locked_and_comes_back_exactly() {
        if is_missing() {
            return;
        }
        let trial = Trial::new("whole");
        let last = std::cell::Cell::new(0.0);
        let tell = |part: f64| {
            assert!((last.get()..=1.0).contains(&part));
            last.set(part);
        };
        lock(&trial.ground, &trial.folder, &KEYS, &GO_ON, &tell).unwrap();
        assert!(last.get() > 0.9, "{}", last.get());
        trial.is_encrypted();
        trial.is_tidy();
        // Nothing readable is in the encrypted files, no names and no words.
        let words = [&b"a plan"[..], b"plan.txt", b"deeper", PASSWORD.as_bytes(), RECOVERY.as_bytes()];
        let mut seen = Vec::new();
        let mut folders = vec![trial.folder.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                seen.extend(entry.file_name().as_bytes().iter().copied());
                if entry.file_type().unwrap().is_dir() { folders.push(entry.path()) } else { seen.extend(fs::read(entry.path()).unwrap_or_default()) }
            }
        }
        assert!(words.iter().all(|word| !seen.windows(word.len()).any(|part| part == *word)));

        assert_eq!(free_again(&trial.ground, &trial.folder, "wrong", false, &GO_ON, &|_| {}), Err(Fail::Password));
        trial.is_encrypted();
        trial.is_tidy();
        trial.free().unwrap();
        trial.is_plain();
        trial.is_tidy();
        // The recovery key takes the lock away too.
        trial.lock().unwrap();
        free_again(&trial.ground, &trial.folder, RECOVERY, true, &GO_ON, &|_| {}).unwrap();
        trial.is_plain();
        trial.end();
    }

    #[test]
    fn no_file_is_lost_whenever_the_power_fails() {
        if is_missing() {
            return;
        }
        let trial = Trial::new("crash");
        for at in ["made", "copied", "compared", "before"] {
            assert!(no_power(&with_a_crash(at, || trial.lock())), "{at}");
            trial.is_plain();
            assert_eq!(resume(&trial.ground), [Found::AsBefore(trial.folder.clone())], "{at}");
            trial.is_plain();
            trial.is_tidy();
        }
        for at in ["swapped", "sure"] {
            assert!(no_power(&with_a_crash(at, || trial.lock())), "{at}");
            trial.is_encrypted();
            assert_eq!(resume(&trial.ground), [Found::Finished(trial.folder.clone())], "{at}");
            trial.is_encrypted();
            trial.is_tidy();
            trial.free().unwrap();
            trial.is_plain();
        }
        trial.lock().unwrap();
        for at in ["copied", "compared", "before"] {
            assert!(no_power(&with_a_crash(at, || trial.free())), "{at}");
            trial.is_encrypted();
            assert_eq!(resume(&trial.ground), [Found::AsBefore(trial.folder.clone())], "{at}");
            trial.is_encrypted();
            trial.is_tidy();
        }
        assert!(no_power(&with_a_crash("swapped", || trial.free())));
        trial.is_plain();
        assert_eq!(resume(&trial.ground), [Found::Finished(trial.folder.clone())]);
        trial.is_plain();
        trial.is_tidy();
        assert_eq!(resume(&trial.ground), [], "there is nothing left to do");
        trial.end();
    }

    #[test]
    fn deleting_goes_on_after_a_crash() {
        if is_missing() {
            return;
        }
        let trial = Trial::new("half-deleted");
        assert!(no_power(&with_a_crash("sure", || trial.lock())));
        let work = fs::read_dir(trial.top.join("files")).unwrap().flatten().find(|entry| entry.file_name() != *trial.folder.file_name().unwrap());
        let work = work.unwrap().path();
        fs::remove_file(work.join("new/plan.txt")).unwrap();
        assert_eq!(resume(&trial.ground), [Found::Finished(trial.folder.clone())]);
        trial.is_encrypted();
        trial.is_tidy();
        trial.end();
    }

    #[test]
    fn what_was_written_in_the_last_moment_is_kept() {
        if is_missing() {
            return;
        }
        let trial = Trial::new("late");
        assert!(no_power(&with_a_crash("swapped", || trial.lock())));
        let work = fs::read_dir(trial.top.join("files")).unwrap().flatten().find(|entry| entry.file_name() != *trial.folder.file_name().unwrap());
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(work.unwrap().path().join("new/late.txt"), "late").unwrap();
        let kept = trial.folder.with_file_name("My $HOME %h \"Secret\" (before)");
        assert_eq!(resume(&trial.ground), [Found::Both(trial.folder.clone(), kept.clone())]);
        assert_eq!(fs::read_to_string(kept.join("late.txt")).unwrap(), "late");
        trial.is_encrypted();
        trial.end();
    }

    #[test]
    fn a_folder_that_changes_meanwhile_is_not_replaced() {
        if is_missing() {
            return;
        }
        let trial = Trial::new("busy");
        let is_first = AtomicBool::new(true);
        let write = |part: f64| {
            if part > 0.6 && is_first.swap(false, Ordering::Relaxed) {
                fs::write(trial.folder.join("new.txt"), "new").unwrap();
            }
        };
        let Err(Fail::Other(reason)) = lock(&trial.ground, &trial.folder, &KEYS, &GO_ON, &write) else { panic!("it was replaced") };
        assert!(reason.contains("changed") || reason.contains("not the same"), "{reason}");
        assert_eq!(fs::read_to_string(trial.folder.join("new.txt")).unwrap(), "new");
        trial.is_tidy();
        fs::remove_file(trial.folder.join("new.txt")).unwrap();

        let stop = AtomicBool::new(false);
        let result = lock(&trial.ground, &trial.folder, &KEYS, &stop, &|part| stop.store(part > 0.3, Ordering::Relaxed));
        assert_eq!(result, Err(Fail::Other(twin::STOPPED.into())));
        trial.is_tidy();

        let mut child = std::process::Command::new("sleep").arg("30").current_dir(trial.folder.join("deep")).spawn().unwrap();
        let result = trial.lock();
        let _ = child.kill();
        let _ = child.wait();
        assert!(matches!(result, Err(Fail::Other(reason)) if reason.starts_with("sleep still uses")));
        trial.is_tidy();
        trial.end();
    }

    #[test]
    fn a_note_from_somebody_else_deletes_nothing() {
        let top = folder("notes");
        let ground = Ground { jobs: top.join("jobs"), views: top.join("views") };
        fs::create_dir_all(top.join("Documents")).unwrap();
        fs::create_dir_all(top.join(".universal-os-lock-7/new")).unwrap();
        fs::write(top.join("Documents/a"), "a").unwrap();
        fs::write(top.join(".universal-os-lock-7/new/b"), "b").unwrap();
        fs::create_dir_all(&ground.jobs).unwrap();
        let note = |work: &str, id: &str| {
            let note = json!({ "id": id, "kind": "lock", "folder": top.join("x"), "work": top.join(work), "stamp": null });
            fs::write(ground.jobs.join("1.json"), note.to_string()).unwrap();
        };
        note("Documents", "1");
        assert_eq!(resume(&ground), []);
        // It has the right name, but we did not make it.
        note(".universal-os-lock-7", "7");
        assert_eq!(resume(&ground), []);
        fs::write(ground.jobs.join("2.json"), "{").unwrap();
        assert_eq!(resume(&ground), []);
        assert!(top.join("Documents/a").exists() && top.join(".universal-os-lock-7/new/b").exists());
        twin::remove(&top).unwrap();
    }

    #[test]
    fn files_beside_the_encrypted_ones_come_along() {
        if is_missing() {
            return;
        }
        let trial = Trial::new("beside");
        trial.lock().unwrap();
        set_mode(&trial.folder, 0o700).unwrap();
        fs::write(trial.folder.join("written later.txt"), "new work").unwrap();
        fs::write(trial.folder.join("plan.txt"), "another plan").unwrap();
        fs::create_dir_all(trial.folder.join("deep/other")).unwrap();
        fs::write(trial.folder.join("deep/other/x"), "x").unwrap();
        trial.free().unwrap();
        let read = |path: &str| fs::read_to_string(trial.folder.join(path)).unwrap();
        assert_eq!((read("written later.txt"), read("plan.txt"), read("deep 2/other/x")), ("new work".into(), "a plan".into(), "x".into()));
        assert_eq!(read("plan 2.txt"), "another plan");
        trial.is_tidy();
        trial.end();
    }
}
