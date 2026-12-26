//! Carries files and folders to a disk with another format. Owners, links, tags and some names
//! do not exist on every one, and a disk can be full or be pulled out at any moment. So nothing
//! is ever replaced, half a copy is removed again, and an original is only deleted for a copy
//! that is there.

use crate::files::why;
use crate::run::Answer;
use crate::pictures;
use crate::tags::apart;
use std::ffi::CString;
use std::fs::{self, File, FileTimes};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Component, Path};

/// What a copy answers with when the user ended it.
pub const STOPPED: &str = "Stopped";

/// How something is copied.
pub struct Way<'a> {
    /// Hears how many bytes went over. When it answers with false, the work ends.
    pub passed: &'a dyn Fn(u64) -> bool,
    /// The copy stays among the files of the user, so links may point anywhere, and all rights
    /// and notes are kept.
    pub stays: bool,
}

/// Deeper than people make folders. A damaged disk can hold a folder that contains itself.
const DEEPEST: usize = 64;
/// FAT32 has no room for the size of a larger file.
const LARGEST_ON_FAT: u64 = u32::MAX as u64;

fn c_path(path: &Path) -> CString {
    CString::new(path.as_os_str().as_bytes()).unwrap_or_default()
}

/// Gives an item a new name or folder on the same disk, without ever replacing what is there.
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    give_name(from, to).inspect(|()| {
        apart::moved(from, to);
        pictures::moved(from, to);
    })
}

fn give_name(from: &Path, to: &Path) -> io::Result<()> {
    let (old, new) = (c_path(from), c_path(to));
    let done = unsafe { libc::renameat2(libc::AT_FDCWD, old.as_ptr(), libc::AT_FDCWD, new.as_ptr(), libc::RENAME_NOREPLACE) };
    if done == 0 {
        return Ok(());
    }
    match io::Error::last_os_error() {
        // Not every kind of disk can promise that.
        error if matches!(error.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP)) => move_reserved(from, to),
        error => Err(error),
    }
}

/// Takes the new name first, which fails when there is something. What the move replaces after
/// that is only our own empty item.
fn move_reserved(from: &Path, to: &Path) -> io::Result<()> {
    // Some servers neither replace an empty item nor forget it at once. Nobody else works there
    // under the same name in this moment, or only with very bad luck.
    if crate::servers::is_far(to) {
        return match to.symlink_metadata() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => fs::rename(from, to),
            Err(error) => Err(error),
            Ok(_) => Err(io::Error::from_raw_os_error(libc::EEXIST)),
        };
    }
    let is_folder = from.symlink_metadata()?.is_dir();
    if is_folder {
        fs::create_dir(to)?;
    } else {
        File::create_new(to)?;
    }
    fs::rename(from, to).inspect_err(|_| {
        let _ = if is_folder { fs::remove_dir(to) } else { fs::remove_file(to) };
    })
}

/// The reason, with the name of the item inside a folder that it is about.
fn about(path: &Path, reason: impl Into<String>) -> String {
    format!("“{}”: {}", path.file_name().unwrap_or_default().to_string_lossy(), reason.into())
}

/// Why something could not be made on the other disk.
pub fn not_made(path: &Path, error: io::Error) -> String {
    let odd_name = matches!(error.raw_os_error(), Some(libc::EINVAL | libc::ENAMETOOLONG | libc::EILSEQ));
    about(path, if odd_name { "The disk cannot hold an item with this name".into() } else { why(error) })
}

fn is_fat(folder: &Path) -> bool {
    let mut about = unsafe { std::mem::zeroed::<libc::statfs>() };
    unsafe { libc::statfs(c_path(folder).as_ptr(), &mut about) == 0 && about.f_type == libc::MSDOS_SUPER_MAGIC }
}

/// Whether a link `depth` folders below the copied item stays inside of it.
fn stays_inside(target: &Path, depth: usize) -> bool {
    let mut level = depth as isize - 1;
    for part in target.components() {
        match part {
            Component::Normal(_) => level += 1,
            Component::CurDir => {}
            Component::ParentDir => level -= 1,
            _ => return false,
        }
        if level < 0 {
            return false;
        }
    }
    true
}

