//! Tags of files and folders. An item can have several, and people name them, color them and make
//! their own.
//!
//! The names lie at the item itself in `user.xdg.tags`, with commas between them, as other desktops
//! read and write them. Two more notes are for older versions of this system, which know one of
//! six labels: `LABEL` is the first of those among the tags, and `SEEN` is what this version wrote
//! there. When the two differ, an older version has changed the label since, and that counts.
//!
//! The book, `tags.json`, knows the name and the color of each tag, and which names it had before.
//! So a new name is right at once for every item, also on a disk that is not plugged in, and in a
//! backup from before. The notes themselves are written again afterwards, for other programs.

pub mod apart;

use crate::attributes;
use crate::disks;
use crate::files::{self, existing, home};
use crate::properties::with_leave;
use crate::run::Answer;
use crate::safe;
use crate::search;
use crate::vault;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const NAMES: &str = "user.xdg.tags";
const LABEL: &str = "user.universal-os.tag";
const SEEN: &str = "user.universal-os.tag-seen";
/// Nothing was written as the label.
const NO_LABEL: &str = "-";

/// The labels of older versions, and the names that their tags begin with.
const GIVEN: [(&str, &str); 6] =
    [("red", "Red"), ("orange", "Orange"), ("yellow", "Yellow"), ("green", "Green"), ("blue", "Blue"), ("purple", "Purple")];
const COLORS: [&str; 8] = ["red", "orange", "yellow", "green", "blue", "purple", "gray", "none"];

const LONGEST: usize = 40;
const MOST: usize = 100;
/// So many tags one item can have. The disk has little room for them.
const MOST_AT_ONE: usize = 24;
/// Names that a tag had before. The oldest is forgotten first.
const MOST_BEFORE: usize = 40;

fn is_label(id: &str) -> bool {
    GIVEN.iter().any(|(given, _)| *given == id)
}

fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

/// A name that can stand in a list with commas.
fn is_plain(name: &str) -> bool {
    !name.is_empty() && name.trim() == name && !name.contains([',', '\0']) && !name.chars().any(char::is_control)
}

/* ---------- The book ---------- */

#[derive(Clone, Debug, PartialEq)]
struct Tag {
    id: String,
    name: String,
    color: String,
    was: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Book {
    tags: Vec<Tag>,
    /// Names of deleted tags. Items that could not be reached then do not show them.
    gone: Vec<String>,
    /// The last number that a new tag got.
    last: u64,
    /// Whether there are still items with old names.
    rest: bool,
    /// Counts the changes, so that a walk notices one that came in the meantime.
    turn: u64,
}

impl Book {
    fn first() -> Self {
        let tag = |(id, name): (&str, &str)| Tag { id: id.into(), name: name.into(), color: id.into(), was: Vec::new() };
        Book { tags: GIVEN.map(tag).into(), gone: Vec::new(), last: 0, rest: false, turn: 0 }
    }

    fn read(text: &str) -> Option<Self> {
        let all: Value = serde_json::from_str(text).ok()?;
        let names = |list: &Value| list.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>();
        let tag = |one: &Value| {
            let text = |key: &str| one[key].as_str().map(str::to_owned);
            let color = text("color").filter(|color| COLORS.contains(&&**color)).unwrap_or_else(|| "none".into());
            Some(Tag { id: text("id")?, name: text("name").filter(|name| is_plain(name))?, color, was: names(&one["was"]) })
        };
        let tags = all["tags"].as_array()?.iter().filter_map(tag).collect();
        Some(Book { tags, gone: names(&all["gone"]), last: all["last"].as_u64().unwrap_or(0), rest: all["rest"] == true, turn: 0 })
    }

    fn write(&self) -> String {
        let tags: Vec<Value> = self.tags.iter().map(|tag| json!({ "id": tag.id, "name": tag.name, "color": tag.color, "was": tag.was })).collect();
        json!({ "tags": tags, "gone": self.gone, "last": self.last, "rest": self.rest }).to_string()
    }

