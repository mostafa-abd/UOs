//! Files of the user for Windows programs. A program sees nothing but its own space, so it gets a
//! copy in its folder "Documents", and what it saves there goes back into the file. All other
//! files stay out of its reach.

use super::*;
use crate::alias;
use crate::defaults::types_of;
use crate::files::{existing, free, why};
use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::time::SystemTime;

/// Copying more than this would take longer than anybody waits for a program.
const LARGEST: u64 = 2_000_000_000;
const PAUSE: Duration = Duration::from_secs(2);
/// Our entries for Windows programs begin like this, followed by the id of the program.
pub const ENTRY: &str = "universal-os-win-";

/// When a file was written last, and its size.
type Stamp = (i64, i64, u64);

/// Files that programs have open now: the space, the file and its copy.
static OPEN: Mutex<Vec<(String, PathBuf, PathBuf)>> = Mutex::new(Vec::new());

fn stamp(file: &File) -> Option<Stamp> {
    file.metadata().ok().map(|about| (about.mtime(), about.mtime_nsec(), about.len()))
}

fn stamp_at(path: &Path) -> Option<Stamp> {
    path.metadata().ok().map(|about| (about.mtime(), about.mtime_nsec(), about.len()))
}

/// Windows does not allow all letters in names.
fn windows_name(name: &str) -> String {
    let plain: String = name.chars().map(|letter| if letter.is_control() || "<>:\"/\\|?*".contains(letter) { '_' } else { letter }).collect();
    match plain.trim_end_matches([' ', '.']) {
        "" => "File".into(),
        name => name.into(),
    }
}

impl Drive {
    fn own_documents(&self) -> Option<PathBuf> {
        let users = self.users().into_iter().filter(|user| user != Path::new("users/Public"));
        users.map(|user| user.join("Documents")).find(|folder| self.at(folder).is_some_and(|open| open.metadata().is_ok_and(|about| about.is_dir())))
    }

    /// Makes a new file. A link that a program put in its place is not followed.
    fn create(&self, path: &Path) -> io::Result<File> {
        let folder = path.parent().and_then(|folder| self.at(folder)).ok_or(ErrorKind::NotFound)?;
        let name = std::ffi::CString::new(path.file_name().unwrap_or_default().as_bytes())?;
        let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        let file = unsafe { libc::openat(folder.as_raw_fd(), name.as_ptr(), flags, 0o600) };
        if file < 0 { Err(io::Error::last_os_error()) } else { Ok(unsafe { File::from_raw_fd(file) }) }
    }
}

/// A file that a program works on.
struct Given {
    file: PathBuf,
    copy: PathBuf,
    /// The name of the program, for a file that gets another name.
    program: String,
    /// How both were when they had the same content.
    file_was: Option<Stamp>,
    copy_was: Option<Stamp>,
    /// The copy at the last look. One that still changes is not finished.
    seen: Option<Stamp>,
}

impl Given {
    fn new(drive: &Drive, file: &Path, program: &str) -> Answer<Self> {
        let mut from = File::open(file).map_err(why)?;
        let about = from.metadata().map_err(why)?;
        if about.len() > LARGEST {
            return Err("This file is too large for a Windows program. It would require a copy of it".into());
        }
        let folder = drive.own_documents().ok_or("The space of this program is damaged")?;
        let name = windows_name(&file.file_name().unwrap_or_default().to_string_lossy());
        for name in names(&name).take(1000) {
            let copy = folder.join(name);
            let mut to = match drive.create(&copy) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                made => made.map_err(why)?,
            };
            if let Err(error) = io::copy(&mut from, &mut to) {
                drive.delete(&copy);
                return Err(why(error));
            }
            let (file_was, copy_was) = (stamp(&from), stamp(&to));
            return Ok(Given { file: file.into(), copy, program: program.into(), file_was, copy_was, seen: None });
        }
        Err("There are too many files with this name".into())
    }

    /// Brings back what the program saved since the last time. When the file was changed from
    /// somewhere else too, both stay, and the answer is the new one.
    fn look(&mut self, drive: &Drive, is_last: bool) -> Answer<Option<PathBuf>> {
        let Some(mut copy) = drive.file(&self.copy) else { return Ok(None) };
        let now = stamp(&copy);
        let is_quiet = is_last || self.seen == now;
        self.seen = now;
        if now == self.copy_was || !is_quiet {
            return Ok(None);
        }
        let is_same = stamp_at(&self.file).is_some() && stamp_at(&self.file) == self.file_was;
        let target = if is_same { self.file.clone() } else { self.beside() };
        // After a failure the next look tries it again.
        bring(&mut copy, &target).map_err(why)?;
        self.copy_was = now;
        self.file_was = stamp_at(&target);
        self.file.clone_from(&target);
        Ok((!is_same).then_some(target))
    }

    /// "Plan.txt" becomes "Plan (Notepad++).txt".
    fn beside(&self) -> PathBuf {
        let name = self.file.file_name().unwrap_or_default().to_string_lossy();
        let (base, end) = match name.rfind('.') {
            Some(at) if at > 0 => name.split_at(at),
            _ => (&*name, ""),
        };
        let program: String = self.program.chars().filter(|letter| *letter != '/').take(60).collect();
        free(self.file.parent().unwrap_or(Path::new("/")), &format!("{base} ({program}){end}"))
    }

    fn is_saved(&self, drive: &Drive) -> bool {
        drive.file(&self.copy).is_some_and(|copy| stamp(&copy) == self.copy_was)
    }
}

