//! Starts a program that may not reach all files. bubblewrap shows it the system, its own settings
//! and the folders that the person chose. The rest of the home folder is not there for it, so it
//! makes no difference how the program asks. It also gets no way to have others work for it: of
//! D-Bus only the portals, no processes but its own, and the compositor treats it like an app in a
//! sandbox. A file that is opened with it by hand comes through the portal for documents, as for
//! apps from Flathub.

use super::places::Reach;
use super::{commands, folder, line, reach_of, services};
use crate::files::home;
use crate::handover::path_of;
use crate::run::{run, Answer};
use crate::wayland::{read_events, read_text, Arg, Wayland, REGISTRY};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Read;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const BWRAP: &str = "/usr/bin/bwrap";
const PROXY: &str = "/usr/bin/xdg-dbus-proxy";
/// Links and files that a program opens go out through the portal. The usual command would start
/// the browser inside of the room, without any of its settings.
const OPEN: &str = "#!/bin/sh\nexec gio open \"$@\"\n";
const TOOLS: &str = "/run/limited";
const DOCUMENTS: &str = "org.freedesktop.portal.Documents";
/// What a program may ask others for. The portals ask the person themselves.
const TALKS: [&str; 5] =
    ["org.freedesktop.portal.*", "org.freedesktop.Notifications", "org.kde.StatusNotifierWatcher", "org.a11y.Bus", "org.freedesktop.ScreenSaver"];
/// Folders of settings that belong to more than one program, or start others.
const NEVER: [&str; 26] = [
    "applications", "autostart", "systemd", "dbus", "dbus-1", "flatpak", "universal-os", "environment.d", "fonts", "fontconfig", "icons", "themes", "mime",
    "keyrings", "ssh", "gnupg", "pki", "bash", "bashrc", "profile", "config", "local", "cache", "trash", "labwc", "share",
];

/* ---------- What is shown ---------- */

struct Room {
    home: PathBuf,
    /// The folder of the session, such as /run/user/1000.
    session: PathBuf,
    /// The home folder that the program sees around what it may reach.
    private: PathBuf,
    /// Room for its temporary files, on the disk.
    scratch: PathBuf,
    folders: Vec<PathBuf>,
    /// Its own settings, from before there was a limit.
    settings: Vec<PathBuf>,
    /// Itself, when it is no part of the system.
    itself: Vec<PathBuf>,
}

fn args<const N: usize>(list: &mut Vec<OsString>, new: [&OsStr; N]) {
    list.extend(new.map(OsStr::to_owned));
}

macro_rules! add {
    ($list:expr, $($word:expr),+) => { args($list, [$(OsStr::new($word)),+]) };
}

impl Room {
    fn list(&self) -> Vec<OsString> {
        let mut list = Vec::new();
        let all = &mut list;
        add!(all, "--unshare-user", "--unshare-pid", "--ro-bind", "/usr", "/usr", "--ro-bind", "/etc", "/etc", "--ro-bind", "/var", "/var");
        add!(all, "--ro-bind-try", "/opt", "/opt", "--ro-bind", "/sys", "/sys", "--dev-bind", "/dev", "/dev", "--tmpfs", "/dev/shm", "--proc", "/proc");
        for name in ["bin", "sbin", "lib", "lib32", "lib64"] {
            if let Ok(target) = fs::read_link(Path::new("/").join(name)) {
                add!(all, "--symlink", &target, &format!("/{name}"));
            }
        }
        for shown in ["/run/systemd/resolve", "/run/NetworkManager", "/run/udev", "/run/cups"] {
            add!(all, "--ro-bind-try", shown, shown);
        }
        add!(all, "--bind", &self.scratch, "/tmp", "--bind", &self.scratch, "/var/tmp", "--ro-bind-try", "/tmp/.X11-unix", "/tmp/.X11-unix");
        add!(all, "--perms", "0700", "--tmpfs", &self.session);
        for shared in ["pulse", "pipewire-0"] {
            let path = self.session.join(shared);
            add!(all, "--ro-bind-try", &path, &path);
        }
        add!(all, "--bind", &self.private, &self.home);
        for look in [".config/gtk-3.0", ".config/gtk-4.0", ".config/fontconfig", ".config/user-dirs.dirs", ".config/mimeapps.list", ".local/share/fonts", ".local/share/icons", ".icons", ".themes"] {
            let path = self.home.join(look);
            add!(all, "--ro-bind-try", &path, &path);
        }
        for path in self.settings.iter().chain(&self.folders) {
            add!(all, "--bind-try", path, path);
        }
        for path in &self.itself {
            add!(all, "--ro-bind-try", path, path);
        }
        add!(all, "--chdir", &self.home);
        list
    }

