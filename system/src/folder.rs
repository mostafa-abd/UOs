//! Folders that somebody else can change while a program with more rights works in them.

use std::ffi::CString;
use std::fs::{self, File};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};

/// A folder below another one, without following any link. Android can put links into its data,
/// and programs of the user into the home, and nobody may be led out with them. Each program uses
/// a part of what it can do.
pub struct Folder(File);

/// Opens what is below a folder, or nothing if there is a link anywhere on the way.
fn open_below(base: &File, name: &str, flags: i32) -> Option<File> {
    const NO_MAGIC_LINKS: u64 = 0x02;
    const NO_LINKS: u64 = 0x04;
    const BENEATH: u64 = 0x08;
    let name = CString::new(name).ok()?;
    let how: [u64; 3] = [(flags | libc::O_CLOEXEC) as u64, 0, NO_MAGIC_LINKS | NO_LINKS | BENEATH];
    let size = std::mem::size_of_val(&how);
    let file = unsafe { libc::syscall(libc::SYS_openat2, base.as_raw_fd(), name.as_ptr(), how.as_ptr(), size) };
    (file >= 0).then(|| unsafe { File::from_raw_fd(file as i32) })
}

/// Another name for something that is open, whatever happens to its old one.
fn path_of(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

impl Folder {
    pub fn open(base: &Path, inside: &str) -> Option<Self> {
        open_below(&File::open(base).ok()?, inside, libc::O_RDONLY | libc::O_DIRECTORY).map(Folder)
    }

    /// The same for a folder that is in this one.
    pub fn below(&self, name: &str) -> Option<Self> {
        open_below(&self.0, name, libc::O_RDONLY | libc::O_DIRECTORY).map(Folder)
    }

    /// A path that stays in this folder, also when somebody moves it or puts a link in its place.
    pub fn path(&self, name: &str) -> PathBuf {
        path_of(&self.0).join(name)
    }

    /// An ordinary file in this folder. Nothing else is even opened, because a pipe could wait
    /// forever and a device could do something.
    pub fn file(&self, name: &str) -> Option<File> {
        let found = open_below(&self.0, name, libc::O_PATH)?;
        found.metadata().ok()?.is_file().then(|| File::open(path_of(&found)).ok())?
    }

    /// A socket of this user in this folder. The path leads to it as long as the file is kept.
    pub fn socket(&self, name: &str, user: u32) -> Option<(File, PathBuf)> {
        let found = open_below(&self.0, name, libc::O_PATH)?;
        let about = found.metadata().ok()?;
        let path = path_of(&found);
        (about.file_type().is_socket() && about.uid() == user).then_some((found, path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_lead_nowhere() {
        let base = std::env::temp_dir().join(format!("universal-os-folder-{}", std::process::id()));
        fs::create_dir_all(base.join("data/icons")).unwrap();
        std::os::unix::fs::symlink("/etc", base.join("data/away")).unwrap();
        let folder = Folder::open(&base, "data/icons").unwrap();
        fs::write(folder.path("a.png"), "a").unwrap();
        assert_eq!(fs::read(base.join("data/icons/a.png")).unwrap(), b"a");
        for name in ["data/away", "data/icons/../../..", "/etc", "missing", "data/icons/a.png"] {
            assert!(Folder::open(&base, name).is_none(), "{name}");
        }
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn only_the_expected_kind_of_file_is_opened() {
        let base = std::env::temp_dir().join(format!("universal-os-kinds-{}", std::process::id()));
        fs::create_dir_all(base.join("folder")).unwrap();
        fs::write(base.join("file"), "a").unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(base.join("socket")).unwrap();
        for (name, to) in [("file-link", "file"), ("socket-link", "socket"), ("away", "/etc/passwd")] {
            std::os::unix::fs::symlink(to, base.join(name)).unwrap();
        }
        let pipe = CString::new(base.join("pipe").to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);

        let folder = Folder::open(&base, ".").unwrap();
        assert!(folder.file("file").is_some());
        for name in ["folder", "socket", "pipe", "file-link", "away", "missing", "../file", "/etc/passwd"] {
            assert!(folder.file(name).is_none(), "{name}");
        }
        let me = unsafe { libc::geteuid() };
        assert!(folder.socket("socket", me).is_some());
        assert!(folder.socket("socket", me + 1).is_none());
        for name in ["folder", "file", "pipe", "socket-link", "away", "missing"] {
            assert!(folder.socket(name, me).is_none(), "{name}");
        }
        fs::remove_dir_all(base).unwrap();
    }
}
