//! Starts Android. What the container gets to see of this computer is decided here and nowhere
//! else: its data, the screen and the sound of the user. All of them are put below folders that
//! only root can change, so they cannot become something else on the way.

use crate::android_facts::RUNNING;
use crate::folder::Folder;
use crate::run::{run, Answer};
use crate::socket::USER_ID;
use std::ffi::CString;
use std::fs::{self, DirBuilder, File};
use std::io;
use std::os::unix::fs::{chown, DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

const SERVICE: &str = "waydroid-container.service";
/// The data of apps. It lies next to the homes, so an update that is taken back leaves it alone.
/// Only root may enter it.
pub const STORE: &str = "/home/.universal-os-android";
/// What Android calls /data.
pub const DATA: &str = "/home/.universal-os-android/data";
/// The user "system" of Android, to whom /data belongs there.
const ANDROID_SYSTEM: u32 = 1000;

/* ---------- The user ---------- */

#[derive(Debug, PartialEq)]
pub struct User {
    name: String,
    group: u32,
    pub home: PathBuf,
}

fn user_in(users: &str) -> Option<User> {
    users.lines().find_map(|line| {
        let parts: Vec<&str> = line.split(':').collect();
        let is_user = parts.get(2)?.parse() == Ok(USER_ID);
        let home = parts.get(5).filter(|home| is_user && home.starts_with('/'))?;
        Some(User { name: parts[0].to_owned(), group: parts[3].parse().ok()?, home: home.into() })
    })
}

pub fn user() -> Answer<User> {
    let users = fs::read_to_string("/etc/passwd").unwrap_or_default();
    user_in(&users).ok_or_else(|| "The user of this computer was not found".into())
}

/* ---------- Places that only root can change ---------- */

/// Fails if anybody but root could put something else in the place of this folder.
fn check_owner(folder: &Path) -> Answer<()> {
    for part in folder.ancestors() {
        let about = part.symlink_metadata().map_err(|error| format!("{}: {error}", part.display()))?;
        if !about.is_dir() || about.uid() != 0 || about.mode() & 0o022 != 0 {
            return Err(format!("Android was not started, because {} does not belong exclusively to the system", part.display()));
        }
    }
    Ok(())
}

/// Makes a folder that only root may enter.
fn make_private(folder: &Path) -> Answer<()> {
    match DirBuilder::new().mode(0o700).create(folder) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error.to_string()),
        _ => {}
    }
    check_owner(folder)?;
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).map_err(|error| error.to_string())
}

fn make_data(store: &Path, data: &Path) -> Answer<()> {
    make_private(store)?;
    if data.symlink_metadata().is_err() {
        fs::create_dir(data)
            .and_then(|()| chown(data, Some(ANDROID_SYSTEM), Some(ANDROID_SYSTEM)))
            .and_then(|()| fs::set_permissions(data, fs::Permissions::from_mode(0o771)))
            .map_err(|error| error.to_string())?;
    }
    let is_folder = data.symlink_metadata().is_ok_and(|about| about.is_dir());
    is_folder.then_some(()).ok_or_else(|| "The data of Android is damaged".into())
}

/// Shows one file under a second name, until it is taken away again.
fn bind(from: &Path, to: &Path) -> Answer<()> {
    let name = |path: &Path| CString::new(path.as_os_str().as_encoded_bytes()).map_err(|error| error.to_string());
    let (from, to) = (name(from)?, name(to)?);
    let result = unsafe { libc::mount(from.as_ptr(), to.as_ptr(), std::ptr::null(), libc::MS_BIND, std::ptr::null()) };
    if result == 0 { Ok(()) } else { Err(io::Error::last_os_error().to_string()) }
}

fn unbind(place: &Path) {
    let Ok(name) = CString::new(place.as_os_str().as_encoded_bytes()) else { return };
    while unsafe { libc::umount2(name.as_ptr(), libc::MNT_DETACH | libc::UMOUNT_NOFOLLOW) } == 0 {}
}

