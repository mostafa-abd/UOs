//! What Android needs and what this computer has. The bridge shows it, and the helper that runs
//! as root checks it again. See bin/universal-os-android.

use std::ffi::CString;
use std::fs::{self, File};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};

pub const WORK: &str = "/var/lib/waydroid";
pub const CONFIG: &str = "/var/lib/waydroid/waydroid.cfg";
/// Is there while Android is being set up, so half of it never counts as installed.
pub const UNFINISHED: &str = "/var/lib/waydroid/universal-os-unfinished";
/// Is there from the start of Android until its stop. Only root may look inside.
pub const RUNNING: &str = "/run/universal-os-android";
/// Copies of the icons of apps, for everybody. What Android keeps itself is only for root.
pub const ICONS: &str = "/var/lib/universal-os/android/icons";
/// Where an app waits to be installed, inside the home of the user.
pub const WAITING: &str = ".cache/universal-os";
pub const WAITING_FILE: &str = "android.apk";
const PROGRAM: &str = "/usr/bin/waydroid";
/// The drivers with which the desktop itself draws in hardware, see libexec/universal-os/session.
const DRIVERS: [&str; 4] = ["i915", "xe", "amdgpu", "radeon"];
const LEAST_MEMORY_KB: u64 = 1_700_000;
const GOOD_MEMORY_KB: u64 = 3_600_000;

/// Bytes, measured on 23 December 2026 at https://ota.waydro.id.
#[derive(Debug, PartialEq)]
pub struct Sizes {
    pub download: u64,
    /// After the download, without the apps.
    pub disk: u64,
    /// While it is set up, the packed files are there too, and Android needs some for itself.
    pub room: u64,
}

pub fn sizes(google: bool) -> Sizes {
    if google {
        Sizes { download: 1_390_000_000, disk: 3_200_000_000, room: 5_000_000_000 }
    } else {
        Sizes { download: 1_040_000_000, disk: 2_400_000_000, room: 4_000_000_000 }
    }
}

pub struct Computer {
    program: bool,
    /// The words of the processor about what it can do.
    processor: String,
    /// The part of the kernel through which the programs of Android talk to each other.
    binder: bool,
    memory_kb: u64,
    room: u64,
    live: bool,
    pub hardware: bool,
}

/// Free bytes at a place.
fn free(place: &str) -> u64 {
    let path = CString::new(place).unwrap_or_default();
    let mut about = unsafe { std::mem::zeroed::<libc::statvfs>() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut about) } == 0 { about.f_bavail * about.f_frsize } else { 0 }
}

fn has_binder() -> bool {
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let modules = Path::new("/usr/lib/modules").join(kernel.trim());
    let named = |file: &str| fs::read_to_string(modules.join(file)).is_ok_and(|text| text.contains("/binder_linux.ko"));
    Path::new("/sys/module/binder_linux").exists() || named("modules.dep") || named("modules.builtin")
}

fn draws_in_hardware() -> bool {
    let safe = fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|word| word == "universal-os.safe");
    let cards = fs::read_dir("/sys/class/drm").into_iter().flatten().flatten();
    let mut drivers = cards.filter_map(|card| fs::read_link(card.path().join("device/driver")).ok());
    !safe && drivers.any(|driver| driver.file_name().is_some_and(|name| DRIVERS.iter().any(|known| name == *known)))
}

impl Computer {
    pub fn look() -> Self {
        let line = |file: &str, start: &str| {
            let text = fs::read_to_string(file).unwrap_or_default();
            text.lines().find_map(|line| line.strip_prefix(start)).unwrap_or_default().to_owned()
        };
        let memory = line("/proc/meminfo", "MemTotal:");
        Computer {
            program: Path::new(PROGRAM).exists(),
            processor: line("/proc/cpuinfo", "flags"),
            binder: has_binder(),
            memory_kb: memory.trim().trim_end_matches("kB").trim().parse().unwrap_or(0),
            room: free("/var/lib"),
            live: !Path::new("/etc/universal-os/installed.json").exists(),
            hardware: draws_in_hardware(),
        }
    }