    /// Whether the program sees this path as it is.
    fn shows(&self, path: &Path) -> bool {
        let system = ["/usr", "/opt", "/etc", "/dev", "/proc", "/sys"].iter().any(|folder| path.starts_with(folder));
        system || self.folders.iter().chain(&self.settings).chain(&self.itself).any(|folder| path.starts_with(folder))
    }
}

/// The folder that a program lies in, when it is one of its own. A single file in Downloads does
/// not bring all of Downloads along.
fn around(path: &Path, home: &Path) -> PathBuf {
    let is_own = |folder: &Path| {
        let Ok(inside) = folder.strip_prefix(home) else { return false };
        let shared = ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos", "Public", "Templates", "Applications", "Apps"];
        let depth = inside.components().count();
        depth > 0 && !(depth == 1 && inside.to_str().is_some_and(|name| shared.contains(&name) || name.starts_with('.') || name == "bin")) && !inside.ends_with(".local/bin") && !inside.ends_with(".local")
    };
    let Some(folder) = path.parent().filter(|folder| is_own(folder)) else { return path.to_owned() };
    match folder.parent() {
        Some(above) if folder.ends_with("bin") && is_own(above) => above.to_owned(),
        _ => folder.to_owned(),
    }
}

/// The names under which a program keeps its settings: "gimp-3.0" and "org.gimp.GIMP" give "gimp".
fn names(id: &str, program: &Path) -> Vec<String> {
    let stem = id.trim_end_matches(".desktop").to_lowercase();
    let last = stem.rsplit('.').next().unwrap_or_default().to_owned();
    let program = program.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let short = |name: &str| name.split_once('-').filter(|(_, rest)| rest.starts_with(|letter: char| letter.is_ascii_digit())).map(|(name, _)| name.to_owned());
    let mut all = vec![short(&stem), short(&program), Some(stem), Some(last), Some(program)].into_iter().flatten().collect::<Vec<_>>();
    all.retain(|name| name.len() > 2 && !NEVER.contains(&name.as_str()));
    all.sort();
    all.dedup();
    all
}

fn settings_of(home: &Path, names: &[String]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for (folder, start) in [("", "."), (".config", ""), (".local/share", ""), (".local/state", ""), (".cache", "")] {
        for entry in fs::read_dir(home.join(folder)).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let is_link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
            if !is_link && name.strip_prefix(start).is_some_and(|name| names.iter().any(|own| own == name)) {
                found.push(entry.path());
            }
        }
    }
    found.sort();
    found
}

/// The name for the portals. They only take names like those of apps from Flathub.
fn app_id(id: &str) -> String {
    let sum = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    let plain: String = id.trim_end_matches(".desktop").chars().map(|letter| if letter.is_ascii_alphanumeric() { letter } else { '_' }).take(60).collect();
    format!("universal_os.limited.a_{plain}_{:08x}", sum as u32)
}

/* ---------- What others give it ---------- */

fn make(folder: &Path) -> Answer<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(|error| format!("{}: {error}", folder.display()))
}

/// What programs that have ended left in memory.
fn clear(all: &Path, instances: &Path) {
    for old in fs::read_dir(all).into_iter().flatten().flatten() {
        let name = old.file_name().to_string_lossy().into_owned();
        if !Path::new("/proc").join(&name).exists() {
            let _ = fs::remove_dir_all(old.path());
            let _ = fs::remove_dir_all(instances.join(format!("limited-{name}")));
        }
    }
}

