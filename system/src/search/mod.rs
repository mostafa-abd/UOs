//! Looks for files while somebody waits for them, and does nothing at any other time: there is no
//! index and no program in the background. First all names are looked at, which takes no longer
//! than listing the folders, then the insides of the files, the newest first. The search gives
//! way to everything else on the computer.

pub mod fold;
mod query;
mod sheet;
pub mod words;
pub mod zip;

use crate::disks;
use crate::files;
use crate::run::Answer;
use crate::vault;
use fold::Fold;
use query::{Query, Verdict};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// What was found is told in handfuls, so that the page is not busy with it.
const HANDFUL: usize = 60;
const PAUSE: Duration = Duration::from_millis(120);
/// More files than this are not opened in one search.
const MOST_OPENED: usize = 60_000;

struct Running {
    stop: Arc<AtomicBool>,
    places: Vec<PathBuf>,
}

static RUNNING: Mutex<Option<HashMap<u64, Running>>> = Mutex::new(None);

pub fn stop(id: u64) -> Answer<Value> {
    if let Some(one) = RUNNING.lock().unwrap().get_or_insert_default().remove(&id) {
        one.stop.store(true, Ordering::Relaxed);
    }
    Ok(Value::Null)
}

/// A place where a search begins: how the page calls it and where it is.
struct Start {
    page: String,
    path: PathBuf,
}

/// The folder that is asked for, or everything: the home folder and the disks that are plugged in.
fn starts(folder: &Value) -> Answer<Vec<Start>> {
    if let Some(page) = folder.as_str() {
        let path = files::listable(page)?;
        if vault::is_locked(&path) {
            return Err(vault::CLOSED.into());
        }
        return Ok(vec![Start { path, page: page.to_owned() }]);
    }
    let mut all = vec![Start { path: files::listable("")?, page: String::new() }];
    // Phones and servers are far away. They are searched when one looks in them.
    let disks = disks::roots().into_iter().filter(|(id, _)| *id < disks::FAR);
    all.extend(disks.map(|(id, path)| Start { page: format!("/disk:{id}"), path }));
    Ok(all)
}

/// This thread and what it starts only get what nobody else needs.
pub fn give_way() {
    unsafe {
        libc::setpriority(0, 0, 10);
        // The lowest of the usual classes for the disk: IOPRIO_WHO_PROCESS, best effort, 7.
        libc::syscall(libc::SYS_ioprio_set, 1, 0, (2 << 13) | 7);
    }
}

struct Found<'a> {
    id: u64,
    most: usize,
    count: usize,
    waiting: Vec<Value>,
    told: Instant,
    tell: &'a (dyn Fn(Value) + Sync),
}

impl Found<'_> {
    /// Returns whether there is room for more.
    fn add(&mut self, path: &Path, page: String) -> bool {
        if self.count >= self.most {
            return false;
        }
        if let Some(mut item) = files::describe(path) {
            item["path"] = page.into();
            self.count += 1;
            self.waiting.push(item);
        }
        self.flush(self.waiting.len() >= HANDFUL);
        true
    }

    fn flush(&mut self, now: bool) {
        if !self.waiting.is_empty() && (now || self.told.elapsed() > PAUSE) {
            (self.tell)(json!({ "id": self.id, "items": std::mem::take(&mut self.waiting) }));
            self.told = Instant::now();
        }
    }
}

/// A file whose inside is looked at after all names.
struct Candidate {
    path: PathBuf,
    page: String,
    size: u64,
    time: SystemTime,
}

/// Folders that hold copies and thrown away things, and those with a password. A closed one only
/// has encrypted files, and an open one looks like another disk, so it is searched when one looks
/// in it.
fn is_left_out(folder: &Path) -> bool {
    [".cache", "Trash", ".Trash", "node_modules", ".git"].iter().any(|name| folder.file_name().is_some_and(|own| own == *name))
        || files::is_private(folder)
        || vault::is_locked(folder)
}