    fn view(&self) -> Value {
        self.tags.iter().map(|tag| json!({ "id": tag.id, "name": tag.name, "color": tag.color })).collect()
    }

    fn find(&self, id: &str) -> Option<&Tag> {
        self.tags.iter().find(|tag| tag.id == id)
    }

    /// The tag behind a name on an item. One that this computer does not know, such as from another
    /// desktop, is "=" and its name. A deleted one is nothing.
    fn id_of(&self, name: &str) -> Option<String> {
        let known = self.tags.iter().find(|tag| same(&tag.name, name)).or_else(|| self.tags.iter().find(|tag| tag.was.iter().any(|old| same(old, name))));
        if let Some(tag) = known {
            return Some(tag.id.clone());
        }
        (!self.gone.iter().any(|old| same(old, name))).then(|| format!("={name}"))
    }

    fn name_of<'a>(&'a self, id: &'a str) -> Option<&'a str> {
        self.find(id).map(|tag| &*tag.name).or_else(|| id.strip_prefix('=').filter(|name| is_plain(name)))
    }

    fn ids(&self, marks: &Marks) -> Vec<String> {
        let mut ids = Vec::new();
        for name in marks.names.as_deref().unwrap_or_default().split(',').map(str::trim).filter(|name| is_plain(name)) {
            if let Some(id) = self.id_of(name).filter(|id| !ids.contains(id)) {
                ids.push(id);
            }
        }
        if marks.seen.as_deref() != Some(marks.label.as_deref().unwrap_or(NO_LABEL)) {
            // An older version took this label away or put another one in its place.
            ids.retain(|id| marks.seen.as_deref() != Some(id));
            let label = marks.label.as_deref().filter(|label| is_label(label) && self.find(label).is_some());
            if let Some(label) = label.filter(|label| !ids.iter().any(|id| id == label)) {
                ids.insert(0, label.into());
            }
        }
        ids
    }

    /// What is written at an item with these tags.
    fn marks(&self, ids: &[String]) -> Answer<Marks> {
        let names = ids.iter().map(|id| self.name_of(id).ok_or("This tag is not there any more")).collect::<Result<Vec<_>, _>>()?;
        if names.is_empty() {
            return Ok(Marks::default());
        }
        let label = ids.iter().find(|id| is_label(id)).cloned();
        Ok(Marks { names: Some(names.join(",")), seen: Some(label.clone().unwrap_or_else(|| NO_LABEL.into())), label })
    }

    /// Makes a tag when `id` is empty, and changes one otherwise.
    fn save(&mut self, id: &str, name: &str, color: &str) -> Answer<()> {
        let name = name.trim();
        if name.contains(',') {
            return Err("The name of a tag cannot have a comma".into());
        }
        if !is_plain(name) || name.starts_with('=') || name.chars().count() > LONGEST {
            return Err("This name cannot be used".into());
        }
        if !COLORS.contains(&color) {
            return Err("Unknown color".into());
        }
        if self.tags.iter().any(|tag| tag.id != id && same(&tag.name, name)) {
            return Err("There is already a tag with this name".into());
        }
        // From here on the name means this tag.
        self.gone.retain(|old| !same(old, name));
        self.tags.iter_mut().for_each(|tag| tag.was.retain(|old| !same(old, name)));
        self.turn += 1;
        if id.is_empty() {
            if self.tags.len() >= MOST {
                return Err("There are too many tags".into());
            }
            // The label of an older version means the tag that has its name.
            let label = GIVEN.iter().find(|(id, given)| same(given, name) && self.find(id).is_none());
            let id = label.map_or_else(|| { self.last += 1; format!("own{}", self.last) }, |(id, _)| (*id).into());
            self.tags.push(Tag { id, name: name.into(), color: color.into(), was: Vec::new() });
            return Ok(());
        }
        let tag = self.tags.iter_mut().find(|tag| tag.id == id).ok_or("This tag is not there any more")?;
        tag.color = color.into();
        let old = std::mem::replace(&mut tag.name, name.into());
        if old != name {
            if !same(&old, name) {
                tag.was.push(old);
                tag.was.drain(..tag.was.len().saturating_sub(MOST_BEFORE));
            }
            self.rest = true;
        }
        Ok(())
    }