/// Lets the next program that is started have an open file.
fn hand_on(command: &mut Command, file: RawFd) {
    unsafe {
        command.pre_exec(move || if libc::fcntl(file, libc::F_SETFD, 0) < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) });
    }
}

struct Bus<'a> {
    real: &'a str,
    folder: &'a Path,
    session: &'a Path,
    /// Names that the program itself may have.
    own: Vec<String>,
}

impl Bus<'_> {
    /// The proxy has a room too, because the portals look there for who is asking.
    fn list(&self, sync: RawFd) -> Vec<OsString> {
        let mut list = Vec::new();
        let all = &mut list;
        add!(all, "--ro-bind", "/usr", "/usr", "--ro-bind", "/etc", "/etc", "--proc", "/proc", "--dev", "/dev");
        for name in ["bin", "sbin", "lib", "lib64"] {
            if let Ok(target) = fs::read_link(Path::new("/").join(name)) {
                add!(all, "--symlink", &target, &format!("/{name}"));
            }
        }
        add!(all, "--bind", self.session, self.session, "--ro-bind", &self.folder.join("info"), "/.flatpak-info");
        add!(all, "--", PROXY, &format!("--fd={sync}"), self.real, &self.folder.join("bus"), "--filter");
        list.extend(TALKS.map(|name| format!("--talk={name}").into()));
        list.push("--own=org.mpris.MediaPlayer2.*".into());
        list.extend(self.own.iter().flat_map(|name| [format!("--own={name}").into(), format!("--own={name}.*").into()]));
        list
    }

    fn start(&self, ours: &mut UnixStream, theirs: &UnixStream) -> Answer<()> {
        let mut command = Command::new(BWRAP);
        command.args(self.list(theirs.as_raw_fd())).stdin(Stdio::null()).stdout(Stdio::null());
        hand_on(&mut command, theirs.as_raw_fd());
        command.spawn().map_err(|error| error.to_string())?;
        ours.set_read_timeout(Some(Duration::from_secs(8))).map_err(|error| error.to_string())?;
        ours.read_exact(&mut [0]).map_err(|_| "D-Bus is not available for it".to_owned())
    }
}

/// Asks the compositor for a door of its own, behind which programs cannot press keys for others,
/// look at the screen or read the clipboard in secret.
fn screen(door: &Path, app: &str, instance: &str, until: &UnixStream) -> Answer<()> {
    let listener = UnixListener::bind(door).map_err(|error| error.to_string())?;
    let wayland = Wayland::connect().map_err(|error| error.to_string())?;
    let socket = wayland.socket().map_err(|error| error.to_string())?;
    socket.set_read_timeout(Some(Duration::from_secs(8))).map_err(|error| error.to_string())?;
    let first = wayland.send(1, 0, &[Arg::New]);
    let (mut manager, mut last, mut result) = (0, 0, Err("The screen has no access point for limited programs".to_owned()));
    read_events(socket.try_clone().map_err(|error| error.to_string())?, |object, opcode, args| {
        if (object, opcode) == (REGISTRY, 0) && read_text(args, 4) == "wp_security_context_manager_v1" {
            manager = wayland.bind(crate::wayland::number(args, 0), "wp_security_context_manager_v1", 1);
        } else if (object, opcode) == (1, 0) {
            result = Err(read_text(args, 8));
            let _ = socket.shutdown(std::net::Shutdown::Both);
        } else if object == first && manager != 0 {
            let context = wayland.send_files(manager, 1, &[Arg::New], &[listener.as_raw_fd(), until.as_raw_fd()]);
            for (opcode, text) in [(1, "org.universal-os"), (2, app), (3, instance)] {
                wayland.send(context, opcode, &[Arg::Text(text)]);
            }
            wayland.send(context, 4, &[]);
            last = wayland.send(1, 0, &[Arg::New]);
        } else if object == first || (object == last && last != 0) {
            if object == last {
                result = Ok(());
            }
            let _ = socket.shutdown(std::net::Shutdown::Both);
        }
    });
    result
}

