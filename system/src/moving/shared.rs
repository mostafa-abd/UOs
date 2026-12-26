//! The same file of Windows can belong to a program and lie in a folder that the person keeps. It is
//! needed at both places, but it does not have to take the room twice: the disk of the system lets two
//! files share what is in them. They stay two files. When one of them changes, the other one does not.

use super::kept;
use super::package::{open_plain, sum_of, windows_parts, Package, Sums};
use super::place::STOPPED;
use crate::files::why;
use crate::long_name;
use crate::run::Answer;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Something of Windows that has a place in the home folder already.
struct Here {
    drive: char,
    /// Its path in Windows, in small letters.
    from: Vec<String>,
    place: PathBuf,
    /// What its checksums begin with in the list.
    listed: Option<PathBuf>,
}

/// Where the copies are that somebody else has put into the home folder.
#[derive(Default)]
pub struct Copies {
    home: PathBuf,
    all: Vec<Here>,
    sums: Sums,
}

/// A copy, and its checksum if somebody wrote it down.
struct Copy<'a> {
    file: File,
    about: Metadata,
    sum: Option<&'a String>,
}

impl Copies {
    pub fn new(home: &Path, sums: Sums) -> Self {
        Copies { home: home.to_owned(), all: Vec::new(), sums }
    }

    pub fn add(&mut self, from: &str, place: PathBuf, listed: Option<PathBuf>) {
        if let Some((drive, parts)) = windows_parts(from) {
            self.all.push(Here { drive, from: parts.iter().map(|part| part.to_lowercase()).collect(), place, listed });
        }
    }

    /// The files that the person kept.
    pub fn kept(package: &Package, home: &Path, folder: &Path) -> Self {
        let mut copies = Copies::new(home, kept::listed(folder));
        for kept in package.files.iter().filter(|kept| kept.keep) {
            if let Some(to) = kept.to.as_ref().map(|to| long_name::fit_path(to)) {
                copies.add(&kept.from, home.join(&to), Some(to));
            }
        }
        copies
    }

    /// The copies that can be the same as this file. Only what is cheap to know is compared here.
    fn like<'a>(&'a self, windows: &str, about: &'a Metadata, wanted: Option<&'a str>) -> impl Iterator<Item = Copy<'a>> + 'a {
        let (drive, parts) = windows_parts(windows).unwrap_or(('?', Vec::new()));
        let small: Vec<String> = parts.iter().map(|part| part.to_lowercase()).collect();
        self.all.iter().filter_map(move |here| {
            if here.drive != drive || !small.starts_with(&here.from) || about.len() == 0 {
                return None;
            }
            let rest: PathBuf = parts[here.from.len()..].iter().collect();
            let sum = here.listed.as_ref().and_then(|listed| self.sums.get(&join(listed, &rest)).or_else(|| self.sums.get(&join(listed, &long_name::fit_path(&rest)))));
            let place = join(&here.place, &long_name::fit_path(&rest));
            // A link on the way could lead anywhere.
            if place.ancestors().skip(1).take_while(|folder| *folder != self.home).any(|folder| !folder.symlink_metadata().is_ok_and(|about| about.is_dir())) {
                return None;
            }
            let file = open_plain(&place).ok()?;
            let copy = file.metadata().ok()?;
            let is_like = copy.len() == about.len() && match (sum, wanted) {
                (Some(sum), Some(wanted)) => sum == wanted,
                _ => is_same_time(&copy, about),
            };
            is_like.then_some(Copy { file, about: copy, sum })
        })
    }

    /// Whether this file will most likely take no room of its own below `to`.
    pub fn is_free(&self, windows: &str, about: &Metadata, wanted: Option<&str>, to: &Path) -> bool {
        can_share(to) && self.like(windows, about, wanted).next().is_some()
    }

    /// Makes `new` share what is in another copy of the file `from`, and reads it again. Gives its
    /// checksum, or nothing when it has to be copied as usual.
    pub fn share(&self, windows: &str, from: &Path, new: &Path, wanted: Option<&str>, on_bytes: &mut dyn FnMut(u64) -> bool) -> Answer<Option<String>> {
        let mut source = open_plain(from).map_err(why)?;
        let about = source.metadata().map_err(why)?;
        for copy in self.like(windows, &about, wanted) {
            let _ = fs::remove_file(new);
            let Some(target) = clone(&copy.file, new) else { break };
            let done = same(&mut source, new, &copy, wanted, on_bytes);
            if let Ok(Some(_)) = done {
                if let Ok(time) = about.modified() {
                    let _ = target.set_modified(time);
                }
                target.sync_all().map_err(why)?;
                return done;
            }
            drop(target);
            let _ = fs::remove_file(new);
            // The original was read for nothing, and is read once more by whoever copies it.
            done?;
            break;
        }
        Ok(None)
    }
}

/// `join` with an empty path would add a "/" at the end.
fn join(base: &Path, rest: &Path) -> PathBuf {
    base.components().chain(rest.components()).collect()
}

