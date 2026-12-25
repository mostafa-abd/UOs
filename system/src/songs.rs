//! What songs say about themselves, for the Music app. ffprobe reads it, a few files at a time, and
//! the answers stay in a cache, so that only new and changed files are read again. The cache can be
//! deleted at any time. Playlists do not live here: the page keeps them, see saved.rs.

use crate::files::{collect, existing, full_path, home, kind_of, page_path};
use crate::player;
use crate::properties;
use crate::run::Answer;
use crate::vault;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MUSIC: &str = "Music";
/// One request ends after this time, so the list in the window grows while the rest is read.
const PATIENCE: Duration = Duration::from_millis(1500);
/// The cache is written now and then, not after each step.
const PAUSE: Duration = Duration::from_secs(20);
const MOST: usize = 5000;

struct Known {
    size: u64,
    time: u64,
    tags: Value,
}

#[derive(Default)]
struct Cache {
    songs: Option<HashMap<String, Known>>,
    is_new: bool,
    written: Option<Instant>,
}

static CACHE: Mutex<Cache> = Mutex::new(Cache { songs: None, is_new: false, written: None });

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let text = |at: usize| args.get(at).and_then(Value::as_str).unwrap_or_default();
    let list = |at: usize| args.get(at).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).take(MOST);
    match name {
        "songs.all" => all(),
        "songs.read" => Ok(read(list(0), args.get(1) == Some(&Value::Bool(true)))),
        "songs.find" => find(text(0), list(1)),
        "songs.routes" => routes(text(0), list(1)),
        _ => Err(format!("Unknown request: {name}")),
    }
}

/* ---------- The cache ---------- */

fn file() -> PathBuf {
    home().join(".cache/universal-os/songs.json")
}

/// { path: [size, time, tags] }. What cannot be understood is read again from the song.
fn parse(text: &str) -> HashMap<String, Known> {
    let Ok(Value::Object(all)) = serde_json::from_str(text) else { return HashMap::new() };
    let known = |value: &Value| Some(Known { size: value[0].as_u64()?, time: value[1].as_u64()?, tags: value.get(2).filter(|tags| tags.is_object())?.clone() });
    all.into_iter().filter_map(|(path, value)| Some((path, known(&value)?))).collect()
}

fn write(songs: &HashMap<String, Known>) {
    let place = file();
    // The names of songs in a folder with a password stay in that folder.
    let is_open = |path: &str| vault::around(Path::new(path)).is_none();
    let all: Map<String, Value> = songs.iter().filter(|(path, _)| is_open(path)).map(|(path, one)| (path.clone(), json!([one.size, one.time, one.tags]))).collect();
    let _ = place.parent().map(fs::create_dir_all);
    // A cache does not have to wait for the disk.
    let new = place.with_extension("new");
    if fs::write(&new, Value::Object(all).to_string()).is_ok() {
        let _ = fs::rename(new, place);
    }
}

impl Cache {
    fn songs(&mut self) -> &mut HashMap<String, Known> {
        self.songs.get_or_insert_with(|| parse(&fs::read_to_string(file()).unwrap_or_default()))
    }

    fn keep(&mut self, is_end: bool) {
        let is_time = self.written.is_none_or(|written| written.elapsed() > PAUSE);
        if self.is_new && (is_end || is_time) {
            write(self.songs());
            self.is_new = false;
            self.written = Some(Instant::now());
        }
        if is_end {
            self.songs = None;
        }
    }
}

/* ---------- Songs ---------- */

/// What the page gets to know about a file. `tags` is null while the file was not read.
fn slim(path: &str, item: &Value, tags: Option<&Value>) -> Value {
    json!({ "path": path, "bytes": item["bytes"], "modified": item["modified"], "created": item["created"], "tags": tags })
}

/// All songs in the Music folder, with what is known about them already.
fn all() -> Answer<Value> {
    let found = collect(MUSIC, "audio")?;
    let top = existing(MUSIC)?;
    let mut cache = CACHE.lock().unwrap();
    let mut here = HashSet::new();
    let songs = cache.songs();
    let list: Vec<Value> = found.as_array().into_iter().flatten().filter_map(|item| {
        let path = item["path"].as_str()?;
        let full = top.join(path.strip_prefix(MUSIC)?.trim_start_matches('/')).to_str()?.to_owned();
        let known = songs.get(&full).filter(|one| Some(one.size) == item["bytes"].as_u64() && Some(one.time) == item["modified"].as_u64());
        let slim = slim(path, item, known.map(|one| &one.tags));
        here.insert(full);
        Some(slim)
    }).collect();
    let before = songs.len();
    songs.retain(|path, _| here.contains(path) || !Path::new(path).starts_with(&top));
    let is_less = songs.len() != before;
    cache.is_new |= is_less;
    let is_whole = list.iter().all(|song| !song["tags"].is_null());
    cache.keep(is_whole);
    Ok(list.into())
}

