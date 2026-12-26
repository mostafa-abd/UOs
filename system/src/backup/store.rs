//! One backup on a disk, and restic, the program that reads and writes it. restic keeps each piece of
//! data once, encrypts it, and never changes what is there already, so a power cut or a pulled disk
//! only loses the newest version. Everybody can open such a backup on another system with restic too.

use crate::files::why;
use crate::run::Answer;
use serde_json::Value;
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// Every version has a mark with its time, "at-1766570400". The folders for looking are named so too.
const MARK: &str = "at-";
/// Always the same, so the computer can get another name and the backup goes on.
const HOST: &str = "universal-os";

pub struct Store {
    /// "<disk>/Universal OS Backups/<name>/data"
    pub place: PathBuf,
    pub password: Option<String>,
}

/// What restic is doing now, so that it can be stopped.
static AT_WORK: Mutex<Option<u32>> = Mutex::new(None);
static STOPPED: Mutex<bool> = Mutex::new(false);

pub fn stop() {
    *STOPPED.lock().unwrap() = true;
    if let Some(id) = *AT_WORK.lock().unwrap() {
        // It removes its lock on the backup before it ends.
        unsafe { libc::kill(id as i32, libc::SIGINT) };
    }
}

pub fn begin() {
    *STOPPED.lock().unwrap() = false;
}

pub fn was_stopped() -> bool {
    *STOPPED.lock().unwrap()
}

/// The time in the mark of a version.
pub fn time_of(mark: &str) -> Option<u64> {
    mark.strip_prefix(MARK)?.parse().ok()
}

pub fn mark_of(time: u64) -> String {
    format!("{MARK}{time}")
}

/// The words of restic for people. `text` is all that it wrote about mistakes.
fn plain_reason(text: &str, code: i32) -> String {
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    match code {
        _ if has(&["no space left on device"]) => "The backup disk is full".into(),
        12 => "This password is not correct".into(),
        _ if has(&["wrong password", "no key found"]) => "This password is not correct".into(),
        _ if has(&["input/output error", "no such device", "transport endpoint"]) => "The backup disk does not respond. It is damaged, or it was disconnected".into(),
        _ if has(&["read-only file system"]) => "This disk is read only".into(),
        10 => "There is no longer a backup in this place".into(),
        11 => "Another computer uses this backup at the moment".into(),
        _ => {
            let said = |line: &str| -> Option<String> {
                let value: Value = serde_json::from_str(line).ok()?;
                let message = value["message"].as_str().or(value["error"]["message"].as_str())?;
                Some(message.trim_start_matches("Fatal: ").to_owned())
            };
            let last = text.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("It failed for an unknown reason");
            said(last).unwrap_or_else(|| last.trim_start_matches("Fatal: ").to_owned())
        }
    }
}

/// A newer restic can have dropped a feature, and stops when it is asked for one that it does not know.
fn features() -> &'static str {
    static KNOWN: OnceLock<bool> = OnceLock::new();
    // Each version of the home folder has another device number. Without this, all folders would look new.
    const WANTED: &str = "device-id-for-hardlinks";
    let known = KNOWN.get_or_init(|| crate::run::words_of("restic", &["features"], 20).contains(WANTED));
    if *known { "device-id-for-hardlinks=true" } else { "" }
}

impl Store {
    fn command(&self, args: &[&OsStr]) -> Command {
        // Whoever works at the computer comes first, for the processor and for the disk.
        let mut command = Command::new("nice");
        command.args(["-n", "19", "ionice", "-c", "3", "restic", "--json", "--repo"]).arg(&self.place);
        command.arg("--cache-dir").arg(crate::files::home().join(".cache/universal-os/backup"));
        match &self.password {
            Some(password) => command.env("RESTIC_PASSWORD", password),
            None => command.arg("--insecure-no-password"),
        };
        command.args(args).env("LC_ALL", "C.UTF-8").env("GOMAXPROCS", "2").env("RESTIC_PROGRESS_FPS", "1").env("RESTIC_FEATURES", features());
        // Shared folders of Windows break off when Go interrupts a program that writes there.
        command.env("GODEBUG", "asyncpreemptoff=1");
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        command
    }

