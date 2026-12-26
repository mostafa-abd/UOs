//! Puts files in place. A copy is made beside the place first and read again, and only a copy that is
//! right takes the name. What was there is set aside, never overwritten. All of it can be done once
//! more after a power cut: what is there already and right is not copied again.

use super::package::{files_at, open_plain, safe, sum_of, walk, Sums};
use crate::files::why;
use crate::run::Answer;
use crate::safe::settle;
use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub const STOPPED: &str = "Stopped";
pub const FULL: &str = "There is not enough free space";
/// This much stays free, or the system itself could not work any more.
pub const RESERVE: u64 = 2_000_000_000;

pub fn room(folder: &Path) -> u64 {
    // The disk of whoever starts the tests says nothing about this code.
    #[cfg(test)]
    if let Some(room) = tests::ROOM.get() {
        return room;
    }
    let mut place = folder;
    while !place.exists() {
        let Some(parent) = place.parent() else { return 0 };
        place = parent;
    }
    let Ok(name) = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(place.as_os_str())) else { return 0 };
    let mut about: libc::statvfs = unsafe { std::mem::zeroed() };
    let is_known = unsafe { libc::statvfs(name.as_ptr(), &mut about) } == 0;
    if is_known { about.f_bavail as u64 * about.f_frsize as u64 } else { 0 }
}

fn beside(path: &Path, before: &str, after: &str) -> PathBuf {
    let mut name = OsString::from(before);
    name.push(path.file_name().unwrap_or_default());
    name.push(after);
    path.with_file_name(name)
}

fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// What the system itself keeps in the home folder. No package may change it.
const OWN: [&str; 2] = [".config/universal-os", ".local/share/universal-os"];

/// A place below the home folder. A link on the way could lead somewhere else, so there may be none.
pub fn below(home: &Path, relative: &Path) -> Answer<PathBuf> {
    let relative = relative.to_str().and_then(safe).ok_or("This place cannot be used")?;
    if OWN.iter().any(|own| relative.starts_with(own) || Path::new(own).starts_with(&relative)) {
        return Err("This place cannot be used".into());
    }
    let mut place = home.to_owned();
    let mut parts = relative.components().peekable();
    while let Some(part) = parts.next() {
        place.push(part);
        if parts.peek().is_some() && place.symlink_metadata().is_ok_and(|about| !about.is_dir()) {
            return Err(format!("This is not a folder, so nothing can be put into it: {}", place.display()));
        }
    }
    Ok(place)
}

pub fn make_folder(folder: &Path) -> Answer<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(why)
}

fn sum_at(path: &Path) -> Option<String> {
    sum_of(open_plain(path).ok()?, |_| ()).ok()
}

/// Moves what is there to a name of its own beside it.
pub fn set_aside(place: &Path) -> Answer<Option<PathBuf>> {
    if !exists(place) {
        return Ok(None);
    }
    let names = std::iter::once(".before-move".to_owned()).chain((2..).map(|count| format!(".before-move-{count}")));
    let aside = names.map(|end| beside(place, "", &end)).find(|name| !exists(name)).ok_or("No unused name was found")?;
    fs::rename(place, &aside).map_err(why)?;
    settle(place.parent().unwrap_or(place));
    Ok(Some(aside))
}

/// Copies one file to a new name, and reads the copy again. `wanted` is its checksum, if it is known.
fn copy(from: &Path, to: &Path, wanted: Option<&str>, on_bytes: &mut dyn FnMut(u64) -> bool) -> Answer<String> {
    struct Both<'a>(File, File, Option<std::io::Error>, &'a mut dyn FnMut(u64) -> bool);
    impl Read for Both<'_> {
        fn read(&mut self, room: &mut [u8]) -> std::io::Result<usize> {
            let size = self.0.read(room)?;
            if let Err(error) = self.1.write_all(&room[..size]) {
                self.2 = Some(std::io::Error::from(error.kind()));
                return Err(error);
            }
            if self.3(size as u64) { Ok(size) } else { Err(std::io::Error::other(STOPPED)) }
        }
    }
    let source = open_plain(from).map_err(why)?;
    let about = source.metadata().map_err(why)?;
    let _ = fs::remove_file(to);
    let target = OpenOptions::new().write(true).create_new(true).mode(0o600).open(to).map_err(why)?;
    let mut both = Both(source, target, None, on_bytes);
    let sum = sum_of(&mut both, |_| ());
    let done = sum.map_err(why).and_then(|sum| {
        if wanted.is_some_and(|wanted| wanted != sum) {
            return Err(format!("This file of the package is damaged: {}", from.display()));
        }
        if let Ok(time) = about.modified() {
            let _ = both.1.set_modified(time);
        }
        both.1.sync_all().map_err(why)?;
        // What the disk has now, and not only what was sent to it.
        unsafe { libc::posix_fadvise(std::os::fd::AsRawFd::as_raw_fd(&both.1), 0, 0, libc::POSIX_FADV_DONTNEED) };
        if sum_at(to).as_ref() == Some(&sum) { Ok(sum) } else { Err("The copy is not identical to the original. The disk may be damaged".into()) }
    });
    if done.is_err() {
        let _ = fs::remove_file(to);
    }
    done
}