/// Puts the screen and the sound of the user into the place of this start.
fn make_place(place: &Path, runtime: &Path, user: u32) -> Answer<()> {
    make_private(place)?;
    make_private(&place.join("pulse"))?;
    let folder = Folder::open(runtime, ".").ok_or("No one is using the desktop at the moment")?;
    // The compositor takes the first free number.
    let screen = (0..10).find_map(|number| folder.socket(&format!("wayland-{number}"), user));
    let (_screen, path) = screen.ok_or("The screen of the desktop was not found")?;
    let target = place.join("wayland-0");
    File::create_new(&target).map_err(|error| error.to_string())?;
    bind(&path, &target)?;
    // Without sound an empty file stays there, because the container expects something.
    let target = place.join("pulse/native");
    File::create_new(&target).map_err(|error| error.to_string())?;
    match Folder::open(runtime, "pulse").and_then(|folder| folder.socket("native", user)) {
        Some((_sound, path)) => bind(&path, &target),
        None => Ok(()),
    }
}

fn clear(place: &Path) -> Answer<()> {
    unbind(&place.join("wayland-0"));
    unbind(&place.join("pulse/native"));
    match fs::remove_dir_all(place) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(format!("Android did not stop completely: {error}")),
        _ => Ok(()),
    }
}

/* ---------- Starting and stopping ---------- */

/// What Waydroid wants to know about a session. `service` is the process of its own service: it
/// gets a signal when Android ends by itself.
fn session(user: &User, service: u32) -> Vec<(&'static str, String)> {
    let home = user.home.display();
    vec![
        ("user_name", user.name.clone()),
        ("user_id", USER_ID.to_string()),
        ("group_id", user.group.to_string()),
        ("host_user", home.to_string()),
        ("pid", service.to_string()),
        ("xdg_data_home", format!("{home}/.local/share")),
        ("xdg_runtime_dir", RUNNING.to_owned()),
        ("wayland_display", "wayland-0".to_owned()),
        ("pulse_runtime_path", format!("{RUNNING}/pulse")),
        ("state", "STOPPED".to_owned()),
        ("lcd_density", "0".to_owned()),
        ("background_start", "true".to_owned()),
        ("waydroid_user_state", STORE.to_owned()),
        ("waydroid_data", DATA.to_owned()),
    ]
}

fn call(member: &str, values: &[&str]) -> Answer<()> {
    let call = ["--system", "--auto-start=no", "--timeout=120", "call", "id.waydro.Container", "/ContainerManager"];
    run("busctl", &[&call[..], &["id.waydro.ContainerManager", member], values].concat(), 130).map(|_| ())
}

fn bring_up() -> Answer<()> {
    let user = user()?;
    make_data(Path::new(STORE), Path::new(DATA))?;
    make_place(Path::new(RUNNING), &Path::new("/run/user").join(USER_ID.to_string()), USER_ID)?;
    run("systemctl", &["start", SERVICE], 100)?;
    let service = run("systemctl", &["show", "--property=MainPID", "--value", SERVICE], 10)?;
    let service = service.trim().parse().ok().filter(|number| *number > 1).ok_or("The service of Waydroid did not start")?;
    let session = session(&user, service);
    let count = session.len().to_string();
    let mut values = vec!["a{ss}", count.as_str()];
    values.extend(session.iter().flat_map(|(key, value)| [*key, value.as_str()]));
    call("Start", &values).map_err(|reason| {
        eprintln!("Waydroid did not start Android: {reason}");
        "Android did not start. Restart the computer and try again".into()
    })
}

/// Returns when the container runs. Android inside it needs longer.
pub fn start() -> Answer<()> {
    if Path::new(RUNNING).exists() {
        return Err("Android is already running".into());
    }
    let result = bring_up();
    if result.is_err() {
        let _ = stop();
    }
    result
}

/// Wakes Android up, which may sleep while nobody touches it.
pub fn wake() -> Answer<()> {
    call("Unfreeze", &[]).map_err(|_| "Android is not running".into())
}

/// Stops everything inside where it is, until `wake`.
pub fn rest() -> Answer<()> {
    call("Freeze", &[]).map_err(|_| "Android is not running".into())
}