/// Replaces a file at once with what is in the copy.
fn bring(copy: &mut File, target: &Path) -> io::Result<()> {
    if copy.metadata()?.len() > LARGEST {
        return Err(ErrorKind::FileTooLarge.into());
    }
    let new = target.with_file_name(format!(".universal-os-{}.new", std::process::id()));
    let _ = fs::remove_file(&new);
    let mut write = || {
        let mut to = fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(&new)?;
        io::copy(&mut copy.take(LARGEST), &mut to)?;
        if let Ok(about) = target.metadata() {
            // Disks from Windows know no rights.
            let _ = to.set_permissions(about.permissions());
        }
        to.sync_all()?;
        fs::rename(&new, target)
    };
    let done = write();
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done
}

/// Looks after a file until the last program in the space has ended.
fn watch(space: Space, mut given: Given) {
    std::thread::spawn(move || {
        let mut told = None;
        loop {
            std::thread::sleep(PAUSE);
            let is_last = !space.is_running();
            let Some(drive) = space.drive() else { break };
            let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            match given.look(&drive, is_last) {
                Ok(Some(new)) => tell(json!({ "given": { "program": given.program, "beside": name(&new) } })),
                Ok(None) => (),
                Err(reason) if is_last || told != given.seen => {
                    told = given.seen;
                    tell(json!({ "given": { "program": given.program, "failed": name(&given.file), "reason": reason } }));
                }
                Err(_) => (),
            }
            if is_last {
                // What could not be brought back stays in the space, where the program finds it.
                if given.is_saved(&drive) {
                    drive.delete(&given.copy);
                }
                break;
            }
        }
        OPEN.lock().unwrap().retain(|(name, _, copy)| *name != space.name || *copy != given.copy);
    });
}

/// Starts a program with a file. One that runs already cannot be told about it from outside, but
/// it finds the file in its folder "Documents", under the name in the answer.
pub fn open(id: &str, path: &str) -> Answer<Value> {
    let space = Space::of(id)?;
    let file = existing(path)?;
    if !file.is_file() {
        return Err("A Windows program can only be given a file".into());
    }
    let program = read_programs(&space).into_iter().find(|program| program.id == id).ok_or("This program is no longer installed")?;
    let drive = space.drive().ok_or("The space of this program is damaged")?;
    let answer = |copy: &Path, running: bool| json!({ "running": running, "name": copy.file_name().unwrap_or_default().to_string_lossy() });
    let known = OPEN.lock().unwrap().iter().find(|(name, open, _)| *name == space.name && *open == file).map(|(_, _, copy)| copy.clone());
    if let Some(copy) = known {
        return Ok(answer(&copy, true));
    }
    let given = Given::new(&drive, &file, &program.name)?;
    let started = launch_with(id, Some(windows_path(&given.copy)));
    if started.is_err() {
        drive.delete(&given.copy);
    }
    let done = answer(&given.copy, started?["running"] == true);
    OPEN.lock().unwrap().push((space.name.clone(), file, given.copy.clone()));
    watch(space, given);
    Ok(done)
}