/// Whether a folder or file has exactly these files, all of them right.
fn is_same(place: &Path, files: &[(PathBuf, String)]) -> bool {
    let is_right = |(path, sum): &(PathBuf, String)| sum_at(&within(place, path)).as_ref() == Some(sum);
    exists(place) && !files.is_empty() && files.iter().all(is_right)
}

/// Something that takes a place: from the package with its checksums, or from an old drive without.
pub struct Source<'a> {
    pub root: &'a Path,
    pub part: &'a Path,
    pub sums: Option<&'a Sums>,
}

impl Source<'_> {
    /// Its files with their checksums. For one file the name is empty.
    fn files(&self) -> Answer<Vec<(PathBuf, String)>> {
        let one = |(path, _): (PathBuf, u64)| {
            let sum = match self.sums {
                Some(sums) => sums.get(&path).cloned().ok_or_else(|| format!("This file does not belong to the package: {}", path.display()))?,
                None => sum_of(open_plain(&self.root.join(&path)).map_err(why)?, |_| ()).map_err(why)?,
            };
            Ok((path.strip_prefix(self.part).unwrap_or(&path).to_owned(), sum))
        };
        files_at(self.root, self.part)?.into_iter().map(one).collect()
    }
}

/// `join` with an empty name would add a "/" at the end.
fn within(base: &Path, path: &Path) -> PathBuf {
    if path.as_os_str().is_empty() { base.to_owned() } else { base.join(path) }
}

/// It takes its place as a whole, a folder or a file. Returns where the things are that were there
/// before.
pub fn put(source: &Source, to: &Path, on_bytes: &mut dyn FnMut(u64) -> bool) -> Answer<Option<PathBuf>> {
    let files = source.files()?;
    let from = source.root.join(source.part);
    let is_folder = from.is_dir();
    if is_same(to, &files) || (is_folder && files.is_empty() && to.is_dir()) {
        return Ok(None);
    }
    let size: u64 = files.iter().filter_map(|(path, _)| within(&from, path).metadata().ok()).map(|about| about.len()).sum();
    let new = beside(to, ".", ".moving");
    let has = files_at(&new, Path::new("")).map_or(0, |files| files.iter().map(|(_, size)| size).sum::<u64>());
    if room(to) < size.saturating_sub(has) + RESERVE {
        return Err(FULL.into());
    }
    make_folder(to.parent().unwrap_or(to))?;
    if is_folder {
        make_folder(&new)?;
    }
    for (path, sum) in &files {
        let target = within(&new, path);
        // From before a power cut.
        if sum_at(&target).as_ref() == Some(sum) {
            continue;
        }
        make_folder(target.parent().unwrap_or(&new))?;
        copy(&within(&from, path), &target, Some(sum), on_bytes)?;
    }
    settle(&new);
    let aside = set_aside(to)?;
    fs::rename(&new, to).map_err(why)?;
    settle(to.parent().unwrap_or(to));
    Ok(aside)
}

/// Makes the programs of a folder ones that can be started.
pub fn let_run(folder: &Path) {
    for (path, _) in walk(folder, Path::new("")).unwrap_or_default() {
        let _ = fs::set_permissions(folder.join(path), fs::Permissions::from_mode(0o700));
    }
}

/// One file of the person goes into a folder where others may be already. The same file is not
/// copied twice, and another one with its name is set aside. Returns its checksum.
pub fn put_file(from: &Path, to: &Path, wanted: Option<&str>, on_bytes: &mut dyn FnMut(u64) -> bool) -> Answer<(String, Option<PathBuf>)> {
    let size = from.symlink_metadata().map_err(why)?.len();
    if to.symlink_metadata().is_ok_and(|about| about.is_file() && about.len() == size) {
        let known = match wanted {
            Some(sum) => Some(sum.to_owned()),
            None => sum_at(from),
        };
        if known.is_some() && sum_at(to) == known {
            on_bytes(size);
            return Ok((known.unwrap_or_default(), None));
        }
    }
    if room(to) < size + RESERVE {
        return Err(FULL.into());
    }
    make_folder(to.parent().unwrap_or(to))?;
    let new = beside(to, ".", ".moving");
    let sum = copy(from, &new, wanted, on_bytes)?;
    let aside = set_aside(to)?;
    fs::rename(&new, to).map_err(why)?;
    settle(to.parent().unwrap_or(to));
    Ok((sum, aside))
}