/// Some disks for a package only know every second one.
fn is_same_time(one: &Metadata, other: &Metadata) -> bool {
    let (Ok(one), Ok(other)) = (one.modified(), other.modified()) else { return false };
    one.duration_since(other).unwrap_or_else(|error| error.duration()) <= Duration::from_secs(2)
}

/// The original decides, not the other copy: somebody can have changed that one.
fn same(source: &mut File, new: &Path, copy: &Copy, wanted: Option<&str>, on_bytes: &mut dyn FnMut(u64) -> bool) -> Answer<Option<String>> {
    struct Told<'a>(&'a mut File, &'a mut dyn FnMut(u64) -> bool);
    impl Read for Told<'_> {
        fn read(&mut self, room: &mut [u8]) -> std::io::Result<usize> {
            let size = self.0.read(room)?;
            if (self.1)(size as u64) { Ok(size) } else { Err(std::io::Error::other(STOPPED)) }
        }
    }
    let sum = match wanted {
        Some(sum) => {
            if !on_bytes(copy.about.len()) {
                return Err(STOPPED.into());
            }
            sum.to_owned()
        }
        None => sum_of(Told(source, on_bytes), |_| ()).map_err(why)?,
    };
    let is_right = copy.sum.is_none_or(|known| *known == sum) && open_plain(new).and_then(|file| sum_of(file, |_| ())).is_ok_and(|now| now == sum);
    Ok(is_right.then_some(sum))
}

/// A new file that shares all that is in this one, if the disk can do that.
fn clone(from: &File, new: &Path) -> Option<File> {
    const FICLONE: u32 = 0x4004_9409;
    let target = OpenOptions::new().write(true).create_new(true).mode(0o600).open(new).ok()?;
    if unsafe { libc::ioctl(target.as_raw_fd(), FICLONE as _, from.as_raw_fd()) } == 0 {
        return Some(target);
    }
    let _ = fs::remove_file(new);
    None
}

/// Whether files on the disk of this place can share what is in them.
fn can_share(place: &Path) -> bool {
    const BTRFS: i64 = 0x9123_683E;
    let Some(name) = place.ancestors().find(|place| place.exists()).and_then(|place| std::ffi::CString::new(place.as_os_str().as_encoded_bytes()).ok()) else { return false };
    let mut about: libc::statfs = unsafe { std::mem::zeroed() };
    unsafe { libc::statfs(name.as_ptr(), &mut about) == 0 && about.f_type as i64 == BTRFS }
}

#[cfg(test)]
mod tests {
    use super::super::package::tests::Made;
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_true_copy_is_shared() {
        let made = Made::new("copies", &json!({ "version": 1 }), &[]);
        let (home, old) = (made.home(), made.0.join("old"));
        fs::create_dir_all(home.join("Kept/In")).unwrap();
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("a.db"), "one").unwrap();
        fs::copy(old.join("a.db"), home.join("Kept/In/a.db")).unwrap();
        let about = old.join("a.db").metadata().unwrap();
        let sum = sum_of(&b"one"[..], |_| ()).unwrap();
        let count = |copies: &Copies, from: &str, wanted: Option<&str>| copies.like(from, &about, wanted).count();
        let mut copies = Copies::new(&home, [(PathBuf::from("Kept/In/a.db"), sum.clone())].into());
        copies.add("C:\\Users\\Sam\\AppData", home.join("Kept"), Some("Kept".into()));
        assert_eq!(count(&copies, "c:\\users\\sam\\appdata\\In\\a.db", Some(&sum)), 1);
        assert_eq!(count(&copies, "C:\\Users\\Sam\\AppData\\In\\a.db", None), 1);
        for (from, wanted) in [("D:\\Users\\Sam\\AppData\\In\\a.db", None), ("C:\\Users\\Sam\\AppData 2\\In\\a.db", None), ("C:\\Users\\Sam\\AppData\\In\\b.db", None), ("C:\\Users\\Sam\\AppData\\In\\a.db", Some("00"))] {
            assert_eq!(count(&copies, from, wanted), 0, "{from}");
        }
        // This disk may not be able to share anything. Then nothing is left behind.
        let new = home.join("new");
        let shared = copies.share("C:\\Users\\Sam\\AppData\\In\\a.db", &old.join("a.db"), &new, None, &mut |_| true).unwrap();
        assert_eq!((shared.is_some(), new.exists()), (can_share(&home), can_share(&home)));
        // Somebody has changed the copy, or put a link in the way.
        fs::write(home.join("Kept/In/a.db"), "other").unwrap();
        assert_eq!(count(&copies, "C:\\Users\\Sam\\AppData\\In\\a.db", Some(&sum)), 0);
        fs::rename(home.join("Kept/In"), home.join("away")).unwrap();
        fs::copy(old.join("a.db"), home.join("away/a.db")).unwrap();
        std::os::unix::fs::symlink(home.join("away"), home.join("Kept/In")).unwrap();
        assert_eq!(count(&copies, "C:\\Users\\Sam\\AppData\\In\\a.db", Some(&sum)), 0);
    }
}