/// Looks at all names below a place, folder after folder, the near ones first.
fn walk(start: &Start, query: &Query, fold: &Fold, skip: &[&str], stop: &AtomicBool, found: &mut Found, later: &mut Vec<Candidate>) -> bool {
    let Ok(disk) = start.path.metadata().map(|about| about.dev()) else { return true };
    let mut folders = VecDeque::from([(start.path.clone(), start.page.clone())]);
    while let Some((folder, page)) = folders.pop_front() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            if stop.load(Ordering::Relaxed) {
                return false;
            }
            let (Ok(kind), Ok(name)) = (entry.file_type(), entry.file_name().into_string()) else { continue };
            if (name.starts_with('.') && !query.hidden) || kind.is_symlink() || !(kind.is_dir() || kind.is_file()) {
                continue;
            }
            let path = entry.path();
            if kind.is_dir() && !query.hidden && vault::hide::is_hidden(&path) {
                continue;
            }
            let own = if page.is_empty() { name.clone() } else { format!("{page}/{name}") };
            let verdict = query.judge(&name, kind.is_dir(), fold);
            if verdict != Verdict::No {
                let about = if verdict == Verdict::Maybe || query.needs_facts() { entry.metadata().ok() } else { None };
                let fits = !query.needs_facts() || about.as_ref().is_some_and(|about| query.fits(&path, about));
                match (verdict, about) {
                    (Verdict::Name, _) if fits && !found.add(&path, own.clone()) => return false,
                    (Verdict::Maybe, Some(about)) if fits && later.len() < MOST_OPENED => later.push(Candidate {
                        path: path.clone(),
                        page: own.clone(),
                        size: about.len(),
                        time: about.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    }),
                    _ => {}
                }
            }
            // Another disk inside this one is a place of its own.
            if kind.is_dir() && !is_left_out(&path) && !skip.contains(&own.as_str()) && entry.metadata().is_ok_and(|about| about.dev() == disk) {
                folders.push_back((path, own));
            }
        }
        found.flush(false);
    }
    true
}

/// Looks into the files, some at the same time.
fn open_all(files: &[Candidate], query: &Query, fold: &Fold, stop: &AtomicBool, found: &Mutex<&mut Found>) -> bool {
    let next = AtomicUsize::new(0);
    let is_full = AtomicBool::new(false);
    let hands = std::thread::available_parallelism().map_or(1, |cores| (cores.get() / 2).clamp(1, 4));
    std::thread::scope(|scope| {
        for _ in 0..hands {
            scope.spawn(|| {
                give_way();
                while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if stop.load(Ordering::Relaxed) || is_full.load(Ordering::Relaxed) {
                        return;
                    }
                    let name = file.path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
                    let fits = kept::read(file, fold, stop).is_some_and(|text| query.fits_text(name, &text, fold));
                    let mut found = found.lock().unwrap();
                    if fits && !found.add(&file.path, file.page.clone()) {
                        is_full.store(true, Ordering::Relaxed);
                    }
                    found.flush(false);
                }
            });
        }
    });
    !is_full.load(Ordering::Relaxed)
}

/// The words of documents that were read just now. Somebody who types reads the same files again
/// with every letter. They are only kept in the memory, and only for a short time.
mod kept {
    use super::{words, Candidate, Duration, Fold, HashMap, Instant, Mutex, Path, PathBuf, SystemTime};
    use crate::reader;
    use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec};
    use std::sync::atomic::AtomicBool;

    const MOST: usize = 24 << 20;
    const TIME: Duration = Duration::from_secs(150);

    struct Text {
        time: SystemTime,
        size: u64,
        packed: Option<Vec<u8>>,
    }
    #[derive(Default)]
    struct All {
        texts: HashMap<PathBuf, Text>,
        room: usize,
        used: Option<Instant>,
        is_watched: bool,
    }
    static ALL: Mutex<Option<All>> = Mutex::new(None);

    /// Plain text is read again as fast as it is unpacked, so it is not kept.
    fn is_slow(reader: words::Reader) -> bool {
        matches!(reader, words::Reader::Pdf | words::Reader::Zip)
    }

    pub fn read(file: &Candidate, fold: &Fold, stop: &AtomicBool) -> Option<String> {
        let end = super::query::end_of(file.path.file_name()?.to_str()?);
        let read = || reader::words(&file.path, file.size, &end, stop).map(|text| fold.text(&text));
        if !is_slow(words::reader(&end)?) {
            return read();
        }
        let known = ALL.lock().unwrap().get_or_insert_default().texts.get(&file.path).filter(|text| (text.time, text.size) == (file.time, file.size)).map(|text| text.packed.clone());
        if let Some(packed) = known {
            return String::from_utf8(decompress_to_vec(&packed?).ok()?).ok();
        }
        let text = read();
        keep(file, text.as_deref(), stop);
        text
    }

    fn room_of(packed: &Option<Vec<u8>>) -> usize {
        packed.as_ref().map_or(0, Vec::len) + 200
    }

    fn keep(file: &Candidate, text: Option<&str>, stop: &AtomicBool) {
        let packed = text.map(|text| compress_to_vec(text.as_bytes(), 1));
        let mut all = ALL.lock().unwrap();
        // Looked at now, so that nothing comes after its folder has closed.
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let all = all.get_or_insert_default();
        let room = room_of(&packed);
        if all.room + room > MOST {
            return;
        }
        all.room += room;
        all.used = Some(Instant::now());
        all.texts.insert(file.path.clone(), Text { time: file.time, size: file.size, packed });
        if !std::mem::replace(&mut all.is_watched, true) {
            std::thread::spawn(forget_later);
        }
    }

    fn forget_later() {
        loop {
            std::thread::sleep(TIME);
            let mut all = ALL.lock().unwrap();
            if all.as_ref().and_then(|all| all.used).is_none_or(|used| used.elapsed() >= TIME) {
                *all = None;
                break;
            }
        }
        // Gives the room back to the computer.
        #[cfg(target_env = "gnu")]
        unsafe {
            libc::malloc_trim(0);
        }
    }

    pub fn forget_below(folder: &Path) {
        if let Some(all) = ALL.lock().unwrap().as_mut() {
            all.texts.retain(|path, _| !path.starts_with(folder));
            all.room = all.texts.values().map(|text| room_of(&text.packed)).sum();
        }
    }

    #[cfg(test)]
    pub fn is_known(file: &Path) -> bool {
        ALL.lock().unwrap().as_ref().is_some_and(|all| all.texts.contains_key(file))
    }

    pub fn is_used_now() {
        if let Some(all) = ALL.lock().unwrap().as_mut() {
            all.used = Some(Instant::now());
        }
    }
}