/// Copies an item under a name that is not taken yet. When this fails, nothing of it stays.
pub fn copy_new(from: &Path, to: &Path) -> Answer<()> {
    copy_by(from, to, &Way { passed: &|_| true, stays: false })
}

pub fn copy_by(from: &Path, to: &Path, way: &Way) -> Answer<()> {
    if to.starts_with(from) {
        return Err("A folder cannot be placed in itself".into());
    }
    let fat = to.parent().is_some_and(is_fat);
    copy(from, to, 0, fat, way)
}

fn copy(from: &Path, to: &Path, depth: usize, fat: bool, way: &Way) -> Answer<()> {
    let old = from.symlink_metadata().map_err(|error| about(from, why(error)))?;
    let kind = old.file_type();
    let deepest = if way.stays { 1000 } else { DEEPEST };
    if depth > deepest {
        return Err(about(from, "There are too many nested folders"));
    }
    if kind.is_dir() {
        fs::create_dir(to).map_err(|error| not_made(from, error))?;
        return fill(from, to, &old, depth, fat, way).inspect_err(|_| drop(fs::remove_dir_all(to)));
    }
    if kind.is_file() {
        if fat && old.len() > LARGEST_ON_FAT {
            return Err(about(from, why(ErrorKind::FileTooLarge.into())));
        }
        let source = File::open(from).map_err(|error| about(from, why(error)))?;
        let target = File::create_new(to).map_err(|error| not_made(from, error))?;
        pour(from, &source, &target, &old, way).inspect_err(|_| drop(fs::remove_file(to)))?;
        dress(from, &target, &old, way);
        return Ok(());
    }
    if kind.is_symlink() {
        // Another place on this computer is another file there, or one that nobody should reach.
        let target = fs::read_link(from).map_err(|error| about(from, why(error)))?;
        if way.stays {
            return std::os::unix::fs::symlink(target, to).map_err(|error| not_made(from, error));
        }
        if depth == 0 || !stays_inside(&target, depth) {
            return Err(about(from, "This item is only a link to another place, so it cannot be copied to another disk"));
        }
        return std::os::unix::fs::symlink(target, to).map_err(|error| match error.raw_os_error() {
            Some(libc::EPERM | libc::EOPNOTSUPP | libc::ENOSYS) => {
                about(from, "This item is only a link to another one, and the disk does not support such items")
            }
            _ => not_made(from, error),
        });
    }
    if way.stays && (kind.is_fifo() || kind.is_socket()) {
        let made = unsafe { libc::mknod(c_path(to).as_ptr(), old.mode(), 0) };
        return if made == 0 { Ok(()) } else { Err(not_made(from, io::Error::last_os_error())) };
    }
    Err(about(from, "This is not a file and cannot be copied"))
}

/// So much can wait for a slow disk before we wait too. Else the end would seem near long before
/// it is.
const WAITING: u64 = 32 << 20;

/// Copies what is in a file.
fn pour(from: &Path, mut source: &File, mut target: &File, old: &fs::Metadata, way: &Way) -> Answer<()> {
    const FICLONE: u32 = 0x4004_9409;
    let failed = |error: io::Error| about(from, why(error));
    // Some disks, such as that of the system, let two files share what is in them. That takes no
    // time and no room.
    if unsafe { libc::ioctl(target.as_raw_fd(), FICLONE as _, source.as_raw_fd()) } == 0 {
        return if (way.passed)(old.len()) { Ok(()) } else { Err(STOPPED.into()) };
    }
    // The empty parts of a large file, such as the disk of a virtual computer, stay empty.
    let has_holes = old.blocks() * 512 < old.len();
    let mut part = vec![0u8; old.len().clamp(4096, 1 << 20) as usize];
    let (mut size, mut waiting) = (0, 0);
    loop {
        let read = match source.read(&mut part) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(failed(error)),
        };
        if has_holes && part[..read].iter().all(|byte| *byte == 0) {
            target.seek(SeekFrom::Current(read as i64)).map(drop).map_err(failed)?;
        } else {
            target.write_all(&part[..read]).map_err(failed)?;
        }
        size += read as u64;
        waiting += read as u64;
        if !way.stays && waiting >= WAITING {
            target.sync_data().map_err(failed)?;
            waiting = 0;
        }
        if !(way.passed)(read as u64) {
            return Err(STOPPED.into());
        }
    }
    if has_holes {
        target.set_len(size).map_err(failed)?;
    }
    // A damaged disk can end a file too early without calling it a mistake.
    if size < old.len() { Err(about(from, "It could not be read completely")) } else { Ok(()) }
}

