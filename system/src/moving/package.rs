//! The package that the move from Windows leaves: a folder "Universal OS Move" on any open disk. It
//! comes from another computer, so nothing in it is trusted: no path may lead out of its folder,
//! links are refused, and each file is compared with its checksum before anything uses it.

use crate::disks;
use crate::files::{home, why};
use crate::run::Answer;
use ring::digest::{Context, SHA256};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};

pub const FOLDER: &str = "Universal OS Move";
const LIST: &str = "move.json";
const SUMS: &str = "files.sha256";
/// Far more than any list of programs and folders takes.
const LARGEST_LIST: u64 = 64 << 20;
const LARGEST_SUMS: u64 = 2 << 30;

/// A path inside a folder, or nothing when it could lead somewhere else.
pub fn safe(relative: &str) -> Option<PathBuf> {
    let path = Path::new(relative);
    let is_good = !relative.is_empty() && !relative.contains(['\0', '\\']) && path.components().all(|part| matches!(part, Component::Normal(_)));
    is_good.then(|| path.components().collect())
}

/// The place in the home folder that "~/Downloads" means.
pub fn at_home(to: &str) -> Option<PathBuf> {
    safe(to.strip_prefix("~/")?)
}

/// The parts of "C:\Users\Name\Downloads" after the letter of the drive.
pub fn windows_parts(path: &str) -> Option<(char, Vec<String>)> {
    let mut letters = path.chars();
    let drive = letters.next().filter(char::is_ascii_alphabetic)?.to_ascii_uppercase();
    let rest = letters.as_str().strip_prefix(':')?;
    let parts: Vec<String> = rest.split(['\\', '/']).filter(|part| !part.is_empty()).map(str::to_owned).collect();
    let is_good = parts.iter().all(|part| part != "." && part != ".." && !part.contains(['\0', ':']));
    is_good.then_some((drive, parts))
}

/// Whether a place is inside another one, or the same. Windows does not tell capital letters apart.
pub fn is_in(inner: &[String], outer: &[String]) -> bool {
    inner.len() >= outer.len() && inner.iter().zip(outer).all(|(a, b)| a.to_lowercase() == b.to_lowercase())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub kind: String,
    /// Where it was in Windows.
    pub from: String,
    /// Where it belongs here, below the home folder.
    pub to: Option<PathBuf>,
    /// Where it is in the package. Without it, it is still on a drive of Windows: on another one than
    /// that of Windows, or it opens an account and was left out of the package for that.
    pub inside: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub data: bool,
    pub way: String,
    pub target: String,
    pub parts: Vec<Part>,
    pub sign_in: Option<PathBuf>,
    pub expect: String,
    pub why: String,
}