/* ---------- Entries, so that a program can be the default for its files ---------- */

/// The classes in a part of the registry: ".npp" leads to a name, and that name to a command.
fn classes(text: &str, all: &mut HashMap<String, String>) {
    const CLASSES: &str = "[Software\\\\Classes\\\\";
    let mut now = None;
    for line in text.lines() {
        if line.starts_with('[') {
            let name = line.strip_prefix(CLASSES).and_then(|rest| rest.split_once(']')).map(|(name, _)| name.replace("\\\\", "\\").to_lowercase());
            now = name.filter(|name| name.starts_with('.') || name.ends_with("\\shell\\open\\command"));
        } else if let (Some(name), Some(value)) = (&now, line.strip_prefix("@=")) {
            let value = value.strip_prefix("str(2):").unwrap_or(value);
            let value = value.strip_prefix('"').and_then(|value| value.strip_suffix('"')).unwrap_or(value);
            all.insert(name.clone(), value.replace("\\\"", "\"").replace("\\\\", "\\"));
        }
    }
}

/// The ends of names that a program has said to open, such as "npp".
fn ends_of(classes: &HashMap<String, String>, program: &Program) -> Vec<String> {
    let exe = program.exe.to_lowercase();
    let opens = |name: &String| {
        let command = classes.get(&format!("{}\\shell\\open\\command", name.to_lowercase()));
        command.is_some_and(|command| split_arguments(command).first().is_some_and(|first| first.to_lowercase() == exe))
    };
    let mut ends: Vec<String> = classes.iter().filter(|(end, name)| end.starts_with('.') && opens(name)).map(|(end, _)| end[1..].to_owned()).collect();
    ends.retain(|end| (1..=20).contains(&end.len()) && end.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"-_+".contains(&letter)));
    ends.sort();
    ends.truncate(200);
    ends
}

fn entry(program: &Program, types: &[String]) -> String {
    let types: String = types.iter().map(|kind| format!("{kind};")).collect();
    alias::entry(&program.id, &program.name, "--open-with", "%F") + &format!("MimeType={types}\nNoDisplay=true\n")
}