    /// Runs restic to its end. `on_line` hears each line that it writes. The answer says whether
    /// everything could be read: some files belong to others, and then the rest is still good.
    pub fn run<Arg: AsRef<OsStr>>(&self, args: &[Arg], folder: Option<&Path>, mut on_line: impl FnMut(Value)) -> Answer<bool> {
        let args: Vec<&OsStr> = args.iter().map(AsRef::as_ref).collect();
        let mut command = self.command(&args);
        if let Some(folder) = folder {
            command.current_dir(folder);
        }
        if was_stopped() {
            return Err("It was stopped".into());
        }
        let mut child = command.spawn().map_err(|error| format!("The program for backups did not start: {error}"))?;
        *AT_WORK.lock().unwrap() = Some(child.id());
        let errors = child.stderr.take();
        let errors = std::thread::spawn(move || {
            // Thousands of files can have the same problem. The last words say why it ended.
            let mut last = VecDeque::new();
            for line in errors.into_iter().flat_map(|pipe| BufReader::new(pipe).lines().map_while(Result::ok)) {
                if last.len() == 60 {
                    last.pop_front();
                }
                last.push_back(line);
            }
            Vec::from(last).join("\n")
        });
        for line in child.stdout.take().into_iter().flat_map(|pipe| BufReader::new(pipe).lines().map_while(Result::ok)) {
            if let Ok(value) = serde_json::from_str(&line) {
                on_line(value);
            }
        }
        let status = child.wait().map_err(why);
        *AT_WORK.lock().unwrap() = None;
        let errors = errors.join().unwrap_or_default();
        match status?.code() {
            Some(0) => Ok(true),
            Some(3) => Ok(false),
            _ if was_stopped() => Err("It was stopped".into()),
            code => Err(plain_reason(&errors, code.unwrap_or(1))),
        }
    }

    pub fn make(&self) -> Answer<()> {
        fs::create_dir_all(&self.place).map_err(why)?;
        self.run(&["init"], None, |_| ()).map(drop)
    }

    /// Whether the password is right and the backup can be read.
    pub fn test(&self) -> Answer<()> {
        self.run(&["cat", "config", "--no-lock"], None, |_| ()).map(drop)
    }

    /// The times of all versions, the newest first.
    pub fn times(&self) -> Answer<Vec<u64>> {
        let mut all = Vec::new();
        self.run(&["snapshots", "--no-lock"], None, |list| all.extend(times_in(&list)))?;
        all.sort_unstable_by_key(|time| std::cmp::Reverse(*time));
        all.dedup();
        Ok(all)
    }

    /// The name that restic gave to a version.
    pub fn name_of(&self, time: u64) -> Answer<String> {
        let mut found = None;
        self.run(&["snapshots", "--no-lock", "--tag", &mark_of(time)], None, |list| {
            found = found.take().or_else(|| list[0]["id"].as_str().map(str::to_owned));
        })?;
        found.ok_or("This version no longer exists".into())
    }

    /// Keeps `folder` as it is now. What stands in the file `without` is left out.
    pub fn keep(&self, folder: &Path, without: &Path, time: u64, on_line: impl FnMut(Value)) -> Answer<bool> {
        let mark = mark_of(time);
        let without = without.to_string_lossy();
        // The folder is ".", so a version does not depend on where the home folder was.
        let args = [
            "backup", ".", "--host", HOST, "--group-by", "host", "--tag", &mark, "--exclude-file", &without,
            "--exclude-caches", "--one-file-system",
        ];
        self.run(&args, Some(folder), on_line)
    }

    /// Hourly ones for a day, daily ones for a month, weekly ones as long as there is room.
    pub fn thin(&self) -> Answer<()> {
        let args = [
            "forget", "--host", HOST, "--group-by", "host", "--keep-last", "2", "--keep-hourly", "24", "--keep-daily", "30",
            "--keep-weekly", "520",
        ];
        self.run(&args, None, |_| ()).map(drop)
    }

    /// Gives the room of forgotten versions back.
    pub fn tidy(&self) -> Answer<()> {
        self.run(&["prune", "--max-unused", "10%"], None, |_| ()).map(drop)
    }