/// Ends every search in a folder with a password, because it would keep the folder from closing.
pub fn stop_below(folder: &Path) {
    for one in RUNNING.lock().unwrap().get_or_insert_default().values() {
        if one.places.iter().any(|place| place.starts_with(folder)) {
            one.stop.store(true, Ordering::Relaxed);
        }
    }
}

/// Forgets what was in the files of a folder with a password when it has closed.
pub fn forget_below(folder: &Path) {
    stop_below(folder);
    kept::forget_below(folder);
}

/// Searches until everything was looked at, and tells what it finds on the way.
pub fn start(id: u64, spec: &Value, tell: &(dyn Fn(Value) + Sync)) -> Answer<Value> {
    let fold = Fold::new();
    let query = Query::read(spec, &fold)?;
    let starts = starts(&spec["in"])?;
    let stopped = Arc::new(AtomicBool::new(false));
    let places = starts.iter().map(|start| start.path.clone()).collect();
    RUNNING.lock().unwrap().get_or_insert_default().insert(id, Running { stop: Arc::clone(&stopped), places });
    give_way();
    kept::is_used_now();

    let most = spec["most"].as_u64().unwrap_or(500).clamp(1, 5000) as usize;
    let mut found = Found { id, most, count: 0, waiting: Vec::new(), told: Instant::now(), tell };
    let mut later = Vec::new();
    // Folders that the user leaves out of a search of everything.
    let skip: Vec<&str> = spec["skip"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut is_all = starts.iter().all(|start| walk(start, &query, &fold, &skip, &stopped, &mut found, &mut later));
    if is_all && !later.is_empty() {
        found.flush(true);
        later.sort_by_key(|file| std::cmp::Reverse(file.time));
        is_all = open_all(&later, &query, &fold, &stopped, &Mutex::new(&mut found));
    }
    // The page has stopped it when it is not there any more, and waits for nothing then.
    if RUNNING.lock().unwrap().get_or_insert_default().remove(&id).is_some() {
        let items = if stopped.load(Ordering::Relaxed) { Vec::new() } else { found.waiting };
        tell(json!({ "id": id, "items": items, "end": true, "more": !is_all }));
    }
    Ok(Value::Null)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::AtomicU64;

    /// What the page finds in a place of the home folder. The tests of vault/ use it too.
    pub fn paths(place: &str, mut spec: Value) -> Vec<String> {
        static NEXT: AtomicU64 = AtomicU64::new(1 << 40);
        (spec["by"], spec["in"]) = ("all".into(), place.into());
        let told = Mutex::new(Vec::new());
        let tell = |value: Value| told.lock().unwrap().extend(value["items"].as_array().unwrap().iter().map(|item| item["path"].as_str().unwrap().to_owned()));
        start(NEXT.fetch_add(1, Ordering::Relaxed), &spec, &tell).unwrap();
        let mut paths = told.into_inner().unwrap();
        paths.sort();
        paths
    }

    /// Whether the words of a file are still in the memory.
    pub fn is_kept(file: &Path) -> bool {
        kept::is_known(file)
    }

    /// All paths that a search in a folder finds.
    fn search(folder: &Path, mut spec: Value) -> (Vec<String>, bool) {
        let fold = Fold::new();
        spec["by"] = spec["by"].as_str().unwrap_or("all").into();
        let query = Query::read(&spec, &fold).unwrap();
        let (told, stop) = (Mutex::new(Vec::new()), AtomicBool::new(false));
        let tell = |value: Value| told.lock().unwrap().extend(value["items"].as_array().unwrap().iter().map(|item| item["path"].as_str().unwrap().to_owned()));
        let most = spec["most"].as_u64().unwrap_or(500) as usize;
        let mut found = Found { id: 1, most, count: 0, waiting: Vec::new(), told: Instant::now(), tell: &tell };
        let mut later = Vec::new();
        let start = Start { page: String::new(), path: folder.to_owned() };
        let is_all = walk(&start, &query, &fold, &[], &stop, &mut found, &mut later) && open_all(&later, &query, &fold, &stop, &Mutex::new(&mut found));
        found.flush(true);
        let mut paths = told.into_inner().unwrap();
        paths.sort();
        (paths, is_all)
    }

    #[test]
    fn files_are_found_by_name_and_by_what_is_in_them() {
        let top = std::env::temp_dir().join(format!("universal-os-search-{}", std::process::id()));
        for folder in ["Work/Deep", ".hidden", "node_modules/x"] {
            fs::create_dir_all(top.join(folder)).unwrap();
        }
        let write = |name: &str, bytes: &[u8]| fs::write(top.join(name), bytes).unwrap();
        write("Budget 2026.ods", &zip::pack(&[("content.xml", "<text:p>Rent and food</text:p>")]));
        write("Work/Deep/notes.txt", "The budget is large".as_bytes());
        write("Work/plan.txt", b"nothing");
        write("Work/photo.jpg", b"budget");
        write(".hidden/budget.txt", b"x");
        write("node_modules/x/budget.txt", b"x");
        symlink(top.join("Budget 2026.ods"), top.join("Work/budget link")).unwrap();

        let paths = |spec: Value| search(&top, spec).0;
        assert_eq!(paths(json!({ "words": ["BUDGET"] })), ["Budget 2026.ods", "Work/Deep/notes.txt"]);
        assert_eq!(paths(json!({ "words": ["budget"], "by": "name" })), ["Budget 2026.ods"]);
        assert_eq!(paths(json!({ "words": ["food", "budget"] })), ["Budget 2026.ods"], "one word in the name, one inside");
        assert_eq!(paths(json!({ "words": ["budget"], "by": "name", "hidden": true })), [".hidden/budget.txt", "Budget 2026.ods"]);
        assert_eq!(paths(json!({ "kind": "folder" })), ["Work", "Work/Deep", "node_modules"]);
        assert_eq!(paths(json!({ "to": 8, "from": 7, "words": [] })), ["Work/plan.txt"]);
        assert_eq!(paths(json!({ "since": 0, "until": 1 })), Vec::<String>::new());
        let (some, is_all) = search(&top, json!({ "ends": ["txt", "ods", "jpg"], "most": 2 }));
        assert_eq!((some.len(), is_all), (2, false));
        fs::remove_dir_all(top).unwrap();
    }

    /// Searches a home folder with very many files, and tells how long it took.
    #[test]
    #[ignore]
    fn lab() {
        let memory = || {
            let all = fs::read_to_string("/proc/self/status").unwrap();
            all.lines().filter(|line| line.starts_with("VmRSS") || line.starts_with("VmHWM")).map(|line| line.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() / 1024).collect::<Vec<_>>()
        };
        for (what, spec) in [
            ("a name", json!({ "words": ["zebra"], "by": "name" })),
            ("a name again", json!({ "words": ["zebra"], "by": "name" })),
            ("a kind and a date", json!({ "words": [], "ends": ["pdf"], "since": 0 })),
            ("the words in all files", json!({ "words": ["giraffe"], "by": "all" })),
            ("the words again", json!({ "words": ["giraff"], "by": "all" })),
        ] {
            if !what.ends_with("again") {
                let _ = std::process::Command::new("sudo").args(["sh", "-c", "sync; echo 3 > /proc/sys/vm/drop_caches"]).status();
            }
            let (begin, first, count) = (Instant::now(), Mutex::new(None), AtomicUsize::new(0));
            start(7, &spec, &|value| {
                let found = value["items"].as_array().unwrap().len();
                count.fetch_add(found, Ordering::Relaxed);
                if found > 0 {
                    first.lock().unwrap().get_or_insert(begin.elapsed().as_millis());
                }
            })
            .unwrap();
            println!(
                "LAB {what}: {} found, the first after {:?} ms, all after {} ms, memory now and at most {:?} MB",
                count.load(Ordering::Relaxed), first.lock().unwrap(), begin.elapsed().as_millis(), memory()
            );
        }
    }
}
