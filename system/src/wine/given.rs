//! Files of the user for Windows programs. A program sees nothing but its own space, so it gets a
//! copy in its folder "Documents", and what it saves there goes back into the file. All other
//! files stay out of its reach.

use super::*;
use crate::alias;
use crate::defaults::types_of;
use crate::files::{existing, free, why};
use crate::{safe, text, vault};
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

/// Files that programs have open now, with the space. They are noted on the disk too, because the
/// computer can turn off before a file was brought back.
static OPEN: Mutex<Vec<(String, Given)>> = Mutex::new(Vec::new());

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
    pub(super) fn create(&self, path: &Path) -> io::Result<File> {
        let folder = path.parent().and_then(|folder| self.at(folder)).ok_or(ErrorKind::NotFound)?;
        let name = std::ffi::CString::new(path.file_name().unwrap_or_default().as_bytes())?;
        let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        let file = unsafe { libc::openat(folder.as_raw_fd(), name.as_ptr(), flags, 0o600) };
        if file < 0 { Err(io::Error::last_os_error()) } else { Ok(unsafe { File::from_raw_fd(file) }) }
    }
}

/// A file that a program works on.
#[derive(Clone, Debug, PartialEq)]
struct Given {
    /// Nothing when only the copy is known, see `noted`.
    file: PathBuf,
    copy: PathBuf,
    /// The name of the program, for a file that gets another name.
    program: String,
    /// How both were when they had the same content.
    file_was: Option<Stamp>,
    copy_was: Option<Stamp>,
    /// The copy at the last look. One that still changes is not finished.
    seen: Option<Stamp>,
    /// Whether the file is in a folder with a password.
    is_secret: bool,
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
            return Ok(Given { file: file.into(), copy, program: program.into(), file_was, copy_was, seen: None, is_secret: vault::around(file).is_some() });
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
        if self.file.as_os_str().is_empty() {
            return Err("The folder that this file belongs to is locked".into());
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
    let new = safe::beside(target);
    let mut write = || {
        let mut to = fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(&new)?;
        io::copy(&mut copy.take(LARGEST), &mut to)?;
        if let Ok(about) = target.metadata() {
            text::copy_notes(target, &to);
            // Disks from Windows know no rights.
            let _ = to.set_permissions(about.permissions());
        }
        to.sync_all()?;
        fs::rename(&new, target)
    };
    let done = write();
    match &done {
        Ok(()) => safe::settle(target.parent().unwrap_or(target)),
        Err(_) => drop(fs::remove_file(&new)),
    }
    done
}

/* ---------- The note of what is open ---------- */

fn note_file() -> PathBuf {
    home().join(".local/share/universal-os/windows-files.json")
}

/// The list for the disk. What is in a folder with a password is noted nowhere outside of it, so
/// for its files there is only the copy.
fn noted(open: &[(String, Given)]) -> Value {
    let one = |(space, given): &(String, Given)| {
        let file = if given.is_secret { Path::new("") } else { &given.file };
        json!({ "space": space, "file": file.to_str()?, "copy": given.copy.to_str()?, "program": given.program, "fileWas": given.file_was, "copyWas": given.copy_was }).into()
    };
    open.iter().filter_map(one).collect::<Vec<Value>>().into()
}

fn read_noted(text: &str) -> Vec<(String, Given)> {
    let list: Vec<Value> = serde_json::from_str(text).unwrap_or_default();
    let one = |one: &Value| {
        let text = |name: &str| one[name].as_str().map(str::to_owned);
        let stamp = |name: &str| serde_json::from_value::<Option<Stamp>>(one[name].clone()).ok().flatten();
        let file = PathBuf::from(text("file")?);
        let is_secret = file.as_os_str().is_empty();
        let given = Given { file, copy: text("copy")?.into(), program: text("program")?, file_was: stamp("fileWas"), copy_was: stamp("copyWas"), seen: None, is_secret };
        Some((text("space")?, given))
    };
    list.iter().filter_map(one).collect()
}

/// Changes the list of open files, in the memory and on the disk.
fn change(work: impl FnOnce(&mut Vec<(String, Given)>)) {
    let mut open = OPEN.lock().unwrap();
    work(&mut open);
    let done = if open.is_empty() {
        fs::remove_file(note_file()).or_else(|error| if error.kind() == ErrorKind::NotFound { Ok(()) } else { Err(error) })
    } else {
        safe::write(&note_file(), noted(&open).to_string().as_bytes(), 0o600)
    };
    if let Err(error) = done {
        eprintln!("The files of Windows programs are not noted: {error}");
    }
}

/// Brings back what programs saved shortly before the computer or the desktop ended.
pub fn resume() {
    for (name, given) in read_noted(&fs::read_to_string(note_file()).unwrap_or_default()) {
        if let Some(space) = Space::new(&name).ok().filter(|space| space.folder().is_dir()) {
            change(|open| open.push((name, given.clone())));
            watch(space, given);
        }
    }
}

/// Looks after a file until the last program in the space has ended.
fn watch(space: Space, mut given: Given) {
    std::thread::spawn(move || {
        let mut told = None;
        loop {
            std::thread::sleep(PAUSE);
            // Whoever removes the program brings the file back at once, see finish().
            let known = OPEN.lock().unwrap().iter().find(|(name, one)| *name == space.name && one.copy == given.copy).map(|(_, one)| one.clone());
            let Some(known) = known else { break };
            given = Given { seen: given.seen, ..known };
            let is_last = !space.is_running();
            let Some(drive) = space.drive() else { break };
            let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let was = given.copy_was;
            let looked = given.look(&drive, is_last);
            if given.copy_was != was {
                change(|open| {
                    if let Some((_, known)) = open.iter_mut().find(|(name, one)| *name == space.name && one.copy == given.copy) {
                        known.clone_from(&given);
                    }
                });
            }
            match looked {
                Ok(Some(new)) => tell(json!({ "given": { "program": given.program, "beside": name(&new) } })),
                Ok(None) => (),
                Err(reason) if is_last || told != given.seen => {
                    told = given.seen;
                    tell(json!({ "given": { "program": given.program, "failed": name(if given.file.as_os_str().is_empty() { &given.copy } else { &given.file }), "reason": reason } }));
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
        change(|open| open.retain(|(name, one)| *name != space.name || one.copy != given.copy));
    });
}

/// Brings back everything that the programs of a space saved, before the space is deleted. They have
/// ended. When a file cannot be brought back, the space is its only place.
pub(super) fn finish(space: &Space) -> Answer<()> {
    let Some(drive) = space.drive() else { return Ok(()) };
    let mut done = Ok(());
    change(|open| done = finish_in(open, &space.name, &drive));
    done
}

fn finish_in(open: &mut Vec<(String, Given)>, space: &str, drive: &Drive) -> Answer<()> {
    let mut done = Ok(());
    open.retain_mut(|(name, given)| {
        if name != space {
            return true;
        }
        match given.look(drive, true) {
            Err(reason) => {
                let name = given.copy.file_name().unwrap_or_default().to_string_lossy();
                done = Err(format!("“{name}” could not be saved: {reason}"));
                true
            }
            Ok(new) => {
                if let Some(new) = new {
                    tell(json!({ "given": { "program": given.program, "beside": new.file_name().unwrap_or_default().to_string_lossy() } }));
                }
                if given.is_saved(drive) {
                    drive.delete(&given.copy);
                }
                false
            }
        }
    });
    done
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
    let known = OPEN.lock().unwrap().iter().find(|(name, one)| *name == space.name && one.file == file).map(|(_, one)| one.copy.clone());
    if let Some(copy) = known {
        return Ok(answer(&copy, true));
    }
    let given = Given::new(&drive, &file, &program.name)?;
    // Before the program starts: from now on the copy can be the only new version.
    change(|open| open.push((space.name.clone(), given.clone())));
    let started = launch_with(id, Some(windows_path(&given.copy)));
    if started.is_err() {
        drive.delete(&given.copy);
        change(|open| open.retain(|(name, one)| *name != space.name || one.copy != given.copy));
    }
    let done = answer(&given.copy, started?["running"] == true);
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

    #[test]
    fn two_files_of_one_folder_are_brought_back_at_once() {
        let (base, _) = base("two");
        let work = |name: &'static str, letter: u8| {
            let base = base.clone();
            std::thread::spawn(move || {
                let (from, to) = (base.join(format!("wine/{name}")), base.join(format!("mine/{name}")));
                fs::write(&from, vec![letter; 300_000]).unwrap();
                let (mut wrong, mut failed) = (0, 0);
                for _ in 0..150 {
                    fs::write(&to, "old").unwrap();
                    let done = bring(&mut File::open(&from).unwrap(), &to);
                    std::thread::sleep(Duration::from_millis(3));
                    let now = fs::read(&to).unwrap();
                    failed += usize::from(done.is_err());
                    wrong += usize::from(done.is_ok() && now != vec![letter; 300_000]);
                }
                (wrong, failed)
            })
        };
        let (a, b) = (work("a.txt", b'a'), work("b.txt", b'b'));
        let (a, b) = (a.join().unwrap(), b.join().unwrap());
        let _ = fs::remove_dir_all(&base);
        assert_eq!((a, b), ((0, 0), (0, 0)), "files with the content of the other one, and failures");
    }

    #[test]
    fn a_file_keeps_its_tags_when_it_is_brought_back() {
        let (base, drive) = base("tags");
        let file = base.join("mine/Plan.txt");
        fs::write(&file, "one").unwrap();
        // The disk of the test may have no place for notes.
        if crate::attributes::write(&file, crate::attributes::COMMENT, "mine").is_ok() {
            let mut given = Given::new(&drive, &file, "Pad").unwrap();
            fs::write(base.join("wine/drive_c").join(&given.copy), "two").unwrap();
            assert_eq!(given.look(&drive, true), Ok(None));
            assert_eq!(fs::read_to_string(&file).unwrap(), "two");
            assert_eq!(crate::attributes::read(&file, crate::attributes::COMMENT).as_deref(), Some("mine"));
        }
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn what_was_open_when_the_computer_ended_is_finished_later() {
        let (base, drive) = base("later");
        let (file, secret) = (base.join("mine/Plan.txt"), base.join("mine/Secret.txt"));
        fs::write(&file, "one").unwrap();
        fs::write(&secret, "one").unwrap();
        let mut open: Vec<_> = [&file, &secret].map(|file| ("pad".to_owned(), Given::new(&drive, file, "Pad").unwrap())).into();
        open[1].1.is_secret = true;
        for (_, given) in &open {
            fs::write(base.join("wine/drive_c").join(&given.copy), "saved at the end").unwrap();
        }
        let text = noted(&open).to_string();
        assert!(!text.contains(secret.to_str().unwrap()), "the place of a file with a password is not noted");
        let mut again = read_noted(&text);
        assert_eq!(again[0], open[0]);
        assert_eq!(again[0].1.look(&drive, true), Ok(None));
        assert_eq!(fs::read_to_string(&file).unwrap(), "saved at the end");
        assert!(again[1].1.look(&drive, true).is_err() && !again[1].1.is_saved(&drive), "the copy stays");
        assert_eq!(fs::read_to_string(&secret).unwrap(), "one");
        assert!(read_noted("").is_empty() && read_noted("{ half").is_empty() && read_noted("[1, {}]").is_empty());
        fs::remove_dir_all(base).unwrap();
    }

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
    fn nothing_that_was_saved_leaves_with_the_program() {
        let (base, drive) = base("finish");
        let (file, secret) = (base.join("mine/Plan.txt"), base.join("mine/Secret.txt"));
        fs::write(&file, "one").unwrap();
        fs::write(&secret, "one").unwrap();
        let given = |file: &Path| Given::new(&drive, file, "Pad").unwrap();
        let mut open = vec![("pad".to_owned(), given(&file)), ("other".to_owned(), given(&file))];
        let copy = base.join("wine/drive_c").join(&open[0].1.copy);
        fs::write(&copy, "saved a moment ago").unwrap();
        assert_eq!(finish_in(&mut open, "pad", &drive), Ok(()));
        assert_eq!(fs::read_to_string(&file).unwrap(), "saved a moment ago");
        assert!(!copy.exists() && open.len() == 1 && open[0].0 == "other");
        // Its folder is locked, so the copy is all there is.
        let mut open = vec![("pad".to_owned(), given(&secret))];
        open[0].1.file = PathBuf::new();
        let copy = base.join("wine/drive_c").join(&open[0].1.copy);
        fs::write(&copy, "saved a moment ago").unwrap();
        assert!(finish_in(&mut open, "pad", &drive).unwrap_err().contains("Secret.txt"));
        assert!(copy.exists() && open.len() == 1);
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