    /// Lets the oldest versions go, a quarter of them. The last three always stay.
    pub fn make_room(&self) -> Answer<()> {
        let mut all = Vec::new();
        self.run(&["snapshots", "--no-lock"], None, |list| {
            let one = |one: &Value| Some((time_in(one)?, one["id"].as_str()?.to_owned()));
            all.extend(list.as_array().into_iter().flatten().filter_map(one));
        })?;
        all.sort_unstable();
        let count = (all.len().saturating_sub(3)).min(all.len().div_ceil(4));
        if count == 0 {
            return Err("The backup disk is full".into());
        }
        let mut args: Vec<String> = ["forget", "--prune", "--max-repack-size", "0"].map(str::to_owned).to_vec();
        args.extend(all.into_iter().take(count).map(|(_, id)| id));
        self.run(&args, None, |_| ()).map(drop)
    }

    /// Whether everything that belongs to the backup is there, and a part of it is read again.
    pub fn check(&self) -> Answer<()> {
        self.run(&["check", "--read-data-subset", "2%"], None, |_| ()).map(drop)
    }

    /// A lock stays behind when the computer lost its power. Only old ones are removed.
    pub fn unlock(&self) {
        let _ = self.run(&["unlock"], None, |_| ());
    }

    /// Shows all versions as folders, "at-<seconds>", until the child ends.
    pub fn show(&self, folder: &Path) -> Answer<Child> {
        let args = ["mount".as_ref(), folder.as_os_str(), "--path-template".as_ref(), "%t".as_ref(), "--no-lock".as_ref()];
        let mut command = self.command(&args);
        command.stdout(Stdio::null());
        let mut child = command.spawn().map_err(|error| format!("The program for backups did not start: {error}"))?;
        let device = |path: &Path| path.metadata().ok().map(|about| about.dev());
        let before = device(folder);
        for _ in 0..600 {
            if let Ok(Some(status)) = child.try_wait() {
                let mut text = String::new();
                let _ = child.stderr.take().map(|pipe| pipe.take(20_000).read_to_string(&mut text));
                return Err(plain_reason(&text, status.code().unwrap_or(1)));
            }
            if device(folder).is_some_and(|now| Some(now) != before) {
                // Nobody reads what it says from here on, and a full pipe would stop it.
                if let Some(mut pipe) = child.stderr.take() {
                    std::thread::spawn(move || std::io::copy(&mut pipe, &mut std::io::sink()));
                }
                return Ok(child);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = child.kill();
        let _ = child.wait();
        Err("The backup disk does not respond".into())
    }
}

fn time_in(version: &Value) -> Option<u64> {
    version["tags"].as_array()?.iter().find_map(|tag| time_of(tag.as_str()?))
}

fn times_in(list: &Value) -> Vec<u64> {
    list.as_array().into_iter().flatten().filter_map(time_in).collect()
}

/// A path as it stands in a list of what is left out: signs with a meaning there lose it.
pub fn pattern(path: &str) -> String {
    let mut text = String::new();
    for letter in path.chars() {
        if ['*', '?', '[', ']', '\\'].contains(&letter) {
            text.push('\\');
        }
        text.push(letter);
        if letter == '$' {
            text.push('$');
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_time_of_a_version_is_in_its_mark() {
        assert_eq!(time_of(&mark_of(1_766_570_400)), Some(1_766_570_400));
        assert_eq!(time_of("latest"), None);
        let list = json!([{ "id": "a", "tags": ["at-5"] }, { "id": "b" }, { "id": "c", "tags": ["other", "at-9"] }]);
        assert_eq!(times_in(&list), [5, 9]);
    }

    #[test]
    fn mistakes_have_words_for_people() {
        let wrong = r#"{"message_type":"exit_error","code":12,"message":"Fatal: wrong password or no key found"}"#;
        assert_eq!(plain_reason(wrong, 12), "This password is not correct");
        assert_eq!(plain_reason("write /x: no space left on device\n", 1), "The backup disk is full");
        let other = "x\n{\"message_type\":\"exit_error\",\"code\":1,\"message\":\"Fatal: odd thing\"}\n";
        assert_eq!(plain_reason(other, 1), "odd thing");
        assert_eq!(plain_reason("", 1), "It failed for an unknown reason");
    }

    #[test]
    fn a_name_is_no_pattern() {
        assert_eq!(pattern("/home/mona/A [1]*$x"), "/home/mona/A \\[1\\]\\*$$x");
    }
}