    fn can(&self, word: &str) -> bool {
        self.processor.split_whitespace().any(|other| other == word)
    }

    /// Without this word, Waydroid takes a version of Android that runs only 32-bit apps.
    pub fn is_wide(&self) -> bool {
        self.can("sse4_2")
    }

    /// Why Android cannot run on this computer at all.
    pub fn problem(&self) -> Option<String> {
        if !self.program {
            return Some("This version of Universal OS was made without Waydroid, which runs Android apps".into());
        }
        if !self.can("ssse3") {
            return Some("The processor of this computer is too old for Android. It needs one with SSSE3".into());
        }
        if !self.binder {
            return Some("The running kernel has no support for Android (binder). If the system was just updated, restart first".into());
        }
        if self.memory_kb < LEAST_MEMORY_KB {
            return Some("Android needs a computer with at least 2 GB of memory".into());
        }
        None
    }

    /// Why Android cannot be downloaded now.
    pub fn no_room(&self, google: bool) -> Option<String> {
        let needed = sizes(google).room;
        if self.room >= needed {
            return None;
        }
        let gb = |bytes: u64| bytes as f64 / 1e9;
        let live = if self.live { ". Without an installation, everything is kept in memory, so first install Universal OS on a disk" } else { "" };
        Some(format!("Android requires {:.0} GB of free space, and there are {:.1} GB{live}", gb(needed), gb(self.room)))
    }

    /// What the user should know before the download, when it works but not well.
    pub fn warning(&self) -> Option<&'static str> {
        match (self.memory_kb < GOOD_MEMORY_KB, self.hardware) {
            (true, true) => Some("This computer has little memory, so Android will be slow. Close other apps while you use it."),
            (true, false) => Some("This computer has little memory and no graphics card in use, so Android will be very slow."),
            (false, false) => Some("This computer has no graphics card in use, so Android will be slow, and most games will not work."),
            (false, true) => None,
        }
    }
}

/* ---------- What is set up ---------- */

fn value<'a>(config: &'a str, key: &str) -> Option<&'a str> {
    config.lines().find_map(|line| line.split_once('=').filter(|(name, _)| name.trim() == key)).map(|(_, value)| value.trim())
}

/// Whether the settings of Waydroid name the version with Google Play.
fn has_google(config: &str) -> Option<bool> {
    value(config, "system_ota").map(|address| address.ends_with("/GAPPS.json"))
}

/// `Some(true)` with Google Play, `Some(false)` without it, and `None` when Android is not there.
pub fn installed() -> Option<bool> {
    let there = ["images/system.img", "images/vendor.img", "rootfs", "waydroid_base.prop"];
    if Path::new(UNFINISHED).exists() || !there.iter().all(|name| Path::new(WORK).join(name).exists()) {
        return None;
    }
    has_google(&fs::read_to_string(CONFIG).ok()?)
}

/// The settings of Waydroid with ours in them: a window for each app, and drawing with the
/// processor where the desktop does so too.
pub fn with_settings(config: &str, hardware: bool) -> String {
    const OURS: [&str; 3] = ["persist.waydroid.multi_windows", "ro.hardware.gralloc", "ro.hardware.egl"];
    let mut ours = vec![format!("{} = true", OURS[0])];
    if !hardware {
        // The names that Waydroid documents for computers without a graphics card.
        ours.push(format!("{} = default", OURS[1]));
        ours.push(format!("{} = swiftshader", OURS[2]));
    }
    let is_ours = |line: &&str| line.split('=').next().is_some_and(|key| OURS.contains(&key.trim()));
    let mut lines: Vec<String> = config.lines().filter(|line| !is_ours(line)).map(str::to_owned).collect();
    let place = lines.iter().position(|line| line.trim() == "[properties]").unwrap_or_else(|| {
        lines.push("[properties]".into());
        lines.len() - 1
    });
    lines.splice(place + 1..place + 1, ours);
    lines.join("\n") + "\n"
}