    fn remove(&mut self, id: &str) -> Answer<()> {
        let at = self.tags.iter().position(|tag| tag.id == id).ok_or("This tag is not there any more")?;
        let tag = self.tags.remove(at);
        self.gone.extend(tag.was);
        self.gone.push(tag.name);
        self.rest = true;
        self.turn += 1;
        Ok(())
    }

    /// Whether a name belonged to another tag, or to one that was deleted.
    fn was_used(&self, id: &str, name: &str) -> bool {
        let is_it = |old: &String| same(old, name.trim());
        self.gone.iter().any(is_it) || self.tags.iter().any(|tag| tag.id != id && tag.was.iter().any(is_it))
    }
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

/// The folder of the book and of the list beside it.
fn ours() -> PathBuf {
    let place = if cfg!(test) { std::env::temp_dir().join(format!("uos-tags-{}", std::process::id())) } else { home() };
    place.join(".config/universal-os")
}

fn load() -> Book {
    let file = ours().join("tags.json");
    let Ok(text) = fs::read_to_string(&file) else { return Book::first() };
    Book::read(&text).unwrap_or_else(|| {
        // Kept for whoever can read it. The names are still at the files.
        let _ = fs::rename(&file, file.with_extension("broken"));
        Book::first()
    })
}

fn book<T>(work: impl FnOnce(&mut Book) -> T) -> T {
    work(BOOK.lock().unwrap().get_or_insert_with(load))
}

/// Changes the book, and only when the disk has it too.
fn change(work: impl FnOnce(&mut Book) -> Answer<()>) -> Answer<Value> {
    let mut known = BOOK.lock().unwrap();
    let mut new = known.get_or_insert_with(load).clone();
    work(&mut new)?;
    keep(&new)?;
    let view = new.view();
    *known = Some(new);
    Ok(view)
}

fn keep(book: &Book) -> Answer<()> {
    fs::create_dir_all(ours()).map_err(files::why)?;
    safe::write(&ours().join("tags.json"), book.write().as_bytes(), 0o600).map_err(files::why)
}

/* ---------- What lies at an item ---------- */

#[derive(Clone, Debug, Default, PartialEq)]
struct Marks {
    names: Option<String>,
    label: Option<String>,
    seen: Option<String>,
}

/// Whether the disk of an item can hold notes at all.
fn has_place(path: &Path) -> bool {
    #[cfg(test)]
    if apart::tests::is_bare(path) {
        return false;
    }
    attributes::has_place(path)
}

impl Marks {
    fn read(path: &Path) -> Self {
        let read = |name: &str| attributes::read(path, name);
        let (names, label) = (read(NAMES), read(LABEL));
        if names.is_none() && label.is_none() {
            // Hardly any item has a tag, so this question comes last.
            return Marks { names: apart::get(path, has_place), ..Marks::default() };
        }
        Marks { names, label, seen: read(SEEN) }
    }

