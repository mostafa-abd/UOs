//! What an app may reach of the files of a person: everything, some folders, or only what is opened
//! with it by hand.

use crate::files::{existing, home};
use crate::run::Answer;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};

/// The folders that have a switch of their own: our word, that of "user-dirs.dirs", that of
/// Flatpak, and the usual name.
pub const KNOWN: [(&str, &str, &str, &str); 6] = [
    ("pictures", "PICTURES", "xdg-pictures", "Pictures"),
    ("documents", "DOCUMENTS", "xdg-documents", "Documents"),
    ("downloads", "DOWNLOAD", "xdg-download", "Downloads"),
    ("desktop", "DESKTOP", "xdg-desktop", "Desktop"),
    ("music", "MUSIC", "xdg-music", "Music"),
    ("videos", "VIDEOS", "xdg-videos", "Videos"),
];
/// USB sticks, memory cards and other disks.
pub const DISKS: &str = "disks";
pub const DISK_FOLDERS: [&str; 3] = ["/media", "/run/media", "/mnt"];
const MOST: usize = 40;

#[derive(Debug, Clone, PartialEq)]
pub enum Reach {
    All,
    /// Our words for the known folders, "~/Projects" for others, and full paths on other disks.
    Some(Vec<String>),
    None,
}

/// A path on another disk, without a way out of it.
fn is_on_disk(path: &Path) -> bool {
    let is_plain = path.components().all(|part| matches!(part, Component::RootDir | Component::Normal(_)));
    is_plain && DISK_FOLDERS.iter().any(|disk| path.starts_with(disk) && path != Path::new(disk))
}

/// Below the home folder, and not in the hidden part, where the settings of all apps are.
pub fn is_plain(path: &str) -> bool {
    let mut parts = Path::new(path).components().peekable();
    parts.peek().is_some() && parts.all(|part| matches!(part, Component::Normal(name) if !name.to_string_lossy().starts_with('.')))
}

fn is_place(word: &str) -> bool {
    word == DISKS || KNOWN.iter().any(|(own, ..)| *own == word) || word.strip_prefix("~/").is_some_and(is_plain) || is_on_disk(Path::new(word))
}

/// What the page asks for. A folder that was just chosen there has to be one that Files opens too.
fn asked(word: &str) -> Answer<String> {
    let wrong = || "This folder cannot be chosen".to_owned();
    if word.len() > 4000 || word.contains([';', '\n', '\0', ':', '\\']) && !word.starts_with(crate::files::DISK) {
        return Err(wrong());
    }
    if is_place(word) {
        return Ok(word.to_owned());
    }
    let full = existing(word.strip_prefix("~/").unwrap_or(word))?;
    let real = home().canonicalize().unwrap_or_else(|_| home());
    let word = match full.strip_prefix(&real) {
        Ok(inside) => format!("~/{}", inside.to_str().ok_or_else(wrong)?),
        Err(_) => full.to_str().ok_or_else(wrong)?.to_owned(),
    };
    // Flatpak ends a folder at these letters in its own files.
    if !full.is_dir() || !is_place(&word) || word.contains([';', '\n', ':', '\\']) {
        return Err(wrong());
    }
    let same = KNOWN.iter().find(|(own, ..)| folder(own).is_some_and(|folder| folder == full));
    Ok(same.map_or(word, |(own, ..)| (*own).to_owned()))
}

impl Reach {
    /// What was kept. Anything that cannot be read counts as nothing, never as everything.
    pub fn read(kept: &Value) -> Self {
        match kept["reach"].as_str() {
            Some("all") => Reach::All,
            Some("some") => {
                let places = kept["places"].as_array().into_iter().flatten().filter_map(Value::as_str);
                Reach::of(places.filter(|word| is_place(word)).map(str::to_owned).collect())
            }
            _ => Reach::None,
        }
    }

    /// The same from the page, where a wrong word is an error.
    pub fn ask(reach: &str, places: &Value) -> Answer<Self> {
        match reach {
            "all" => Ok(Reach::All),
            "none" => Ok(Reach::None),
            "some" => {
                let places = places.as_array().ok_or("Unknown request")?;
                if places.len() > MOST {
                    return Err("Too many folders were chosen".into());
                }
                Ok(Reach::of(places.iter().map(|word| asked(word.as_str().unwrap_or_default())).collect::<Answer<_>>()?))
            }
            _ => Err("Unknown request".into()),
        }
    }

    pub fn of(mut places: Vec<String>) -> Self {
        let order = |word: &String| KNOWN.iter().position(|(own, ..)| own == word).unwrap_or(KNOWN.len());
        places.sort_by(|a, b| order(a).cmp(&order(b)).then_with(|| a.cmp(b)));
        places.dedup();
        if places.is_empty() { Reach::None } else { Reach::Some(places) }
    }

    pub fn view(&self) -> Value {
        match self {
            Reach::All => json!({ "reach": "all", "places": [] }),
            Reach::Some(places) => json!({ "reach": "some", "places": places }),
            Reach::None => json!({ "reach": "none", "places": [] }),
        }
    }

    /// The real folders behind the words.
    pub fn folders(&self) -> Vec<PathBuf> {
        let Reach::Some(places) = self else { return Vec::new() };
        places.iter().flat_map(|word| if word == DISKS { DISK_FOLDERS.map(PathBuf::from).to_vec() } else { folder(word).into_iter().collect() }).collect()
    }
}

/// Where a word leads. The person can have moved Pictures to another place.
pub fn folder(word: &str) -> Option<PathBuf> {
    if let Some((_, id, ..)) = KNOWN.iter().find(|(own, ..)| *own == word) {
        return Some(home().join(crate::save_places::of_person(id)));
    }
    word.strip_prefix("~/").map(|inside| home().join(inside)).or_else(|| Some(PathBuf::from(word)).filter(|path| is_on_disk(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_kept_is_read_with_care() {
        let kept = json!({ "reach": "some", "places": ["~/Work", "pictures", "disks", "~/.ssh", "~/a/../..", "/etc", "/media/../etc", "/media/me/STICK", 4, "pictures"] });
        let reach = Reach::read(&kept);
        assert_eq!(reach, Reach::Some(vec!["pictures".into(), "/media/me/STICK".into(), "disks".into(), "~/Work".into()]));
        assert_eq!(Reach::read(&reach.view()), reach);
        assert_eq!(Reach::read(&json!({ "reach": "all" })), Reach::All);
        for broken in [json!(null), json!({}), json!({ "reach": "some" }), json!({ "reach": "some", "places": ["/"] }), json!({ "reach": 1 })] {
            assert_eq!(Reach::read(&broken), Reach::None, "{broken}");
        }
    }

    #[test]
    fn the_page_cannot_ask_for_anything_else() {
        assert_eq!(Reach::ask("some", &json!(["videos", "music"])), Ok(Reach::Some(vec!["music".into(), "videos".into()])));
        assert!(Reach::ask("some", &json!(["~/a;b"])).is_err());
        assert!(Reach::ask("some", &json!(["/etc"])).is_err());
        assert!(Reach::ask("some", &json!([""])).is_err());
        assert!(Reach::ask("some", &Value::Null).is_err() && Reach::ask("much", &json!([])).is_err());
    }
}
