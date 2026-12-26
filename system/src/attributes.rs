//! Short notes that lie at a file itself and move along with it: its tags, its icon, a comment and
//! where it came from. Linux calls them extended attributes. Not every disk has a place for them.

use crate::files::why;
use crate::run::Answer;
use crate::tags;
use std::ffi::CString;
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub const LOOK: &str = "user.universal-os.icon";
/// Other desktops read and write these three too.
pub const COMMENT: &str = "user.xdg.comment";
pub const FROM: &str = "user.xdg.origin.url";
pub const PAGE: &str = "user.xdg.referrer.url";
/// What a copy on another disk gets as well, besides the tags.
const COPIED: [&str; 4] = [LOOK, COMMENT, FROM, PAGE];

const LONGEST: usize = 4096;

fn c(text: &[u8]) -> CString {
    CString::new(text).unwrap_or_default()
}

/// Reads a note. A link has none itself, so it is followed.
pub fn read(path: &Path, name: &str) -> Option<String> {
    let (path, name) = (c(path.as_os_str().as_bytes()), c(name.as_bytes()));
    let mut value = vec![0u8; LONGEST];
    let size = unsafe { libc::getxattr(path.as_ptr(), name.as_ptr(), value.as_mut_ptr().cast(), value.len()) };
    value.truncate(usize::try_from(size).ok().filter(|size| *size > 0)?);
    String::from_utf8(value).ok()
}

/// Whether the disk of an item knows such notes at all.
pub fn has_place(path: &Path) -> bool {
    let (path, name) = (c(path.as_os_str().as_bytes()), c(LOOK.as_bytes()));
    let size = unsafe { libc::getxattr(path.as_ptr(), name.as_ptr(), std::ptr::null_mut(), 0) };
    size >= 0 || io::Error::last_os_error().raw_os_error() != Some(libc::EOPNOTSUPP)
}

/// Writes a note, or takes it away when `text` is empty.
pub fn write(path: &Path, name: &str, text: &str) -> Answer<()> {
    if text.len() > LONGEST {
        return Err("This text is too long".into());
    }
    let (path, name) = (c(path.as_os_str().as_bytes()), c(name.as_bytes()));
    let done = unsafe {
        if text.is_empty() {
            libc::removexattr(path.as_ptr(), name.as_ptr())
        } else {
            libc::setxattr(path.as_ptr(), name.as_ptr(), text.as_ptr().cast(), text.len(), 0)
        }
    };
    if done == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        // Taking away a note that is not there.
        Some(libc::ENODATA) => Ok(()),
        Some(libc::EOPNOTSUPP) => Err("The format of this disk has no place for this".into()),
        _ => Err(why(error)),
    }
}

/// Gives a copy the notes of its original, as far as its disk takes them.
pub fn copy(from: &Path, to: &File) {
    tags::copy(from, to);
    for name in COPIED {
        if let Some(text) = read(from, name) {
            unsafe { libc::fsetxattr(to.as_raw_fd(), c(name.as_bytes()).as_ptr(), text.as_ptr().cast(), text.len(), 0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_note_stays_with_its_file() {
        let folder = std::env::temp_dir().join(format!("uos-notes-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (one, two) = (folder.join("one"), folder.join("two"));
        fs::write(&one, "x").unwrap();
        // The disk of the test may have no place for notes.
        if write(&one, COMMENT, "Für Ömer").is_ok() {
            assert_eq!(read(&one, COMMENT).as_deref(), Some("Für Ömer"));
            write(&one, "user.something", "private").unwrap();
            copy(&one, &File::create(&two).unwrap());
            assert_eq!(read(&two, COMMENT).as_deref(), Some("Für Ömer"));
            assert_eq!(read(&two, "user.something"), None);
            fs::rename(&one, folder.join("three")).unwrap();
            assert!(read(&folder.join("three"), COMMENT).is_some());
            write(&two, COMMENT, "").unwrap();
            write(&two, COMMENT, "").unwrap();
            assert_eq!(read(&two, COMMENT), None);
            assert!(write(&two, COMMENT, &"x".repeat(5000)).is_err());
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
