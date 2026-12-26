//! What this computer remembers about files that were used: the list that most Linux apps share,
//! the one of the player, our own one, and the small pictures of files. All of it can be cleared, and what a
//! folder with a password leaves there is cleared when the folder closes.

use crate::archives;
use crate::files::home;
use crate::glance;
use crate::handover::path_of;
use crate::history;
use crate::player;
use crate::run::Answer;
use crate::search;
use crate::traces::replace;
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// More than that is no list of recent files.
const LARGEST: u64 = 32 << 20;

/// The shared list, and the ones of apps from Flathub, which have a home of their own.
fn shared_lists() -> Vec<PathBuf> {
    let apps = fs::read_dir(home().join(".var/app")).into_iter().flatten().flatten();
    let own = apps.map(|app| app.path().join("data/recently-used.xbel"));
    std::iter::once(home().join(".local/share/recently-used.xbel")).chain(own).filter(|file| file.is_file()).collect()
}

fn player_list() -> PathBuf {
    home().join(".local/state/universal-os/player/recent.json")
}

fn text_of(file: &Path) -> Option<String> {
    let small = file.metadata().ok()?.len() <= LARGEST;
    small.then(|| fs::read_to_string(file).ok()).flatten()
}

fn plain(text: &str) -> String {
    text.replace("&apos;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The shared list without some files. Everything else in it stays as it was.
fn without(list: &str, goes: &dyn Fn(&Path) -> bool) -> String {
    const END: &str = "</bookmark>";
    let mut left = String::with_capacity(list.len());
    let mut rest = list;
    while let Some(start) = rest.find("<bookmark ") {
        let Some(end) = rest[start..].find(END).map(|end| start + end + END.len()) else { break };
        let entry = &rest[start..end];
        let link = entry.split_once("href=\"").and_then(|(_, link)| link.split_once('"')).map(|(link, _)| plain(link));
        let is_gone = link.as_deref().and_then(path_of).is_some_and(|path| goes(&path));
        left.push_str(if is_gone { rest[..start].trim_end_matches([' ', '\t']) } else { &rest[..end] });
        rest = &rest[end..];
        if is_gone {
            rest = rest.strip_prefix('\n').unwrap_or(rest);
        }
    }
    left + rest
}

/// The file that a small picture shows. It stands in the picture itself.
fn shown_in(picture: &Path) -> Option<PathBuf> {
    const NAME: &[u8] = b"Thumb::URI\0";
    let mut start = Vec::new();
    fs::File::open(picture).ok()?.take(1 << 16).read_to_end(&mut start).ok()?;
    let at = start.windows(NAME.len()).position(|part| part == NAME)?;
    // The length of the text stands before its kind.
    let size = u32::from_be_bytes(start.get(at.checked_sub(8)?..at - 4)?.try_into().ok()?) as usize;
    let link = start.get(at + NAME.len()..(at + size).min(start.len()))?;
    path_of(std::str::from_utf8(link).ok()?)
}

fn forget(goes: &dyn Fn(&Path) -> bool) -> Answer<()> {
    let mut result = Ok(());
    let mut note = |done: std::io::Result<()>| {
        if let Err(error) = done {
            result = Err(crate::files::why(error));
        }
    };
    for file in shared_lists() {
        let Some(old) = text_of(&file) else { continue };
        let new = without(&old, goes);
        if new != old {
            note(replace(&file, &new));
        }
    }
    let file = player_list();
    if let Some(mut list) = text_of(&file).and_then(|text| serde_json::from_str::<Value>(&text).ok()) {
        if let Some(files) = list["files"].as_array_mut() {
            let before = files.len();
            files.retain(|entry| !entry["path"].as_str().is_some_and(|path| goes(Path::new(path))));
            if files.len() < before {
                note(replace(&file, &list.to_string()));
            }
        }
    }
    for size in fs::read_dir(home().join(".cache/thumbnails")).into_iter().flatten().flatten() {
        for picture in fs::read_dir(size.path()).into_iter().flatten().flatten().map(|entry| entry.path()) {
            if picture.extension().is_some_and(|end| end == "png") && shown_in(&picture).is_some_and(|path| goes(&path)) {
                note(fs::remove_file(picture));
            }
        }
    }
    note(glance::forget_pages());
    result
}

/// Forgets the files in one folder.
pub fn forget_below(folder: &Path) {
    let folder = folder.to_owned();
    search::forget_below(&folder);
    archives::forget_below(&folder);
    if let Err(reason) = forget(&|path| path.starts_with(&folder)).and(history::forget_below(&folder)) {
        eprintln!("Not everything about recent files was cleared: {reason}");
    }
    player::forget_below(Some(&folder));
}

/// Clears all lists. The files themselves stay.
pub fn clear() -> Answer<Value> {
    let done = forget(&|_| true);
    player::forget_below(None);
    done.and(history::forget())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_of_the_folder_leave_the_list() {
        let entry = |link: &str| format!("  <bookmark href=\"{link}\" added=\"x\">\n    <info><metadata><bookmark:applications/></metadata></info>\n  </bookmark>\n");
        let list = |links: &[&str]| format!("<?xml version=\"1.0\"?>\n<xbel>\n{}</xbel>", links.iter().map(|link| entry(link)).collect::<String>());
        let all = ["file:///home/a/My%20Secret/a.txt", "file:///home/a/My%20Secret2/a.txt", "https://example.org/", "file:///home/a/My%20Secret/b%26c&apos;.txt"];
        let below = |path: &Path| path.starts_with("/home/a/My Secret");
        assert_eq!(without(&list(&all), &below), list(&[all[1], all[2]]));
        assert_eq!(without(&list(&all[1..3]), &below), list(&all[1..3]));
        assert_eq!(without("<bookmark href=\"file:///home/a/My%20Secret/a\">", &below), "<bookmark href=\"file:///home/a/My%20Secret/a\">");
        assert_eq!(without("", &below), "");
    }

    #[test]
    fn a_small_picture_says_what_it_shows() {
        let file = std::env::temp_dir().join(format!("uos-thumbnail-{}.png", std::process::id()));
        let text = b"Thumb::URI\0file:///home/a/My%20Secret/a.png";
        let mut picture = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR.................".to_vec();
        picture.extend((text.len() as u32).to_be_bytes());
        picture.extend(b"tEXt");
        picture.extend(text);
        picture.extend(b"1234more");
        fs::write(&file, &picture).unwrap();
        assert_eq!(shown_in(&file), Some("/home/a/My Secret/a.png".into()));
        fs::write(&file, b"Thumb::URI\0").unwrap();
        assert_eq!(shown_in(&file), None);
        fs::remove_file(file).unwrap();
    }
}