    /// Says whether the disk had no place for it, and the list beside the book has it instead.
    fn write(&self, path: &Path) -> Answer<bool> {
        let text = |one: &Option<String>| one.clone().unwrap_or_default();
        if !has_place(path) {
            apart::set(path, &text(&self.names))?;
            return Ok(true);
        }
        attributes::write(path, NAMES, &text(&self.names))?;
        attributes::write(path, SEEN, &text(&self.seen))?;
        attributes::write(path, LABEL, &text(&self.label))?;
        Ok(false)
    }
}

fn put(full: &Path, marks: &Marks) -> Answer<Value> {
    vault::dress(full, || with_leave(full, || marks.write(full)).map(|apart| json!({ "apart": apart })))
}

/// The tags of an item, by their ids.
pub fn of(path: &Path) -> Vec<String> {
    let marks = Marks::read(path);
    if marks == Marks::default() { Vec::new() } else { book(|book| book.ids(&marks)) }
}

pub fn has_all(path: &Path, wanted: &[String]) -> bool {
    let tags = of(path);
    wanted.iter().all(|one| tags.contains(one))
}

/// Gives an item these tags and no others.
pub fn set(path: &str, ids: &Value) -> Answer<Value> {
    let full = existing(path)?;
    let mut wanted: Vec<String> = Vec::new();
    for id in ids.as_array().ok_or("Unknown request")?.iter().filter_map(Value::as_str) {
        if !wanted.iter().any(|one| one == id) {
            wanted.push(id.into());
        }
    }
    if wanted.len() > MOST_AT_ONE {
        return Err(format!("One item can have up to {MOST_AT_ONE} tags"));
    }
    let marks = book(|book| book.marks(&wanted))?;
    let done = put(&full, &marks)?;
    apart::flush();
    Ok(done)
}

/// Gives a copy the tags of its original, wherever they are kept.
pub fn copy(from: &Path, to: &File) {
    let ids = of(from);
    let Ok(path) = fs::read_link(format!("/proc/self/fd/{}", to.as_raw_fd())) else { return };
    if !ids.is_empty() {
        let _ = book(|book| book.marks(&ids)).and_then(|marks| marks.write(&path));
    }
}

/* ---------- What the page asks ---------- */

pub fn list() -> Value {
    if book(|book| book.rest) {
        std::thread::spawn(tidy);
    }
    book(|book| book.view())
}

pub fn save(id: &str, name: &str, color: &str) -> Answer<Value> {
    // Items that still have this name from another tag get their new one first, or they would
    // seem to have this one.
    if book(|book| book.rest && book.was_used(id, name)) {
        let _ = std::thread::spawn(tidy).join();
    }
    let all = change(|book| book.save(id, name, color))?;
    list();
    Ok(all)
}

pub fn remove(id: &str) -> Answer<Value> {
    let all = change(|book| book.remove(id))?;
    list();
    Ok(all)
}

/* ---------- Writing the notes again ---------- */

static WALK: Mutex<()> = Mutex::new(());

/// The marks as they should be, when that is not how they are.
fn better(marks: &Marks) -> Option<Marks> {
    book(|book| book.marks(&book.ids(marks))).ok().filter(|new| new != marks)
}

/// Writes today's names at all items that can be reached. When the computer goes off meanwhile, it
/// begins again after the next start.
fn tidy() {
    let _one = WALK.lock().unwrap();
    search::give_way();
    while book(|book| book.rest) {
        let turn = book(|book| book.turn);
        apart::tidy(|names| {
            let marks = Marks { names: Some(names.into()), ..Marks::default() };
            better(&marks).map_or_else(|| names.into(), |new| new.names.unwrap_or_default())
        });
        let far = |id: u32| id >= disks::FAR;
        let disks = disks::roots().into_iter().filter(|(id, _)| !far(*id)).map(|(_, place)| place);
        for place in std::iter::once(home()).chain(disks) {
            walk(&place);
        }
        let mut known = BOOK.lock().unwrap();
        if let Some(book) = known.as_mut().filter(|book| book.turn == turn) {
            book.rest = false;
            if keep(book).is_err() {
                return;
            }
        }
    }
}

fn walk(top: &Path) {
    let Ok(disk) = top.metadata().map(|about| about.dev()) else { return };
    let mut folders = vec![top.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if !(kind.is_dir() || kind.is_file()) {
                continue;
            }
            let path = entry.path();
            // Only what lies at the item: the list beside the book is done already.
            let marks = Marks { names: attributes::read(&path, NAMES), label: attributes::read(&path, LABEL), seen: attributes::read(&path, SEEN) };
            if marks != Marks::default() {
                if let Some(new) = better(&marks) {
                    let _ = put(&path, &new);
                }
            }
            let is_near = || entry.metadata().is_ok_and(|about| about.dev() == disk);
            if kind.is_dir() && entry.file_name() != ".cache" && !files::is_private(&path) && !vault::is_locked(&path) && is_near() {
                folders.push(path);
            }
        }
    }
}

#[cfg(test)]
mod tests;