#[derive(Clone, Debug)]
pub struct Kept {
    pub from: String,
    pub keep: bool,
    pub bytes: u64,
    pub count: u64,
    pub to: Option<PathBuf>,
    pub inside: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Package {
    pub root: PathBuf,
    pub made: String,
    pub trial: bool,
    pub drive: char,
    pub serial: String,
    pub user: String,
    pub files: Vec<Kept>,
    pub programs: Vec<Program>,
    /// What Windows could not copy, and what belongs to no program here.
    pub lost: Vec<String>,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().chars().filter(|letter| !letter.is_control()).take(400).collect()
}

const NOT_SAFE: &str = "This package is damaged or was changed. Nothing from it was used";

/// A path in one of the folders of the package, or nothing when there is none.
fn inside(value: &Value, folder: &str) -> Answer<Option<PathBuf>> {
    let path = value.as_str().filter(|path| !path.is_empty());
    path.map(|path| safe(path).filter(|path| path.starts_with(folder) && path != Path::new(folder)).ok_or_else(|| NOT_SAFE.to_owned())).transpose()
}

fn read_part(value: &Value) -> Answer<Part> {
    let to = value["to"].as_str().filter(|to| !to.is_empty());
    let kind = text(&value["kind"]);
    if !["data", "program", "registry"].contains(&kind.as_str()) {
        return Err(NOT_SAFE.into());
    }
    let from = value["from"].as_str().unwrap_or_default().to_owned();
    if kind != "registry" {
        windows_parts(&from).ok_or(NOT_SAFE)?;
    }
    Ok(Part {
        kind,
        from,
        to: to.map(|to| at_home(to).ok_or(NOT_SAFE)).transpose()?,
        inside: inside(&value["in"], "data")?,
    })
}

fn read_program(value: &Value) -> Answer<Program> {
    let id = text(&value["id"]);
    let good = |letter: u8| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-';
    if id.is_empty() || id.len() > 60 || id.starts_with('-') || !id.bytes().all(good) {
        return Err(NOT_SAFE.into());
    }
    let sign_in = inside(&value["signin"], "signin")?;
    let data = value["data"] == true;
    let mut parts = value["parts"].as_array().into_iter().flatten().map(read_part).collect::<Answer<Vec<_>>>()?;
    // Without its data, only the program itself comes along.
    parts.retain(|part| data || part.kind == "program");
    Ok(Program {
        name: Some(text(&value["name"])).filter(|name| !name.is_empty()).unwrap_or_else(|| id.clone()),
        id,
        data,
        way: text(&value["way"]),
        target: text(&value["target"]),
        parts,
        sign_in: sign_in.filter(|_| data),
        expect: text(&value["expect"]),
        why: text(&value["why"]),
    })
}

fn read_kept(value: &Value) -> Answer<Kept> {
    let from = value["from"].as_str().unwrap_or_default().to_owned();
    windows_parts(&from).ok_or(NOT_SAFE)?;
    let keep = value["keep"] != false;
    // Files on other drives stay where they are and have no place here.
    let to = value["to"].as_str().filter(|to| !to.is_empty());
    Ok(Kept {
        from,
        keep,
        bytes: value["bytes"].as_u64().unwrap_or(0),
        count: value["count"].as_u64().unwrap_or(0),
        to: to.map(|to| at_home(to).ok_or(NOT_SAFE)).transpose()?,
        inside: if value["place"] == "package" { inside(&value["in"], "files")? } else { None },
    })
}

/// Opens a file that is no link, and only when it is a file.
pub fn open_plain(path: &Path) -> std::io::Result<File> {
    let file = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)?;
    if file.metadata()?.is_file() { Ok(file) } else { Err(std::io::Error::other("This is not a file")) }
}

fn read_small(path: &Path, largest: u64) -> Answer<String> {
    let mut all = String::new();
    let file = open_plain(path).map_err(why)?;
    if file.metadata().map_err(why)?.len() > largest {
        return Err(NOT_SAFE.into());
    }
    file.take(largest).read_to_string(&mut all).map_err(|_| NOT_SAFE)?;
    Ok(all)
}

fn parse(root: &Path, list: &str) -> Answer<Package> {
    // Windows PowerShell writes a mark at the start of a file.
    let all: Value = serde_json::from_str(list.trim_start_matches('\u{feff}')).map_err(|_| NOT_SAFE)?;
    match all["version"].as_u64() {
        Some(1) => {}
        Some(_) => return Err("This package was created by a newer version. Please update Universal OS first".into()),
        None => return Err(NOT_SAFE.into()),
    }
    let mut programs = Vec::new();
    for value in all["programs"].as_array().into_iter().flatten().filter(|value| value["keep"] != false) {
        let program = read_program(value)?;
        if programs.iter().any(|other: &Program| other.id == program.id) {
            return Err(NOT_SAFE.into());
        }
        programs.push(program);
    }
    // What opens an account was never copied, and some files could not be read in Windows. They go from
    // the old drive to their place, if that is there.
    let mut lost = Vec::new();
    for value in all["left"].as_array().into_iter().flatten() {
        let Some((from, parts)) = value["from"].as_str().and_then(|from| Some((from, windows_parts(from)?.1))) else { continue };
        let part = |to: PathBuf| Part { kind: "data".into(), from: from.to_owned(), to: Some(to), inside: None };
        if let Some(to) = value["to"].as_str() {
            let to = at_home(to).ok_or(NOT_SAFE)?;
            if let Some(program) = programs.iter_mut().find(|program| value["program"] == program.id.as_str() && program.data) {
                program.parts.push(part(to));
            }
            continue;
        }
        // What a link leads to is in the list by itself.
        if text(&value["why"]).starts_with("a link") {
            continue;
        }
        let place = programs.iter().enumerate().find_map(|(at, program)| {
            program.parts.iter().filter(|part| part.inside.is_some()).find_map(|part| {
                let outer = windows_parts(&part.from)?.1;
                let to = part.to.as_ref().filter(|_| is_in(&parts, &outer))?;
                Some((at, parts[outer.len()..].iter().fold(to.clone(), |to, name| to.join(name))))
            })
        });
        match place {
            Some((at, to)) => programs[at].parts.push(part(to)),
            None => lost.push(from.to_owned()),
        }
    }
    let serial = text(&all["from"]["serial"]).to_ascii_uppercase().replace('-', "");
    Ok(Package {
        root: root.to_owned(),
        made: text(&all["made"]),
        trial: all["trial"] == true,
        drive: text(&all["from"]["drive"]).chars().next().filter(char::is_ascii_alphabetic).unwrap_or('C').to_ascii_uppercase(),
        serial: Some(serial).filter(|serial| serial.bytes().all(|letter| letter.is_ascii_hexdigit())).unwrap_or_default(),
        user: all["from"]["user"].as_str().unwrap_or_default().to_owned(),
        files: all["files"].as_array().into_iter().flatten().map(read_kept).collect::<Answer<_>>()?,
        programs,
        lost,
    })
}

