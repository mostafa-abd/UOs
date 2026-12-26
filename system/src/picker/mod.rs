//! The window for opening and saving, for apps that are installed. They ask the portal, the portal
//! asks service.rs, and the page shows the window that its own apps have too. What the person chose
//! is checked here again: the page can only give what Files can open. If the page does not say in
//! time that it has a question, the app gets the window of GTK. See docs/architecture.md, "Opening
//! and saving".

pub mod service;
mod wish;

use crate::files::{encode, existing, home, names};
use crate::run::Answer;
use crate::{entries, vault};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use wish::{Kind, Wish};

/// More windows at once nobody opens.
const MOST: usize = 20;
const MOST_FILES: usize = 2000;
const GONE: &str = "The app is no longer waiting";

/// What happens to a question.
#[derive(Debug, PartialEq)]
pub enum News {
    /// The page has it, and shows it as soon as nothing else is in front.
    Seen,
    Chosen(Chosen),
    /// The person does not want to.
    Refused,
    /// The app does not want to know any more.
    Closed,
}

#[derive(Debug, PartialEq)]
pub struct Chosen {
    /// "file:///home/a/My%20plan.txt"
    links: Vec<String>,
    filter: Option<usize>,
    choices: Vec<(String, String)>,
}

struct Question {
    wish: Arc<Wish>,
    view: Value,
    is_seen: bool,
    tell: Sender<News>,
}

static OPEN: Mutex<BTreeMap<u64, Question>> = Mutex::new(BTreeMap::new());

/// Keeps a question, and answers with its number and what the page is told.
fn open(wish: Arc<Wish>, tell: Sender<News>) -> Option<(u64, Value)> {
    static LAST: Mutex<u64> = Mutex::new(0);
    let id = {
        let mut last = LAST.lock().unwrap();
        *last += 1;
        *last
    };
    let mut view = wish.view();
    view["id"] = id.into();
    view["app"] = name_of(&wish.app).into();
    let mut open = OPEN.lock().unwrap();
    if open.len() >= MOST {
        return None;
    }
    open.insert(id, Question { wish, view: view.clone(), is_seen: false, tell });
    Some((id, view))
}

/// The name of an app that lives in a sandbox. Others are not known by the portal.
fn name_of(id: &str) -> Option<String> {
    if id.is_empty() || !entries::good_app(id) {
        return None;
    }
    let file = format!("{id}.desktop");
    entries::folders().iter().find_map(|folder| entries::read(&entries::text_of(&folder.join(&file))?)).map(|entry| entry.name)
}

/// Takes back a question that the page has not seen. False when it has.
fn give_up(id: u64) -> bool {
    let mut open = OPEN.lock().unwrap();
    if open.get(&id).is_some_and(|question| question.is_seen) {
        return false;
    }
    open.remove(&id);
    true
}

fn forget(id: u64) {
    OPEN.lock().unwrap().remove(&id);
}

/* ---------- What the page asks ---------- */

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let id = args.first().and_then(Value::as_u64);
    match name {
        // A page that was loaded again shows them once more.
        "picker.list" => Ok(OPEN.lock().unwrap().values().map(|question| question.view.clone()).collect::<Vec<_>>().into()),
        // False: too late, the app has another window by now.
        "picker.seen" => {
            let mut open = OPEN.lock().unwrap();
            let Some(question) = id.and_then(|id| open.get_mut(&id)) else { return Ok(false.into()) };
            question.is_seen = true;
            let _ = question.tell.send(News::Seen);
            Ok(true.into())
        }
        "picker.answer" => {
            let id = id.ok_or("Unknown request")?;
            let said = args.get(1).unwrap_or(&Value::Null);
            let wish = OPEN.lock().unwrap().get(&id).map(|question| Arc::clone(&question.wish)).ok_or(GONE)?;
            // With a reason the question stays, and the page can ask again.
            let news = if said.is_null() { News::Refused } else { News::Chosen(check(&wish, said)?) };
            let question = OPEN.lock().unwrap().remove(&id).ok_or(GONE)?;
            question.tell.send(news).map_err(|_| GONE)?;
            Ok(Value::Null)
        }
        _ => Err("Unknown request".into()),
    }
}

fn link(path: &Path) -> String {
    format!("file://{}", encode(path))
}

/// A folder that something is chosen in or saved to.
fn folder(path: &str) -> Answer<PathBuf> {
    let full = existing(path)?;
    if !full.is_dir() {
        return Err("This is not a folder".into());
    }
    if vault::is_locked(&full) {
        return Err(vault::CLOSED.into());
    }
    Ok(full)
}

/// Unlike the names of Files, these may begin with a dot: editors save such files.
fn good_name(name: &str) -> Answer<&str> {
    if name.is_empty() || name.len() > 255 || [".", ".."].contains(&name) || name.contains(['/', '\0']) {
        return Err("This name cannot be used".into());
    }
    Ok(name)
}