/// "org.fdroid.fdroid", as Android allows it. It can never look like an option.
pub fn good_package(name: &str) -> bool {
    let good = |part: &str| {
        part.starts_with(|letter: char| letter.is_ascii_alphabetic())
            && part.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'_')
    };
    name.len() <= 223 && name.contains('.') && name.split('.').all(good)
}

/* ---------- Files that somebody else can change ---------- */

/// A folder below another one, without following any link. Android can put links into its data,
/// and programs of the user into the home, and nobody may be led out with them.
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

    fn computer() -> Computer {
        let processor = "\t\t: fpu sse2 ssse3 sse4_1 sse4_2".into();
        Computer { program: true, processor, binder: true, memory_kb: 8_000_000, room: 50_000_000_000, live: false, hardware: true }
    }

    #[test]
    fn a_computer_that_cannot_run_android_says_why() {
        assert_eq!(computer().problem(), None);
        assert!(computer().is_wide());
        let old = Computer { processor: ": fpu sse2 sse3".into(), ..computer() };
        assert!(old.problem().unwrap().contains("SSSE3") && !old.is_wide());
        assert!(Computer { binder: false, ..computer() }.problem().unwrap().contains("binder"));
        assert!(Computer { program: false, ..computer() }.problem().unwrap().contains("Waydroid"));
        assert!(Computer { memory_kb: 1_000_000, ..computer() }.problem().unwrap().contains("2 GB"));
        // A computer sold with 2 GB keeps a part of it for itself.
        assert_eq!(Computer { memory_kb: 1_950_000, ..computer() }.problem(), None);
    }

    #[test]
    fn room_and_speed_are_told_before_the_download() {
        assert_eq!(computer().no_room(true), None);
        let small = Computer { room: 4_500_000_000, ..computer() };
        assert_eq!(small.no_room(false), None);
        assert_eq!(small.no_room(true).unwrap(), "Android requires 5 GB of free space, and there are 4.5 GB");
        assert!(Computer { live: true, room: 0, ..computer() }.no_room(false).unwrap().contains("first install Universal OS on a disk"));
        assert_eq!(computer().warning(), None);
        assert!(Computer { hardware: false, ..computer() }.warning().unwrap().contains("graphics card"));
        assert!(Computer { memory_kb: 1_950_000, ..computer() }.warning().unwrap().contains("little memory"));
    }

    #[test]
    fn the_kind_of_android_is_read_from_its_settings() {
        let config = |kind: &str| format!("[waydroid]\narch = x86_64\nsystem_ota = https://ota.waydro.id/system/lineage/waydroid_x86_64/{kind}.json\n");
        assert_eq!(has_google(&config("GAPPS")), Some(true));
        assert_eq!(has_google(&config("VANILLA")), Some(false));
        assert_eq!(has_google("[waydroid]\n"), None);
    }

    #[test]
    fn our_settings_are_added_once_and_others_stay() {
        let config = "[waydroid]\narch = x86_64\n\n[properties]\nro.hardware.egl = mesa\npersist.waydroid.width = 900\n";
        let slow = with_settings(config, false);
        assert_eq!(
            slow,
            "[waydroid]\narch = x86_64\n\n[properties]\npersist.waydroid.multi_windows = true\nro.hardware.gralloc = default\n\
             ro.hardware.egl = swiftshader\npersist.waydroid.width = 900\n"
        );
        assert_eq!(with_settings(&slow, false), slow);
        assert!(!with_settings(&slow, true).contains("swiftshader"));
        assert_eq!(with_settings("[waydroid]\n", true), "[waydroid]\n[properties]\npersist.waydroid.multi_windows = true\n");
    }

    #[test]
    fn names_of_packages_are_checked() {
        for name in ["org.fdroid.fdroid", "com.Example_1.app2"] {
            assert!(good_package(name), "{name}");
        }
        for name in ["", "android", "--help", "a..b", "a.1b", "a.b;c", "a.b c", "a.b/../c", ".a.b", "a.b\n", "a.$(id)"] {
            assert!(!good_package(name), "{name}");
        }
    }
}