/// Also takes the network of Android away, and tells what the user started to end.
pub fn stop() -> Answer<()> {
    run("systemctl", &["stop", SERVICE], 100)?;
    clear(Path::new(RUNNING))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;

    const USERS: &str = "root:x:0:0:root:/root:/bin/bash\nlive:x:1000:1001:,,,:/home/live:/bin/bash\n";

    /// A folder of its own for a test, or nothing where the test is not root.
    fn as_root(name: &str) -> Option<PathBuf> {
        if unsafe { libc::geteuid() } != 0 {
            return None;
        }
        let base = PathBuf::from(format!("/var/lib/universal-os-test-{name}-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        Some(base)
    }

    #[test]
    fn only_the_user_of_the_desktop_counts() {
        assert_eq!(user_in(USERS), Some(User { name: "live".into(), group: 1001, home: "/home/live".into() }));
        assert_eq!(user_in("root:x:0:0:root:/root:/bin/bash\n"), None);
        assert_eq!(user_in("odd:x:1000:1000::relative:/bin/sh\n"), None);
    }

    #[test]
    fn every_path_of_a_session_is_ours() {
        let session = session(&user_in(USERS).unwrap(), 77);
        let value = |key: &str| session.iter().find(|(name, _)| *name == key).unwrap().1.as_str();
        // These are the ones that the container service opens as root.
        assert_eq!(value("waydroid_data"), DATA);
        assert_eq!(value("xdg_runtime_dir"), RUNNING);
        assert_eq!(value("wayland_display"), "wayland-0");
        assert!(value("pulse_runtime_path").starts_with(RUNNING));
        assert!(DATA.starts_with(STORE) && !DATA.contains("/live/"));
        assert_eq!((value("user_id"), value("group_id"), value("pid")), ("1000", "1001", "77"));
    }

    #[test]
    fn a_place_that_others_can_change_is_refused() {
        assert_eq!(check_owner(Path::new("/usr")), Ok(()));
        assert!(check_owner(Path::new("/tmp")).unwrap_err().contains("/tmp"));
        assert!(check_owner(Path::new("/proc/self")).is_err(), "a link");
        assert!(check_owner(Path::new("/missing")).is_err());
        let Some(base) = as_root("owner") else { return };
        fs::create_dir_all(base.join("theirs/ours")).unwrap();
        assert_eq!(check_owner(&base.join("theirs/ours")), Ok(()));
        chown(base.join("theirs"), Some(1000), Some(1000)).unwrap();
        assert!(check_owner(&base.join("theirs/ours")).is_err());
        assert!(make_private(&base.join("theirs/ours")).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_data_is_only_for_root_and_android() {
        let Some(base) = as_root("data") else { return };
        let (store, data) = (base.join("store"), base.join("store/data"));
        for _ in 0..2 {
            assert_eq!(make_data(&store, &data), Ok(()));
            assert_eq!(fs::metadata(&store).unwrap().mode() & 0o777, 0o700);
            let about = fs::metadata(&data).unwrap();
            assert_eq!((about.uid(), about.mode() & 0o777), (ANDROID_SYSTEM, 0o771));
        }
        fs::remove_dir(&data).unwrap();
        symlink("/etc", &data).unwrap();
        assert!(make_data(&store, &data).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn only_real_sockets_of_the_user_reach_the_container() {
        let Some(base) = as_root("place") else { return };
        let (place, runtime) = (base.join("place"), base.join("runtime"));
        fs::create_dir(&runtime).unwrap();
        assert!(make_place(&place, &runtime, 1000).unwrap_err().contains("screen"));
        clear(&place).unwrap();

        // A link, a folder and a socket of somebody else are not the screen.
        symlink("/etc", runtime.join("wayland-0")).unwrap();
        fs::create_dir(runtime.join("wayland-1")).unwrap();
        let _root = UnixListener::bind(runtime.join("wayland-2")).unwrap();
        assert!(make_place(&place, &runtime, 1000).unwrap_err().contains("screen"));
        clear(&place).unwrap();

        let _screen = UnixListener::bind(runtime.join("wayland-3")).unwrap();
        chown(runtime.join("wayland-3"), Some(1000), Some(1000)).unwrap();
        // The folder of the sound leads away, so there is no sound.
        symlink("/etc", runtime.join("pulse")).unwrap();
        make_place(&place, &runtime, 1000).unwrap();
        let screen = fs::metadata(runtime.join("wayland-3")).unwrap();
        // What the name in the folder of the user becomes later changes nothing.
        fs::remove_file(runtime.join("wayland-3")).unwrap();
        symlink("/etc", runtime.join("wayland-3")).unwrap();
        assert_eq!(fs::symlink_metadata(place.join("wayland-0")).unwrap().ino(), screen.ino());
        assert!(fs::symlink_metadata(place.join("pulse/native")).unwrap().is_file());
        clear(&place).unwrap();
        assert!(!place.exists() && clear(&place).is_ok());
        fs::remove_dir_all(base).unwrap();
    }
}