/// Keeps one entry for every program, also for other programs that ask what opens a file.
pub fn note() {
    let folder = home().join(".local/share/applications");
    let _ = fs::create_dir_all(&folder);
    let written = |path: &Path| path.metadata().and_then(|about| about.modified()).ok();
    let mut wanted = HashSet::new();
    for space in used_spaces() {
        let wine = File::open(space.wine()).map(|root| Drive { root });
        let parts = ["system.reg", "user.reg"].map(|name| wine.as_ref().ok().and_then(|wine| wine.file(Path::new(name))));
        let changes = parts.iter().flatten().filter_map(|part| part.metadata().ok()?.modified().ok());
        let changed: Option<SystemTime> = changes.chain(written(&space.folder().join("about.json"))).max();
        let files: Vec<(Program, PathBuf)> = read_programs(&space).into_iter().map(|program| {
            let name = format!("universal-os-{}.desktop", program.id);
            wanted.insert(name.clone());
            (program, folder.join(name))
        }).collect();
        if files.iter().all(|(_, file)| written(file) >= changed) {
            continue;
        }
        let mut known = HashMap::new();
        for part in parts.into_iter().flatten() {
            let mut bytes = Vec::new();
            let _ = part.take(40_000_000).read_to_end(&mut bytes);
            classes(&String::from_utf8_lossy(&bytes), &mut known);
        }
        for (program, file) in files {
            let _ = traces::replace(&file, &entry(&program, &types_of(&ends_of(&known, &program))));
        }
    }
    for old in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = old.file_name().to_string_lossy().into_owned();
        if name.starts_with(ENTRY) && name.ends_with(".desktop") && !wanted.contains(&name) {
            let _ = fs::remove_file(old.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(name: &str) -> (PathBuf, Drive) {
        let base = std::env::temp_dir().join(format!("universal-os-given-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        for folder in ["wine/drive_c/users/Public/Documents", "wine/drive_c/users/me/Documents", "mine"] {
            fs::create_dir_all(base.join(folder)).unwrap();
        }
        let drive = Drive::open(&base.join("wine")).unwrap();
        (base, drive)
    }

    #[test]
    fn what_a_program_saves_goes_back_into_the_file() {
        let (base, drive) = base("back");
        let file = base.join("mine/Plan: A.txt");
        fs::write(&file, "one").unwrap();
        fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o600)).unwrap();
        let mut given = Given::new(&drive, &file, "Pad").unwrap();
        assert_eq!(given.copy, Path::new("users/me/Documents/Plan_ A.txt"));
        assert_eq!(given.look(&drive, false), Ok(None));
        let copy = base.join("wine/drive_c").join(&given.copy);
        fs::write(&copy, "one and two").unwrap();
        // It may still be writing, so the first look only remembers it.
        given.look(&drive, false).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "one");
        assert!(!given.is_saved(&drive));
        given.look(&drive, false).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "one and two");
        assert_eq!(file.metadata().unwrap().mode() & 0o777, 0o600);
        assert!(given.is_saved(&drive));
        assert_eq!(fs::read_dir(base.join("mine")).unwrap().count(), 1);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_file_that_changed_meanwhile_is_not_overwritten() {
        let (base, drive) = base("both");
        let file = base.join("mine/Plan.txt");
        fs::write(&file, "one").unwrap();
        let mut given = Given::new(&drive, &file, "A/B").unwrap();
        fs::write(&file, "changed by me").unwrap();
        fs::write(base.join("wine/drive_c").join(&given.copy), "changed by the program").unwrap();
        let new = given.look(&drive, true).unwrap().unwrap();
        assert_eq!(new, base.join("mine/Plan (AB).txt"));
        assert_eq!(fs::read_to_string(&file).unwrap(), "changed by me");
        assert_eq!(fs::read_to_string(new).unwrap(), "changed by the program");
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_program_cannot_lead_us_to_other_files() {
        let (base, drive) = base("links");
        let secret = base.join("mine/secret.txt");
        fs::write(&secret, "secret").unwrap();
        let documents = base.join("wine/drive_c/users/me/Documents");
        std::os::unix::fs::symlink(&secret, documents.join("Plan.txt")).unwrap();
        let file = base.join("mine/Plan.txt");
        fs::write(&file, "plan").unwrap();
        let mut given = Given::new(&drive, &file, "Pad").unwrap();
        assert_eq!(given.copy.file_name().unwrap(), "Plan 2.txt");
        // The copy itself becomes a link to a secret, which must not land in the file.
        fs::remove_file(documents.join("Plan 2.txt")).unwrap();
        std::os::unix::fs::symlink(&secret, documents.join("Plan 2.txt")).unwrap();
        assert_eq!(given.look(&drive, true), Ok(None));
        assert_eq!((fs::read_to_string(&file).unwrap(), fs::read_to_string(&secret).unwrap()), ("plan".into(), "secret".into()));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_registry_says_what_a_program_opens() {
        let text = "WINE REGISTRY Version 2\n\n[Software\\\\Classes\\\\.npp] 1700000000 12\n#time=1d\n@=\"Pad_file\"\n\n[Software\\\\Classes\\\\.txt] 1\n@=\"txtfile\"\n\n[Software\\\\Classes\\\\Pad_file\\\\shell\\\\open\\\\command] 1\n@=\"\\\"C:\\\\Program Files\\\\Pad\\\\pad.exe\\\" \\\"%1\\\"\"\n\n[Software\\\\Classes\\\\txtfile\\\\shell\\\\open\\\\command] 1\n@=str(2):\"%SystemRoot%\\\\notepad.exe %1\"\n";
        let mut known = HashMap::new();
        classes(text, &mut known);
        let mut program = Program::new("Pad", Path::new("Program Files/Pad/Pad.exe"));
        program.id = "win-pad".into();
        assert_eq!(ends_of(&known, &program), ["npp"]);
        let text = entry(&program, &["text/plain".into()]);
        assert!(text.contains("Exec=/usr/libexec/universal-os/bridge --open-with win-pad %F\n") && text.contains("MimeType=text/plain;\n"));
        let entry = crate::entries::read(&text).unwrap();
        assert!(entry.takes && entry.is_quiet && entry.own.as_deref() == Some("win-pad"));
    }
}