/// The checksum of each file, by its path in the package.
pub type Sums = BTreeMap<PathBuf, String>;

pub fn parse_sums(list: &str) -> Answer<Sums> {
    let mut sums = Sums::new();
    for line in list.trim_start_matches('\u{feff}').lines().filter(|line| !line.is_empty()) {
        let (sum, path) = line.split_at_checked(64).ok_or(NOT_SAFE)?;
        let path = path.strip_prefix("  ").and_then(safe).ok_or(NOT_SAFE)?;
        if !sum.bytes().all(|letter| letter.is_ascii_hexdigit()) || sums.insert(path, sum.to_ascii_lowercase()).is_some() {
            return Err(NOT_SAFE.into());
        }
    }
    Ok(sums)
}

/// Every file below a folder, with its path from `root`. Stops at the first link.
pub fn walk(root: &Path, start: &Path) -> Answer<Vec<(PathBuf, u64)>> {
    let mut found = Vec::new();
    let mut open = vec![start.to_owned()];
    while let Some(relative) = open.pop() {
        for entry in fs::read_dir(root.join(&relative)).map_err(why)? {
            let entry = entry.map_err(why)?;
            let (path, about) = (relative.join(entry.file_name()), entry.metadata().map_err(why)?);
            if about.is_dir() {
                open.push(path);
            } else if about.is_file() {
                found.push((path, about.len()));
            } else {
                return Err(format!("This folder contains a link, and links are not followed: {}", path.display()));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The same for a part that can also be one file.
pub fn files_at(root: &Path, part: &Path) -> Answer<Vec<(PathBuf, u64)>> {
    let about = root.join(part).symlink_metadata().map_err(why)?;
    if about.is_file() { Ok(vec![(part.to_owned(), about.len())]) } else { walk(root, part) }
}

pub fn sum_of(mut file: impl Read, mut on_bytes: impl FnMut(u64)) -> std::io::Result<String> {
    let mut sum = Context::new(&SHA256);
    let mut room = vec![0; 1 << 18];
    loop {
        let size = file.read(&mut room)?;
        if size == 0 {
            return Ok(crate::sealed::hex(sum.finish().as_ref()));
        }
        sum.update(&room[..size]);
        on_bytes(size as u64);
    }
}

impl Package {
    pub fn open(root: &Path) -> Answer<Self> {
        // The folder itself could be a link to anywhere.
        if !root.symlink_metadata().map_err(why)?.is_dir() {
            return Err(NOT_SAFE.into());
        }
        parse(root, &read_small(&root.join(LIST), LARGEST_LIST)?)
    }

    pub fn sums(&self) -> Answer<Sums> {
        parse_sums(&read_small(&self.root.join(SUMS), LARGEST_SUMS)?)
    }

    /// The same package again after a restart, also when its disk has another place now.
    pub fn mark(&self) -> String {
        let mut sum = Context::new(&SHA256);
        for part in [&self.made, &self.serial, &self.user] {
            sum.update(part.as_bytes());
            sum.update(b"\0");
        }
        crate::sealed::hex(&sum.finish().as_ref()[..12])
    }

    /// Whether what is there is what the list says, by names alone. Fast, so it comes first.
    pub fn check_names(&self) -> Answer<(usize, u64)> {
        let sums = self.sums()?;
        let there = walk(&self.root, Path::new(""))?;
        let own = |path: &Path| path == Path::new(LIST) || path == Path::new(SUMS);
        if let Some((path, _)) = there.iter().find(|(path, _)| !own(path) && !sums.contains_key(path)) {
            return Err(format!("This file does not belong to the package: {}", path.display()));
        }
        let names: std::collections::HashSet<&PathBuf> = there.iter().map(|(path, _)| path).collect();
        if let Some(path) = sums.keys().find(|path| !names.contains(path)) {
            return Err(format!("This file of the package is missing: {}", path.display()));
        }
        Ok((sums.len(), there.iter().map(|(_, size)| size).sum()))
    }

    /// Reads every file and compares it. Everything is compared again while it is put in place.
    pub fn check(&self, mut tell: impl FnMut(u64, u64)) -> Answer<usize> {
        let (_, all) = self.check_names()?;
        let sums = self.sums()?;
        let mut done = 0;
        for (path, wanted) in &sums {
            let file = open_plain(&self.root.join(path)).map_err(why)?;
            let sum = sum_of(file, |size| {
                done += size;
                tell(done, all);
            });
            if sum.map_err(why)? != *wanted {
                return Err(format!("This file of the package is damaged: {}", path.display()));
            }
        }
        Ok(sums.len())
    }

    pub fn view(&self) -> Value {
        let size = |part: &Path| files_at(&self.root, part).map_or(0, |files| files.iter().map(|(_, size)| size).sum::<u64>());
        let programs = self.programs.iter().map(|program| {
            json!({
                "id": program.id, "name": program.name, "data": program.data, "way": program.way, "target": program.target,
                "signin": program.sign_in.is_some(), "expect": program.expect, "why": program.why,
                "bytes": program.parts.iter().filter_map(|part| part.inside.as_deref()).map(size).sum::<u64>(),
            })
        });
        let files = self.files.iter().filter(|file| file.keep).map(|file| {
            let to = file.to.as_ref().map(|to| format!("~/{}", to.display()));
            json!({ "from": file.from, "to": to, "bytes": file.bytes, "count": file.count, "place": if file.inside.is_some() { "package" } else { "stays" } })
        });
        json!({
            "place": self.root, "made": self.made, "trial": self.trial, "mark": self.mark(),
            "from": { "drive": self.drive.to_string(), "serial": self.serial },
            "programs": programs.collect::<Vec<_>>(), "files": files.collect::<Vec<_>>(),
        })
    }
}

/* ---------- Finding it ---------- */

/// "\040" is a space in the lists of the kernel.
fn plain(name: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = name.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let number = (*first == b'\\').then(|| after.get(..3)).flatten();
        let number = number.and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok());
        bytes.push(number.unwrap_or(*first));
        rest = if number.is_some() { &after[3..] } else { after };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Where real disks are open, out of /proc/self/mountinfo.
pub fn places(mounts: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for line in mounts.lines() {
        let Some((before, after)) = line.split_once(" - ") else { continue };
        let (Some(place), Some(from)) = (before.split(' ').nth(4), after.split(' ').nth(1)) else { continue };
        let place = PathBuf::from(plain(place));
        if from.starts_with("/dev/") && !found.contains(&place) {
            found.push(place);
        }
    }
    found
}

/// The folder of a package below one of these places. The first good one counts.
fn look(places: impl IntoIterator<Item = PathBuf>) -> Answer<Option<Package>> {
    let mut problem = None;
    for root in places.into_iter().map(|place| place.join(FOLDER)) {
        if root.join(LIST).symlink_metadata().is_err() {
            continue;
        }
        match Package::open(&root) {
            Ok(package) => return Ok(Some(package)),
            Err(reason) => problem = Some(reason),
        }
    }
    problem.map_or(Ok(None), Err)
}

pub fn find() -> Answer<Option<Package>> {
    let outside = disks::roots().into_iter().map(|(_, place)| place);
    let mounts = places(&fs::read_to_string("/proc/self/mountinfo").unwrap_or_default());
    look([super::kept::old_place(), home(), home().join("Downloads")].into_iter().chain(outside).chain(mounts))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    pub struct Made(pub PathBuf);

    impl Drop for Made {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    impl Made {
        /// A folder of its own, with a package of these files in it.
        pub fn new(name: &str, list: &Value, files: &[(&str, &str)]) -> Self {
            let made = Made(std::env::temp_dir().join(format!("uos-move-{name}-{}", std::process::id())));
            let _ = fs::remove_dir_all(&made.0);
            fs::create_dir_all(made.package()).unwrap();
            let mut sums = String::new();
            for (path, content) in files {
                let full = made.package().join(path);
                fs::create_dir_all(full.parent().unwrap()).unwrap();
                fs::write(full, content).unwrap();
                sums += &format!("{}  {path}\n", sum_of(content.as_bytes(), |_| ()).unwrap());
            }
            fs::write(made.package().join(SUMS), sums).unwrap();
            fs::write(made.package().join(LIST), list.to_string()).unwrap();
            made
        }

        pub fn package(&self) -> PathBuf {
            self.0.join(FOLDER)
        }

        pub fn home(&self) -> PathBuf {
            let home = self.0.join("home");
            fs::create_dir_all(&home).unwrap();
            home
        }
    }

    fn list() -> Value {
        json!({
            "version": 1, "made": "2026-01-01T00:00:00Z", "trial": true, "from": { "drive": "C", "serial": "aabb-ccdd", "user": "C:\\Users\\Sam" },
            "left": [{ "from": "C:\\Users\\Sam\\key", "why": "opens an account", "program": "vlc", "to": "~/.key" }, { "from": "C:\\x", "why": "a link" }],
            "files": [{ "from": "C:\\Users\\Sam\\Downloads", "keep": true, "bytes": 3, "count": 1, "to": "~/Downloads", "place": "stays" }],
            "programs": [
                { "id": "vlc", "name": "VLC", "keep": true, "data": true, "way": "linux", "parts": [{ "kind": "data", "from": "C:\\x", "to": "~/.config/vlc", "in": "data/vlc/1" }] },
                { "id": "other", "keep": false }
            ]
        })
    }

    #[test]
    fn paths_never_lead_out() {
        assert_eq!(safe("data/a b/ü.txt"), Some(PathBuf::from("data/a b/ü.txt")));
        for bad in ["", "/etc/passwd", "../a", "a/../../b", "a\\b", ".", "a\0b"] {
            assert_eq!(safe(bad), None, "{bad}");
        }
        assert_eq!(at_home("~/Downloads"), Some("Downloads".into()));
        assert!(at_home("/Downloads").is_none() && at_home("~/../x").is_none() && at_home("~root/x").is_none());
        assert_eq!(windows_parts("c:\\Users\\A b"), Some(('C', vec!["Users".into(), "A b".into()])));
        assert!(windows_parts("C:\\a\\..\\b").is_none() && windows_parts("\\\\server\\x").is_none() && windows_parts("C:\\a:b").is_none());
    }

    #[test]
    fn a_package_is_found_and_read() {
        let made = Made::new("read", &list(), &[("data/vlc/1/vlcrc", "a=1")]);
        let package = look([made.0.join("nothing"), made.0.clone()]).unwrap().unwrap();
        assert_eq!((package.serial.as_str(), package.drive, package.trial), ("AABBCCDD", 'C', true));
        assert_eq!(package.programs.len(), 1);
        assert_eq!(package.programs[0].parts[0].to, Some(".config/vlc".into()));
        assert_eq!(package.programs[0].parts[1], Part { kind: "data".into(), from: "C:\\Users\\Sam\\key".into(), to: Some(".key".into()), inside: None });
        assert_eq!(package.check(|_, _| ()).unwrap(), 1);
        assert_eq!(package.view()["programs"][0]["bytes"], 3);
        assert_eq!(package.mark(), Package::open(&made.package()).unwrap().mark());
        assert!(look([made.0.join("nothing")]).unwrap().is_none());
    }

    #[test]
    fn what_windows_could_not_copy_is_known() {
        let mut all = list();
        all["left"] = json!([
            { "from": "c:\\X\\in\\open.db", "why": "could not be read" }, { "from": "C:\\Users\\Sam\\Downloads\\big", "why": "could not be read" },
            { "from": "C:\\x\\to", "why": "a link to another place" }, { "from": "HKCU\\Software\\X", "why": "could not be read" }
        ]);
        let made = Made::new("lost", &all, &[]);
        let package = Package::open(&made.package()).unwrap();
        assert_eq!(package.programs[0].parts.len(), 2);
        assert_eq!((&package.programs[0].parts[1].to, &package.programs[0].parts[1].inside), (&Some(".config/vlc/in/open.db".into()), &None));
        assert_eq!(package.lost, ["C:\\Users\\Sam\\Downloads\\big"]);
    }

    #[test]
    fn a_changed_package_is_refused() {
        let made = Made::new("changed", &list(), &[("data/vlc/1/vlcrc", "a=1"), ("data/vlc/1/more", "b")]);
        let package = Package::open(&made.package()).unwrap();
        let file = made.package().join("data/vlc/1/vlcrc");
        fs::write(&file, "a=2").unwrap();
        assert!(package.check(|_, _| ()).unwrap_err().contains("damaged"));
        fs::remove_file(&file).unwrap();
        assert!(package.check(|_, _| ()).unwrap_err().contains("missing"));
        symlink("/etc/passwd", &file).unwrap();
        assert!(package.check(|_, _| ()).unwrap_err().contains("link"));
        fs::write(made.package().join("extra"), "x").unwrap();
        fs::remove_file(&file).unwrap();
        fs::write(&file, "a=1").unwrap();
        assert!(package.check(|_, _| ()).unwrap_err().contains("does not belong"));
    }

    #[test]
    fn a_list_that_leads_out_is_refused() {
        let made = Made::new("bad", &list(), &[]);
        let refused = |change: &dyn Fn(&mut Value)| {
            let mut all = list();
            change(&mut all);
            parse(&made.package(), &all.to_string()).is_err()
        };
        assert!(!refused(&|_| ()));
        assert!(refused(&|all| all["version"] = 2.into()));
        assert!(refused(&|all| all["programs"][0]["parts"][0]["to"] = "~/../x".into()));
        assert!(refused(&|all| all["programs"][0]["parts"][0]["in"] = "signin/x".into()));
        assert!(refused(&|all| all["programs"][0]["parts"][0]["in"] = "data/../../x".into()));
        assert!(refused(&|all| all["programs"][0]["id"] = "../vlc".into()));
        assert!(refused(&|all| all["programs"][0]["signin"] = "/etc/x".into()));
        assert!(refused(&|all| all["programs"][1] = all["programs"][0].clone()));
        assert!(refused(&|all| all["files"][0]["to"] = "/etc".into()));
        assert!(refused(&|all| all["left"][0]["to"] = "~/../../etc/x".into()));
        assert!(parse_sums("abc  x").is_err() && parse_sums(&format!("{}  ../x", "a".repeat(64))).is_err());
        assert!(parse_sums(&format!("\u{feff}{}  x\r\n", "A".repeat(64))).is_ok_and(|sums| sums.len() == 1));
    }

    #[test]
    fn open_disks_are_read_from_the_kernel() {
        let mounts = "36 25 8:3 / /media/live/My\\040Disk ro,nosuid - ntfs3 /dev/sda3 ro\n\
                      37 25 0:5 / /proc rw - proc proc rw\n38 25 7:0 / /run/x rw - fuseblk /dev/loop0 ro\nbad line\n";
        assert_eq!(places(mounts), [PathBuf::from("/media/live/My Disk"), PathBuf::from("/run/x")]);
    }
}