/// A file that was opened by hand, as a path at which the program sees this one file.
fn give(path: &Path, app: &str) -> Answer<PathBuf> {
    let name = path.to_str().ok_or("This name cannot be used")?;
    let given = run("flatpak", &["document-export", &format!("--app={app}"), "--allow-read", "--allow-write", "--transient", "--", name], 15)?;
    Some(PathBuf::from(given.trim())).filter(|path| path.is_absolute()).ok_or_else(|| "The file was not provided".into())
}

/* ---------- Start ---------- */

/// The file behind a word that came with the start, if it is one.
fn file_in(word: &OsStr, here: &Path) -> Option<PathBuf> {
    let text = word.to_str();
    let path = text.and_then(path_of).unwrap_or_else(|| PathBuf::from(word));
    if text.is_some_and(|text| text.is_empty() || text.starts_with('-')) {
        return None;
    }
    let path = here.join(path);
    path.exists().then_some(path)
}

fn begin(id: &str, fixed: usize, words: &[OsString]) -> Answer<std::convert::Infallible> {
    let first = words.first().ok_or("There is nothing to start")?;
    let reach = reach_of(id);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(std::env::split_paths(&path).filter(|folder| *folder != commands())).unwrap_or_default();
    if reach == Reach::All {
        return Err(Command::new(first).args(&words[1..]).env("PATH", path).exec().to_string());
    }

    let home = home();
    let session = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|path| path.is_dir()).ok_or("There is no session")?;
    let here = std::env::current_dir().unwrap_or_else(|_| home.clone());
    let app = app_id(id);
    let number = std::process::id();
    let instance = format!("limited-{number}");
    let (all, instances) = (session.join("universal-os/limited"), session.join(".flatpak"));
    clear(&all, &instances);
    let (mine, about) = (all.join(number.to_string()), instances.join(&instance));
    let known: Vec<String> = words.iter().map(|word| word.to_string_lossy().into_owned()).collect();
    let program = line::program(&known[..fixed.clamp(1, known.len())]).and_then(super::find_program).ok_or("This program is no longer available")?;
    let itself = words[..fixed.min(words.len())].iter().map(Path::new).filter(|path| path.starts_with(&home) && path.exists()).map(|path| around(path, &home));
    let room = Room {
        private: folder().with_file_name("app-homes").join(&app),
        scratch: home.join(".cache/universal-os/app-files").join(&app),
        folders: reach.folders().into_iter().filter(|folder| folder.is_dir()).collect(),
        settings: settings_of(&home, &names(id, &program)),
        itself: itself.collect(),
        home,
        session,
    };
    // What a killed start of it has unpacked. Not while it runs a second time.
    let is_open = fs::read_dir(&all).into_iter().flatten().flatten().any(|other| fs::read_to_string(other.path().join("info")).is_ok_and(|info| info.contains(&app)));
    if !is_open {
        let _ = fs::remove_dir_all(&room.scratch);
    }
    let tools = mine.join("tools");
    for folder in [&mine, &tools, &about, &room.private, &room.scratch] {
        make(folder)?;
    }
    let info = format!("[Application]\nname={app}\n\n[Instance]\ninstance-id={instance}\n\n[Context]\nshared=network;\n");
    fs::write(mine.join("info"), &info).map_err(|error| error.to_string())?;
    let open = tools.join("xdg-open");
    fs::write(&open, OPEN).and_then(|()| fs::set_permissions(&open, fs::Permissions::from_mode(0o755))).map_err(|error| error.to_string())?;

    // Both helpers end when the other side of this is closed, which bubblewrap does at the end.
    let (mut ours, theirs) = UnixStream::pair().map_err(|error| error.to_string())?;
    let real = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_else(|_| format!("unix:path={}", room.session.join("bus").display()));
    let stem = id.trim_end_matches(".desktop");
    let own = services(&program, id).into_iter().map(|(name, _)| name).chain(super::is_bus_name(stem).then(|| stem.to_owned())).collect();
    let has_bus = Bus { real: &real, folder: &mine, session: &room.session, own }.start(&mut ours, &theirs);
    let has_screen = screen(&mine.join("wayland"), &app, &instance, &theirs);
    // Starts the portal when nobody needed it before.
    let mount = run("busctl", &["--user", "call", DOCUMENTS, "/org/freedesktop/portal/documents", DOCUMENTS, "GetMountPoint"], 15);
    for reason in [has_bus.as_ref().err(), has_screen.as_ref().err(), mount.as_ref().err()].into_iter().flatten() {
        eprintln!("{id} starts without a part: {reason}");
    }

    let mut list = room.list();
    add!(&mut list, "--ro-bind", &tools, TOOLS);
    if has_bus.is_ok() {
        add!(&mut list, "--ro-bind", &mine.join("bus"), &room.session.join("bus"));
    }
    if has_screen.is_ok() {
        add!(&mut list, "--ro-bind", &mine.join("wayland"), &room.session.join("wayland-0"));
    }
    let documents = room.session.join("doc");
    let mut given: Vec<OsString> = Vec::new();
    let mut words = words.to_vec();
    for (at, word) in words.iter_mut().enumerate().skip(fixed.max(1)) {
        let Some(path) = file_in(word, &here).filter(|path| !room.shows(path)) else { continue };
        let seen = if path.is_file() { give(&path, &app).ok() } else { None };
        *word = match seen {
            Some(seen) => seen.into(),
            // A folder, or a file on a disk that the portal does not know.
            None => {
                let seen = room.session.join("given").join(at.to_string()).join(path.file_name().unwrap_or_default());
                add!(&mut given, "--bind", &path, &seen);
                seen.into()
            }
        };
    }
    add!(&mut list, "--bind-try", &documents.join("by-app").join(&app), &documents);
    list.extend(given);
    // An old way to type into the terminal that a program was started from.
    if fs::read_to_string("/proc/sys/dev/tty/legacy_tiocsti").map_or(true, |text| text.trim() != "0") {
        list.push("--new-session".into());
    }
    let facts = fs::File::create(about.join("bwrapinfo.json")).map_err(|error| error.to_string())?;
    let _ = fs::write(about.join("info"), info);

    let mut command = Command::new(BWRAP);
    command.args(list).arg("--sync-fd").arg(ours.as_raw_fd().to_string()).arg("--info-fd").arg(facts.as_raw_fd().to_string());
    command.arg("--").args(&words);
    let mut places = OsString::from(TOOLS);
    places.push(":");
    places.push(path);
    // The usual place for choices of GNOME apps is a service that they do not reach.
    command.env("PATH", places).env("GSETTINGS_BACKEND", "keyfile").env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", room.session.join("bus").display()));
    command.env("WAYLAND_DISPLAY", "wayland-0").env("GTK_USE_PORTAL", "1").env("GDK_DEBUG", "portals").env("QT_QPA_PLATFORMTHEME", "xdgdesktopportal");
    for name in ["TMPDIR", "SSH_AUTH_SOCK", "SSH_AGENT_PID", "LABWC_PID", "WAYLAND_SOCKET", "DBUS_SYSTEM_BUS_ADDRESS"] {
        command.env_remove(name);
    }
    if program.to_string_lossy().to_lowercase().ends_with(".appimage") {
        // In a room nothing can be mounted, so it unpacks itself first.
        command.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    for file in [ours.as_raw_fd(), facts.as_raw_fd()] {
        hand_on(&mut command, file);
    }
    Err(command.exec().to_string())
}