fn fill(from: &Path, to: &Path, old: &fs::Metadata, depth: usize, fat: bool, way: &Way) -> Answer<()> {
    for entry in fs::read_dir(from).map_err(|error| about(from, why(error)))? {
        // An entry that cannot be read is a reason to stop. It must not just be missing.
        let name = entry.map_err(|error| about(from, why(error)))?.file_name();
        copy(&from.join(&name), &to.join(&name), depth + 1, fat, way)?;
    }
    if let Ok(folder) = File::open(to) {
        dress(from, &folder, old, way);
    }
    if !(way.passed)(0) {
        return Err(STOPPED.into());
    }
    Ok(())
}

/// Dates, rights and notes such as the tags, as far as the disk knows them. The content does not
/// depend on them.
fn dress(from: &Path, to: &File, old: &fs::Metadata, way: &Way) {
    // Files on a disk can belong to somebody else. The copy belongs to the user.
    let least = if old.is_dir() { 0o700 } else { 0o600 };
    let mode = old.permissions().mode();
    let mode = if way.stays { mode & 0o7777 } else { mode & 0o755 | least };
    if way.stays {
        crate::text::copy_notes(from, to);
    } else {
        crate::attributes::copy(from, to);
    }
    let _ = to.set_permissions(fs::Permissions::from_mode(mode));
    if let (Ok(read), Ok(changed)) = (old.accessed(), old.modified()) {
        let _ = to.set_times(FileTimes::new().set_accessed(read).set_modified(changed));
    }
}

/// Waits until everything has arrived on the disk itself.
pub fn settle(path: &Path) -> Answer<()> {
    apart::flush();
    let folder = File::open(path.parent().unwrap_or(path)).map_err(why)?;
    if unsafe { libc::syncfs(folder.as_raw_fd()) } != 0 {
        return Err(why(io::Error::last_os_error()));
    }
    // A server on the internet gets it a little later than this computer says so.
    crate::servers::settle(path)
}

/// Deletes an original for which there is a copy. What came into it in the meantime stays.
pub fn remove_copied(from: &Path, copy: &Path) -> io::Result<()> {
    remove_same(from, copy).inspect(|()| {
        apart::gone(from);
        pictures::moved(from, copy);
    })
}

/// Whether the copy still is one. It got the date of its original, as exactly as its disk can write
/// it. On a disk that takes no dates, and for a date that is newer, the content says it.
fn is_same_file(from: &Path, old: &fs::Metadata, copy: &Path, new: &fs::Metadata) -> io::Result<bool> {
    if old.len() != new.len() {
        return Ok(false);
    }
    let finest = match new.mtime_nsec() {
        0 => 2_000_000_000,
        part if part % 10_000_000 == 0 => 10_000_000,
        part if part % 100 == 0 => 100,
        _ => 1,
    };
    let time = |about: &fs::Metadata| i128::from(about.mtime()) * 1_000_000_000 + i128::from(about.mtime_nsec());
    if (0..finest).contains(&(time(old) - time(new))) {
        return Ok(true);
    }
    let (mut one, mut other) = (File::open(from)?, File::open(copy)?);
    let (mut first, mut second) = (vec![0; 1 << 18], vec![0; 1 << 18]);
    loop {
        let count = one.read(&mut first)?;
        if count == 0 {
            return Ok(true);
        }
        if other.read_exact(&mut second[..count]).is_err() || first[..count] != second[..count] {
            return Ok(false);
        }
    }
}