/// Puts a file in place whose content does not come from another file: `write` hands it over in parts,
/// and `wanted` is the checksum that it must have. Nothing of it is written anywhere else.
pub fn put_with(to: &Path, size: u64, wanted: &str, write: &mut dyn FnMut(&mut dyn FnMut(&[u8]) -> Answer<()>) -> Answer<()>) -> Answer<Option<PathBuf>> {
    if sum_at(to).as_deref() == Some(wanted) {
        return Ok(None);
    }
    if room(to) < size + RESERVE {
        return Err(FULL.into());
    }
    make_folder(to.parent().unwrap_or(to))?;
    let new = beside(to, ".", ".moving");
    let _ = fs::remove_file(&new);
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new).map_err(why)?;
    let done = write(&mut |part| file.write_all(part).map_err(why)).and_then(|()| file.sync_all().map_err(why)).and_then(|()| {
        if sum_at(&new).as_deref() == Some(wanted) { Ok(()) } else { Err("The copy is not identical to the original. The disk may be damaged".into()) }
    }).and_then(|()| set_aside(to)).and_then(|aside| fs::rename(&new, to).map(|()| aside).map_err(why));
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    settle(to.parent().unwrap_or(to));
    done
}

pub fn is_full(reason: &str) -> bool {
    reason == FULL || reason == "The disk is full"
}

/// Where an app from Flathub looks for a file of its own. The settings of such an app are in a folder
/// that only it has; `metadata` is its own description and names the other folders that it keeps there.
pub fn for_flatpak(id: &str, metadata: &str, to: &Path) -> PathBuf {
    let own = Path::new(".var/app").join(id);
    for (from, name) in [(".config", "config"), (".local/share", "data"), (".cache", "cache"), (".local/state", ".local/state")] {
        if let Ok(rest) = to.strip_prefix(from) {
            return own.join(name).join(rest);
        }
    }
    let kept = metadata.lines().filter_map(|line| line.strip_prefix("persistent=")).flat_map(|line| line.split(';'));
    let is_kept = kept.map(str::trim).filter(|name| !name.is_empty()).any(|name| name == "." || to.starts_with(name));
    if is_kept { own.join(to) } else { to.to_owned() }
}

#[cfg(test)]
pub mod tests {
    use super::super::package::{tests::Made, Package};
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::symlink;

