//! uos Office: the word processor, the tables, the slides and the PDF program. They are programs of
//! their own in the package "universal-os-office", so a system can also be without them.

use crate::files::{full_path, home};
use crate::run::{start, Answer};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// The app, its program, and the ends of the files that it opens.
const PROGRAMS: [(&str, &str, &[&str]); 4] = [
    ("writer", "/usr/bin/universal-os-writer", &["docx", "docm", "dotx", "dotm", "doc", "odt", "rtf"]),
    ("tables", "/usr/bin/universal-os-tables", &["xlsx", "xlsm", "xltx", "xltm", "xls", "xlsb", "ods", "csv", "tsv"]),
    ("slides", "/usr/bin/universal-os-slides", &["pptx", "pptm", "potx", "ppsx", "ppt", "odp"]),
    ("pdf", "/usr/bin/universal-os-pdf", &["pdf"]),
];
const VERSION: &str = "/usr/share/universal-os-office/version";

/// Looking for documents ends after this many items, so a huge folder does not keep the page waiting.
const MOST_SEEN: usize = 20_000;
const MOST_SHOWN: usize = 40;
const DEEPEST: usize = 5;

/// The program of an app, if it is one of these.
pub fn program(id: &str) -> Option<&'static str> {
    PROGRAMS.iter().find(|(app, ..)| *app == id).map(|(_, program, _)| *program)
}

/// The app that a running program belongs to.
pub fn app_of(program: &Path) -> Option<&'static str> {
    PROGRAMS.iter().find(|(_, path, _)| program == Path::new(path)).map(|(app, ..)| *app)
}

/// The app for a file, by its name.
fn app_for(path: &Path) -> Option<&'static str> {
    let end = path.extension()?.to_str()?.to_ascii_lowercase();
    PROGRAMS.iter().find(|(_, _, ends)| ends.contains(&end.as_str())).map(|(app, ..)| *app)
}

/// Which of the apps are there, and the version of the package.
pub fn status() -> Answer<Value> {
    let there: Vec<&str> = PROGRAMS.iter().filter(|(_, path, _)| Path::new(path).exists()).map(|(app, ..)| *app).collect();
    let version = fs::read_to_string(VERSION).unwrap_or_default();
    Ok(json!({ "apps": there, "version": version.trim() }))
}

/// Starts an app, with a file from the home folder or a disk if there is one.
pub fn launch(id: &str, path: Option<&str>) -> Answer<Value> {
    let program = program(id).ok_or("This is not an app of Office")?;
    if !Path::new(program).exists() {
        return Err("The programs of Office are not on this computer".into());
    }
    match path {
        // A full path starts with "/", so it is never read as an option.
        Some(path) => start(program, &[&full_path(path)?])?,
        None => start(program, &[])?,
    }
    Ok(Value::Null)
}

/// The documents in the home folder that were changed last, newest first.
pub fn recent() -> Answer<Value> {
    Ok(newest(&home()).into())
}

fn newest(root: &Path) -> Vec<Value> {
    let mut found: Vec<(u64, PathBuf, &str)> = Vec::new();
    let mut folders = vec![(root.to_owned(), 0)];
    let mut seen = 0;
    while let Some((folder, depth)) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            seen += 1;
            if seen > MOST_SEEN {
                break;
            }
            let (Ok(kind), name) = (entry.file_type(), entry.file_name()) else { continue };
            // "~$letter.docx" is what Microsoft Office leaves next to an open file.
            let hidden = name.to_str().is_none_or(|name| name.starts_with('.') || name.starts_with("~$"));
            if hidden || kind.is_symlink() {
                continue;
            }
            let full = entry.path();
            if kind.is_dir() {
                if depth < DEEPEST && name != "node_modules" {
                    folders.push((full, depth + 1));
                }
            } else if let Some(app) = app_for(&full) {
                let time = entry.metadata().and_then(|about| about.modified()).ok();
                let time = time.and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |time| time.as_millis() as u64);
                found.push((time, full, app));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let tell = |(time, full, app): (u64, PathBuf, &str)| {
        let path = full.strip_prefix(root).ok()?.to_str()?;
        Some(json!({ "name": full.file_name()?.to_str()?, "path": path, "modified": time, "app": app }))
    };
    found.into_iter().take(MOST_SHOWN).filter_map(tell).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_programs_are_started() {
        assert_eq!(program("writer"), Some("/usr/bin/universal-os-writer"));
        for id in ["", "office", "/usr/bin/env", "../pdf", "Writer"] {
            assert!(program(id).is_none() && launch(id, None).is_err(), "{id}");
        }
        assert_eq!(app_of(Path::new("/usr/bin/universal-os-pdf")), Some("pdf"));
        assert_eq!(app_of(Path::new("/usr/bin/foot")), None);
    }

    #[test]
    fn a_file_has_one_app() {
        assert_eq!(app_for(Path::new("/a/Letter.DOCX")), Some("writer"));
        assert_eq!(app_for(Path::new("/a/b.c/plan.xlsx")), Some("tables"));
        assert_eq!(app_for(Path::new("/a/talk.ppsx")), Some("slides"));
        assert_eq!(app_for(Path::new("/a/docx")), None);
        assert_eq!(app_for(Path::new("/a/photo.jpg")), None);
    }

    #[test]
    fn the_newest_documents_come_first() {
        let root = std::env::temp_dir().join(format!("uos-office-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for folder in ["Documents/Work", ".hidden", "node_modules"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let write = |path: &str, seconds: u64| {
            let file = fs::File::create(root.join(path)).unwrap();
            file.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(seconds)).unwrap();
        };
        write("Documents/old.docx", 10);
        write("Documents/Work/new.xlsx", 30);
        write("تقرير.pdf", 20);
        write("Documents/~$old.docx", 40);
        write("Documents/photo.png", 50);
        write(".hidden/secret.docx", 60);
        write("node_modules/some.pdf", 70);
        let found = newest(&root);
        let paths: Vec<_> = found.iter().map(|item| item["path"].as_str().unwrap()).collect();
        assert_eq!(paths, ["Documents/Work/new.xlsx", "تقرير.pdf", "Documents/old.docx"]);
        assert_eq!(found[0], json!({ "name": "new.xlsx", "path": "Documents/Work/new.xlsx", "modified": 30_000, "app": "tables" }));
        fs::remove_dir_all(&root).unwrap();
    }
}