/// Reads songs until the time is over: { path: { …, tags } }, and null for one that is gone. The
/// page asks again for those that are not in the answer.
fn read<'a>(paths: impl Iterator<Item = &'a str>, is_end: bool) -> Value {
    let started = Instant::now();
    let mut answer = Map::new();
    for path in paths {
        if started.elapsed() > PATIENCE {
            CACHE.lock().unwrap().keep(false);
            return answer.into();
        }
        let about = existing(path).ok().filter(|full| kind_of(full, false) == "audio").and_then(|full| Some((crate::files::describe(&full)?, full.to_str()?.to_owned())));
        let Some((item, full)) = about else {
            answer.insert(path.into(), Value::Null);
            continue;
        };
        let (size, time) = (item["bytes"].as_u64().unwrap_or(0), item["modified"].as_u64().unwrap_or(0));
        let known = CACHE.lock().unwrap().songs().get(&full).filter(|one| one.size == size && one.time == time).map(|one| one.tags.clone());
        let tags = known.unwrap_or_else(|| {
            // A broken file says nothing, and is not asked again either.
            let tags = properties::song(Path::new(&full)).unwrap_or_else(|_| json!({}));
            let mut cache = CACHE.lock().unwrap();
            cache.songs().insert(full, Known { size, time, tags: tags.clone() });
            cache.is_new = true;
            tags
        });
        answer.insert(path.into(), slim(path, &item, Some(&tags)));
    }
    CACHE.lock().unwrap().keep(is_end);
    answer.into()
}

/* ---------- Lists in files ---------- */

/// Where a line of an .m3u8 file leads, seen from the folder of that file.
fn place(folder: &Path, route: &str) -> Option<PathBuf> {
    let route = if route.starts_with("file://") {
        player::place(route)?
    } else if route.contains('\\') && !route.contains('/') {
        // It comes from Windows.
        route.replace('\\', "/")
    } else {
        route.to_owned()
    };
    let mut full = PathBuf::new();
    for part in folder.join(route).components() {
        match part {
            Component::ParentDir => {
                full.pop();
            }
            Component::CurDir => {}
            part => full.push(part),
        }
    }
    Some(full)
}

/// The songs of such a file as the page calls them, and null for each one that is not there.
fn find<'a>(list: &str, lines: impl Iterator<Item = &'a str>) -> Answer<Value> {
    let file = existing(list)?;
    let folder = file.parent().ok_or("This place cannot be opened")?;
    let known = |route: &str| {
        let full = place(folder, route).filter(|full| kind_of(full, false) == "audio" && full.is_file())?;
        page_path(&full)
    };
    Ok(lines.map(|route| known(route).map_or(Value::Null, Value::from)).collect())
}

/// The way from a folder to a file, such as "../Fairuz/Nassam.mp3".
fn way(folder: &Path, file: &Path) -> String {
    let same = folder.components().zip(file.components()).take_while(|(one, other)| one == other).count();
    let up = folder.components().skip(same).map(|_| Component::ParentDir);
    up.chain(file.components().skip(same)).collect::<PathBuf>().to_string_lossy().into_owned()
}

/// What to write into a list that is saved in this folder. On the same disk it is the way from
/// there, so the folder can be taken to another computer as a whole.
fn routes<'a>(folder: &str, paths: impl Iterator<Item = &'a str>) -> Answer<Value> {
    let full = existing(folder)?;
    let disk = |path: &str| path.strip_prefix(crate::files::DISK).map(|rest| rest.split('/').next().unwrap_or_default().to_owned());
    let here = disk(folder);
    let route = |path: &str| {
        let song = full_path(path).ok().filter(|song| !song.contains(['\n', '\r']))?;
        Some(if disk(path) == here { way(&full, Path::new(&song)) } else { song })
    };
    Ok(paths.map(|path| route(path).map_or(Value::Null, Value::from)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_cache_is_an_empty_one() {
        for bad in ["", "[]", "{\"a\":1}", "{\"/m/a.mp3\":[1,2]}", "{\"/m/a.mp3\":[1,2,\"x\"]}", "{\"/m"] {
            assert!(parse(bad).is_empty(), "{bad}");
        }
        let good = parse("{\"/m/a.mp3\":[1,2,{\"title\":\"A\"}],\"/m/b.mp3\":null}");
        assert_eq!(good.len(), 1);
        assert_eq!(good["/m/a.mp3"].tags["title"], "A");
    }

    #[test]
    fn lines_of_a_list_lead_to_files() {
        let from = |route| place(Path::new("/home/me/Music/Lists"), route).map(|path| path.to_string_lossy().into_owned());
        assert_eq!(from("a.mp3").as_deref(), Some("/home/me/Music/Lists/a.mp3"));
        assert_eq!(from("../Fairuz/./Nassam.mp3").as_deref(), Some("/home/me/Music/Fairuz/Nassam.mp3"));
        assert_eq!(from("..\\A\\b.mp3").as_deref(), Some("/home/me/Music/A/b.mp3"));
        assert_eq!(from("/mnt/x.mp3").as_deref(), Some("/mnt/x.mp3"));
        assert_eq!(from("file:///home/me/A%20B.mp3").as_deref(), Some("/home/me/A B.mp3"));
        assert_eq!(from("file://%"), None);
        // Too many steps up end at the top, and what is there is checked like every other path.
        assert_eq!(from("../../../../../etc/passwd").as_deref(), Some("/etc/passwd"));
    }

    #[test]
    fn a_way_leads_back_to_the_same_file() {
        let folder = Path::new("/home/me/Music/Lists");
        for (file, wanted) in [("/home/me/Music/Lists/a.mp3", "a.mp3"), ("/home/me/Music/A/b.mp3", "../A/b.mp3"), ("/home/me/c.mp3", "../../c.mp3")] {
            assert_eq!(way(folder, Path::new(file)), wanted);
            assert_eq!(place(folder, wanted).unwrap(), Path::new(file));
        }
    }
}