    thread_local! {
        pub static ROOM: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(Some(u64::MAX / 2)) };
    }

    fn go(_: u64) -> bool {
        true
    }

    fn at<'a>(package: &'a Package, sums: &'a Sums, part: &'a str) -> Source<'a> {
        Source { root: &package.root, part: Path::new(part), sums: Some(sums) }
    }

    fn made(name: &str) -> (Made, Package, Sums) {
        let made = Made::new(name, &json!({ "version": 1 }), &[("data/a/1/one", "1"), ("data/a/1/in/two", "22"), ("data/a/2/file.txt", "text")]);
        let package = Package::open(&made.package()).unwrap();
        let sums = package.sums().unwrap();
        (made, package, sums)
    }

    #[test]
    fn what_is_there_is_set_aside() {
        let (made, package, sums) = made("aside");
        let to = made.home().join(".config/a");
        fs::create_dir_all(&to).unwrap();
        fs::write(to.join("own"), "mine").unwrap();
        let aside = put(&at(&package, &sums, "data/a/1"), &to, &mut go).unwrap().unwrap();
        assert_eq!(fs::read_to_string(aside.join("own")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(to.join("in/two")).unwrap(), "22");
        assert_eq!(to.join("one").metadata().unwrap().permissions().mode() & 0o777, 0o600);
        // A second time there is nothing to do, and nothing is set aside again.
        assert_eq!(put(&at(&package, &sums, "data/a/1"), &to, &mut go).unwrap(), None);
        // Another change of the person gets a name of its own.
        fs::write(to.join("one"), "changed").unwrap();
        let second = put(&at(&package, &sums, "data/a/1"), &to, &mut go).unwrap().unwrap();
        assert!(second != aside && fs::read_to_string(second.join("one")).unwrap() == "changed");
    }

    #[test]
    fn one_file_takes_its_place() {
        let (made, package, sums) = made("one");
        let to = made.home().join(".x/settings");
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(&to, "old").unwrap();
        let aside = put(&at(&package, &sums, "data/a/2/file.txt"), &to, &mut go).unwrap().unwrap();
        assert_eq!((fs::read_to_string(&to).unwrap().as_str(), fs::read_to_string(aside).unwrap().as_str()), ("text", "old"));
        assert_eq!(put(&at(&package, &sums, "data/a/2/file.txt"), &to, &mut go).unwrap(), None);
        // From an old drive there are no checksums, and the copy is compared with what is there.
        let old = Source { root: &made.0, part: Path::new("old"), sums: None };
        assert!(put(&old, &made.home().join("x"), &mut go).is_err());
        fs::create_dir_all(made.0.join("old/in")).unwrap();
        fs::write(made.0.join("old/in/a"), "a").unwrap();
        put(&old, &made.home().join("x"), &mut go).unwrap();
        assert_eq!(fs::read_to_string(made.home().join("x/in/a")).unwrap(), "a");
    }

    #[test]
    fn it_goes_on_after_a_power_cut() {
        let (made, package, sums) = made("cut");
        let to = made.home().join("a");
        let mut left = 1;
        let mut stop = |_: u64| { left -= 1; left > 0 };
        assert!(put(&at(&package, &sums, "data/a/1"), &to, &mut stop).is_err());
        assert!(!to.exists());
        // Half a file has the name of a whole one.
        fs::create_dir_all(made.home().join(".a.moving/in")).unwrap();
        fs::write(made.home().join(".a.moving/in/two"), "2").unwrap();
        put(&at(&package, &sums, "data/a/1"), &to, &mut go).unwrap();
        assert_eq!(fs::read_to_string(to.join("in/two")).unwrap(), "22");
        assert_eq!(fs::read_dir(made.home()).unwrap().count(), 1);
    }

    #[test]
    fn a_damaged_file_is_never_put_in_place() {
        let (made, package, sums) = made("damaged");
        let to = made.home().join("a");
        fs::write(package.root.join("data/a/1/in/two"), "23").unwrap();
        assert!(put(&at(&package, &sums, "data/a/1"), &to, &mut go).unwrap_err().contains("damaged"));
        assert!(!to.exists());
        fs::remove_file(package.root.join("data/a/1/in/two")).unwrap();
        symlink("/etc/passwd", package.root.join("data/a/1/in/two")).unwrap();
        assert!(put(&at(&package, &sums, "data/a/1"), &to, &mut go).is_err() && !to.exists());
    }

    #[test]
    fn files_join_others() {
        let (made, package, _) = made("join");
        let (from, to) = (package.root.join("data/a/2/file.txt"), made.home().join("Downloads/file.txt"));
        let (sum, aside) = put_file(&from, &to, None, &mut go).unwrap();
        assert!(sum.len() == 64 && aside.is_none());
        assert_eq!(put_file(&from, &to, None, &mut go).unwrap(), (sum.clone(), None));
        fs::write(&to, "mine").unwrap();
        let (_, aside) = put_file(&from, &to, Some(&sum), &mut go).unwrap();
        assert_eq!(fs::read_to_string(aside.unwrap()).unwrap(), "mine");
        assert!(put_file(&from, &made.home().join("b"), Some("00"), &mut go).is_err());
        assert!(!made.home().join("b").exists() && !made.home().join(".b.moving").exists());
    }

    #[test]
    fn a_link_in_the_home_folder_is_not_followed() {
        let (made, ..) = made("link");
        let home = made.home();
        symlink("/tmp", home.join("out")).unwrap();
        assert!(below(&home, Path::new("out/x")).is_err());
        for bad in ["../x", ".config/universal-os/x", ".local/share/universal-os", ".config", ""] {
            assert!(below(&home, Path::new(bad)).is_err(), "{bad}");
        }
        assert_eq!(below(&home, Path::new("new/x")).unwrap(), home.join("new/x"));
    }

    #[test]
    fn an_app_of_flathub_has_folders_of_its_own() {
        let metadata = "[Context]\nshared=network;\npersistent=.mozilla;\nfilesystems=xdg-download;\n";
        let at = |to: &str| for_flatpak("org.a.B", metadata, Path::new(to)).to_str().unwrap().to_owned();
        assert_eq!(at(".config/vlc"), ".var/app/org.a.B/config/vlc");
        assert_eq!(at(".local/share/T/tdata"), ".var/app/org.a.B/data/T/tdata");
        assert_eq!(at(".mozilla/firefox"), ".var/app/org.a.B/.mozilla/firefox");
        assert_eq!(at("Documents/Zoom"), "Documents/Zoom");
        assert_eq!(at(".mozillax"), ".mozillax");
    }
}