/// { paths } for files that are there, { folder, name, replaces } for a new one, and { folder } for
/// several new ones. Always with { kind, choices }.
fn check(wish: &Wish, said: &Value) -> Answer<Chosen> {
    let text = |key: &str| said[key].as_str().ok_or("Unknown request");
    let links = match wish.kind {
        Kind::Open => {
            let paths = said["paths"].as_array().filter(|paths| !paths.is_empty()).ok_or("Nothing was chosen")?;
            if paths.len() > if wish.many { MOST_FILES } else { 1 } {
                return Err("There are too many files".into());
            }
            let open = |path: &Value| -> Answer<String> {
                let path = path.as_str().ok_or("Unknown request")?;
                if wish.folders {
                    let full = folder(path)?;
                    // Passwords and keys lie in there too. An app without a sandbox has its own rights.
                    if !wish.app.is_empty() && home().canonicalize().is_ok_and(|home| home == full) {
                        return Err("An app can access a folder of yours, but not all of them at the same time. Choose one".into());
                    }
                    return Ok(link(&full));
                }
                let full = existing(path)?;
                if full.is_dir() { Err("This is a folder".into()) } else { Ok(link(&full)) }
            };
            paths.iter().map(open).collect::<Answer<_>>()?
        }
        Kind::Save => {
            let (place, name) = (text("folder")?, good_name(text("name")?)?);
            let full = folder(place)?.join(name);
            let full = match full.symlink_metadata() {
                Err(_) => full,
                Ok(about) if about.is_dir() => return Err("A folder with this name already exists here".into()),
                Ok(_) if said["replaces"] != true => return Err("There is already an item with this name".into()),
                // It is written where it leads to, and that has to be a good place as well.
                Ok(about) if about.is_symlink() => existing(&if place.is_empty() { name.to_owned() } else { format!("{place}/{name}") })?,
                Ok(_) => full,
            };
            vec![link(&full)]
        }
        Kind::SaveMany => {
            let folder = folder(text("folder")?)?;
            let mut taken: Vec<PathBuf> = Vec::new();
            for name in &wish.names {
                let mut paths = names(good_name(name)?).map(|name| folder.join(name));
                taken.extend(paths.find(|path| path.symlink_metadata().is_err() && !taken.contains(path)));
            }
            taken.iter().map(|path| link(path)).collect()
        }
    };
    let filter = said["kind"].as_u64().map(|at| at as usize).filter(|at| *at < wish.filters.len()).or(wish.filter);
    let choices = wish.choices.iter().map(|choice| (choice.id.clone(), choice.answer(said["choices"][&choice.id].as_str()))).collect();
    Ok(Chosen { links, filter, choices })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn wish(kind: Kind) -> Wish {
        let mut wish = Wish::default();
        wish.kind = kind;
        wish
    }

    #[test]
    fn a_name_can_begin_with_a_dot_but_is_never_a_path() {
        assert!([".gitignore", "a b.txt", "خطة.txt"].iter().all(|name| good_name(name).is_ok()));
        assert!(["", ".", "..", "a/b", "../x", "a\0b"].iter().all(|name| good_name(name).is_err()));
    }

    #[test]
    fn the_page_cannot_give_what_nobody_asked_for() {
        for said in [json!({}), json!({ "paths": [] }), json!({ "paths": ["a", "b"] }), json!({ "paths": [1] }), json!({ "paths": ["../../etc/passwd"] }), json!({ "paths": ["/etc/passwd"] })] {
            assert!(check(&wish(Kind::Open), &said).is_err(), "{said}");
        }
        for said in [json!({ "folder": "" }), json!({ "folder": "", "name": "../x" }), json!({ "folder": "../..", "name": "x" }), json!({ "name": "x" })] {
            assert!(check(&wish(Kind::Save), &said).is_err(), "{said}");
        }
    }

    #[test]
    fn a_question_ends_once() {
        let (tell, news) = channel();
        let (id, view) = open(Arc::new(wish(Kind::Open)), tell).unwrap();
        assert_eq!(view["id"], id);
        assert_eq!(call("picker.seen", &[id.into()]), Ok(true.into()));
        assert!(!give_up(id), "the page has it");
        assert!(call("picker.answer", &[id.into(), json!({ "paths": ["../x"] })]).is_err());
        assert_eq!(call("picker.answer", &[id.into(), Value::Null]), Ok(Value::Null));
        assert_eq!(news.try_iter().collect::<Vec<_>>(), [News::Seen, News::Refused]);
        assert!(call("picker.answer", &[id.into(), Value::Null]).is_err());

        let (tell, _news) = channel();
        let (id, _) = open(Arc::new(wish(Kind::Open)), tell).unwrap();
        assert!(give_up(id));
        assert_eq!(call("picker.seen", &[id.into()]), Ok(false.into()));
        assert!(call("picker.other", &[]).is_err());
    }
}