/// universal-os-bridge --within <entry> <number of words that belong to the entry> <program> ...
pub fn main(args: &[OsString]) -> Answer<std::convert::Infallible> {
    let id = args.first().and_then(|id| id.to_str()).filter(|id| super::is_plain_id(id)).ok_or("Unknown program")?;
    let fixed = args.get(1).and_then(|count| count.to_str()?.parse().ok()).ok_or("Unknown request")?;
    begin(id, fixed, &args[2..]).inspect_err(|reason| {
        let name = id.trim_end_matches(".desktop");
        let _ = run("notify-send", &["--app-name=System Settings", "--", &format!("{name} did not start"), reason], 5);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_brings_only_its_own_folder() {
        let home = Path::new("/home/me");
        for (path, expected) in [
            ("/home/me/Downloads/a.AppImage", "/home/me/Downloads/a.AppImage"), ("/home/me/a.AppImage", "/home/me/a.AppImage"),
            ("/home/me/.local/bin/tool", "/home/me/.local/bin/tool"), ("/home/me/games/thing/bin/run", "/home/me/games/thing"),
            ("/home/me/Downloads/thing/run.py", "/home/me/Downloads/thing"), ("/home/me/bin/run", "/home/me/bin/run"),
        ] {
            assert_eq!(around(Path::new(path), home), Path::new(expected), "{path}");
        }
    }

    #[test]
    fn settings_are_found_by_name() {
        assert_eq!(names("org.gimp.GIMP.desktop", Path::new("/usr/bin/gimp-3.0")), ["gimp", "gimp-3.0", "org.gimp.gimp"]);
        assert!(names("ssh.desktop", Path::new("/usr/bin/bash")).is_empty());
        let home = std::env::temp_dir().join(format!("uos-within-names-{}", std::process::id()));
        for folder in [".config/GIMP", ".config/other", ".gimp", ".local/share/gimp", ".ssh"] {
            fs::create_dir_all(home.join(folder)).unwrap();
        }
        assert_eq!(settings_of(&home, &["gimp".into()]), [".config/GIMP", ".gimp", ".local/share/gimp"].map(|name| home.join(name)));
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_portals_get_a_name_that_they_take() {
        for id in ["gimp.desktop", "1 – a.b-c.desktop", "org.gnome.gedit.desktop"] {
            let app = app_id(id);
            let good = |part: &str| !part.is_empty() && !part.starts_with(|letter: char| letter.is_ascii_digit()) && part.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'_');
            assert!(app.split('.').count() == 3 && app.split('.').all(good) && app.len() < 200, "{app}");
        }
        assert_ne!(app_id("a-b.desktop"), app_id("a_b.desktop"));
    }

    #[test]
    fn only_real_files_are_given() {
        let here = std::env::temp_dir().join(format!("uos-within-files-{}", std::process::id()));
        fs::create_dir_all(&here).unwrap();
        fs::write(here.join("a b.txt"), "x").unwrap();
        let link = format!("file://{}/a%20b.txt", here.display());
        assert_eq!(file_in(OsStr::new("a b.txt"), &here), Some(here.join("a b.txt")));
        assert_eq!(file_in(OsStr::new(&link), Path::new("/")), Some(here.join("a b.txt")));
        for word in ["--new", "", "https://example.com/", "missing.txt"] {
            assert_eq!(file_in(OsStr::new(word), &here), None, "{word}");
        }
        fs::remove_dir_all(here).unwrap();
    }

    /// Looks at the files from inside of the room, where bubblewrap works.
    #[test]
    fn what_was_not_chosen_is_not_there() {
        let base = PathBuf::from("/var/tmp").join(format!("uos-within-room-{}", std::process::id()));
        let home = base.join("home");
        for folder in ["home/Pictures", "home/Documents", "home/.config/tool", "home/.ssh", "home/apps/tool", "private", "scratch", "session"] {
            fs::create_dir_all(base.join(folder)).unwrap();
        }
        for file in ["Pictures/a", "Documents/b", ".config/tool/c", ".ssh/d", "apps/tool/e", ".bashrc"] {
            fs::write(home.join(file), "x").unwrap();
        }
        let room = Room {
            private: base.join("private"), scratch: base.join("scratch"), session: base.join("session"), folders: vec![home.join("Pictures")],
            settings: vec![home.join(".config/tool")], itself: vec![home.join("apps/tool")], home: home.clone(),
        };
        let script = "find . -type f | sort; echo new > Pictures/n; echo y > .config/tool/c; echo z > .bashrc; echo z > apps/tool/e; ls /proc | grep -c '^[0-9]'; test -e /home && echo homes";
        let out = Command::new(BWRAP).args(room.list()).args(["--", "/bin/sh", "-c", script]).current_dir("/").output();
        let Ok(out) = works(out) else {
            fs::remove_dir_all(base).unwrap();
            assert!(std::env::var_os("CI").is_none(), "The checks have bubblewrap");
            return eprintln!("There is no bubblewrap to try this with");
        };
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(text.starts_with("./.config/tool/c\n./Pictures/a\n./apps/tool/e\n"), "{text} {}", String::from_utf8_lossy(&out.stderr));
        assert!(!text.contains("homes") && !text.contains("Documents"), "{text}");
        assert_eq!(fs::read_to_string(home.join("Pictures/n")).unwrap(), "new\n");
        assert_eq!(fs::read_to_string(home.join(".config/tool/c")).unwrap(), "y\n");
        assert_eq!((fs::read_to_string(home.join(".bashrc")).unwrap(), fs::read_to_string(home.join("apps/tool/e")).unwrap()), ("x".into(), "x".into()));
        assert_eq!(fs::read_to_string(base.join("private/.bashrc")).unwrap(), "z\n");
        assert!(room.shows(&home.join("Pictures/a")) && !room.shows(&home.join("Documents/b")) && !room.shows(&home.join(".ssh/d")));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn of_the_bus_it_gets_only_what_is_named() {
        if !Path::new(PROXY).exists() || !Path::new("/usr/bin/gdbus").exists() {
            assert!(std::env::var_os("CI").is_none(), "The checks have the proxy");
            return eprintln!("There is no proxy to try this with");
        }
        let session = PathBuf::from("/var/tmp").join(format!("uos-within-bus-{}", std::process::id()));
        let mine = session.join("mine");
        fs::create_dir_all(&mine).unwrap();
        fs::write(mine.join("info"), "[Application]\nname=a.b.c\n").unwrap();
        let real = format!("unix:path={}", session.join("real").display());
        let mut daemon = Command::new("dbus-daemon").args(["--session", "--nofork", "--address", &real]).stderr(Stdio::null()).spawn().unwrap();
        while !session.join("real").exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
        let (mut ours, theirs) = UnixStream::pair().unwrap();
        Bus { real: &real, folder: &mine, session: &session, own: vec!["org.my.App".into()] }.start(&mut ours, &theirs).unwrap();
        drop(theirs);
        let address = format!("unix:path={}", mine.join("bus").display());
        let ask = |method: &str, name: &str| {
            let method = format!("org.freedesktop.DBus.{method}");
            let place = ["call", "--address", &address, "--dest", "org.freedesktop.DBus", "--object-path", "/org/freedesktop/DBus", "--method", &method, name, "0"];
            Command::new("gdbus").args(place).output().unwrap().status.success()
        };
        assert!(ask("RequestName", "org.my.App") && ask("RequestName", "org.my.App.Window"));
        assert!(!ask("RequestName", "org.freedesktop.secrets") && !ask("StartServiceByName", "org.freedesktop.systemd1"));
        // It ends together with the program.
        drop(ours);
        std::thread::sleep(Duration::from_millis(700));
        assert!(!ask("RequestName", "org.my.App"));
        daemon.kill().unwrap();
        daemon.wait().unwrap();
        fs::remove_dir_all(session).unwrap();
    }

    /// Some computers that build this let nobody make a room.
    fn works(out: std::io::Result<std::process::Output>) -> Answer<std::process::Output> {
        let out = out.map_err(|error| error.to_string())?;
        let errors = String::from_utf8_lossy(&out.stderr).into_owned();
        let is_refused = errors.starts_with("bwrap: ") && (errors.contains("Permission") || errors.contains("permitted"));
        if out.stdout.is_empty() && is_refused { Err(errors) } else { Ok(out) }
    }
}