fn remove_same(from: &Path, copy: &Path) -> io::Result<()> {
    let (old, new) = (from.symlink_metadata()?, copy.symlink_metadata()?);
    if old.is_dir() && new.is_dir() {
        // A closed folder with a password may not be written, see vault/.
        if from.join(".locked/about.json").is_file() {
            fs::set_permissions(from, fs::Permissions::from_mode(0o700))?;
        }
        for entry in fs::read_dir(from)? {
            let name = entry?.file_name();
            remove_same(&from.join(&name), &copy.join(&name))?;
        }
        return fs::remove_dir(from);
    }
    if old.file_type() != new.file_type() || old.is_file() && !is_same_file(from, &old, copy, &new)? {
        return Err(io::Error::other("It was changed while it was being copied"));
    }
    fs::remove_file(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("uos-carry-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_reserved_name_replaces_nothing() {
        let top = folder("reserved");
        let at = |name: &str| top.join(name);
        fs::write(at("a"), "a").unwrap();
        fs::write(at("b"), "b").unwrap();
        fs::create_dir(at("full")).unwrap();
        fs::write(at("full/x"), "x").unwrap();
        fs::create_dir(at("empty")).unwrap();
        assert!(move_reserved(&at("a"), &at("b")).is_err() && move_reserved(&at("empty"), &at("full")).is_err());
        assert!(move_reserved(&at("full"), &at("empty")).is_err(), "an empty folder is there too");
        assert!(move_reserved(&at("full"), &at("full/in")).is_err() && !at("full/in").exists());
        assert_eq!(fs::read_to_string(at("b")).unwrap(), "b");
        move_reserved(&at("a"), &at("c")).unwrap();
        move_reserved(&at("full"), &at("new")).unwrap();
        assert_eq!(fs::read_to_string(at("c")).unwrap(), "a");
        assert_eq!(fs::read_to_string(at("new/x")).unwrap(), "x");
        assert!(!at("a").exists() && !at("full").exists());
        fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn half_a_copy_is_removed_and_the_original_stays() {
        let top = folder("half");
        fs::create_dir_all(top.join("old/deep")).unwrap();
        fs::write(top.join("old/deep/a.txt"), "a").unwrap();
        std::os::unix::fs::symlink("deep/a.txt", top.join("old/good")).unwrap();
        copy_new(&top.join("old"), &top.join("new")).unwrap();
        assert_eq!(fs::read_link(top.join("new/good")).unwrap(), Path::new("deep/a.txt"));
        assert!(copy_new(&top.join("old"), &top.join("new")).is_err(), "it is there already");
        assert_eq!(fs::read_to_string(top.join("new/deep/a.txt")).unwrap(), "a", "and it stays");

        std::os::unix::fs::symlink("/etc/passwd", top.join("old/z")).unwrap();
        assert!(copy_new(&top.join("old"), &top.join("other")).unwrap_err().starts_with("“z”: "));
        assert!(!top.join("other").exists() && top.join("old/deep/a.txt").exists());

        // What was added after the copy is not lost.
        fs::remove_file(top.join("old/z")).unwrap();
        fs::write(top.join("old/deep/late.txt"), "late").unwrap();
        assert!(remove_copied(&top.join("old"), &top.join("new")).is_err());
        assert!(top.join("old/deep/late.txt").exists());
        fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn links_may_not_leave_what_is_copied() {
        for (target, depth, good) in [
            ("a", 1, true), ("../a", 1, false), ("../a", 2, true), ("../../a", 2, false), ("b/../../a", 1, false),
            ("/etc/passwd", 3, false), ("./b/../a", 1, true),
        ] {
            assert_eq!(stays_inside(Path::new(target), depth), good, "{target} {depth}");
        }
    }

    #[test]
    fn an_original_of_the_same_size_that_changed_stays() {
        let top = folder("same-size");
        fs::write(top.join("old"), "balance 100").unwrap();
        copy_new(&top.join("old"), &top.join("new")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        fs::write(top.join("old"), "balance 999").unwrap();
        let gone = remove_copied(&top.join("old"), &top.join("new"));
        assert!(gone.is_err() && fs::read_to_string(top.join("old")).unwrap() == "balance 999");
        // Another date alone is no other content, such as on a disk that takes no dates.
        fs::write(top.join("new"), "balance 999").unwrap();
        File::options().write(true).open(top.join("new")).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
        remove_copied(&top.join("old"), &top.join("new")).unwrap();
        assert!(!top.join("old").exists());
        fs::remove_dir_all(top).unwrap();
    }
}
