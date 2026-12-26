//! What Quick Look shows of a file that the page cannot draw itself: the pages of a PDF file, the
//! words of a document, and a font. The programs that read them work in a closed room, see
//! archives/room.rs.

use crate::archives::room::{Input, Room};
use crate::files::{base64, data_address, existing, home, why};
use crate::run::Answer;
use crate::search::words;
use crate::thumbs;
use crate::vault;
use serde_json::{json, Value};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

/// So many points wide is a page.
const WIDTH: &str = "1400";
/// Only the pages of the last files are kept. They take little time to make again.
const MOST_PAGES: usize = 120;
const MOST_WORDS: usize = 200_000;
const LARGEST_FONT: u64 = 30 << 20;

fn pages() -> PathBuf {
    home().join(".cache/universal-os/pages")
}

/// Nobody can say of a kept page which file it is from, so all of them go.
pub fn forget_pages() -> std::io::Result<()> {
    match std::fs::remove_dir_all(pages()) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// What "pdfinfo" says: how many pages there are, and how high they are for their width.
fn facts(text: &str) -> Option<(u64, f64)> {
    let field = |name: &str| text.lines().find_map(|line| line.strip_prefix(name)).map(str::trim);
    let mut size = field("Page size:").unwrap_or_default().split(' ').filter_map(|word| word.parse::<f64>().ok());
    let (width, height) = (size.next().unwrap_or(595.0), size.next().unwrap_or(842.0));
    // A page can lie on its side.
    let is_turned = matches!(field("Page rot:"), Some("90" | "270"));
    let shape = if is_turned { width / height } else { height / width };
    Some((field("Pages:")?.parse().ok()?, if shape.is_finite() { shape.clamp(0.05, 20.0) } else { 1.414 }))
}

/// A page of a PDF file as a picture. With the first one comes how many there are. The pages of a
/// file in a folder with a password are kept nowhere, so the answer has the picture itself.
pub fn page(path: &str, number: u64) -> Answer<Value> {
    let full = existing(path)?;
    let about = full.metadata().map_err(why)?;
    if !about.is_file() || number == 0 || number > 100_000 {
        return Err("This page cannot be shown".into());
    }
    let shown = || Room::new().show(&full, "/in/file");
    let mut answer = json!({});
    if number == 1 {
        let done = thumbs::ask(shown().command("/usr/bin/pdfinfo", ["/in/file"]), Input::Nothing).ok_or("This file cannot be read")?;
        if done.errors.contains("Incorrect password") {
            return Err("This file has a password. Open it to type the password.".into());
        }
        let (pages, shape) = facts(&String::from_utf8_lossy(&done.text)).ok_or("This file is damaged, or it is not a PDF file")?;
        answer = json!({ "pages": pages, "shape": shape });
    }
    let is_secret = vault::around(&full).is_some();
    let short = format!(".cache/universal-os/pages/{}.jpg", thumbs::md5(format!("{}|{}|{}|{number}", full.display(), about.mtime(), about.len()).as_bytes()));
    let place = home().join(&short);
    if is_secret || !place.exists() {
        let _turn = thumbs::Turn::wait();
        let number = number.to_string();
        // Without a name for the result, the tool writes the picture itself.
        let args = ["-q", "-jpeg", "-jpegopt", "quality=88", "-cropbox", "-scale-to-x", WIDTH, "-scale-to-y", "-1", "-f", &number, "-l", &number, "-singlefile", "/in/file"];
        let picture = thumbs::ask(shown().command("/usr/bin/pdftoppm", args), Input::Nothing).map(|done| done.text);
        let picture = picture.filter(|bytes| bytes.starts_with(b"\xff\xd8")).ok_or("This page cannot be shown")?;
        if is_secret {
            answer["picture"] = data_address("image/jpeg", &picture);
            return Ok(answer);
        }
        thumbs::keep(&place, &picture)?;
        thumbs::tidy(place.parent().unwrap_or(&place), MOST_PAGES);
    }
    answer["picture"] = short.into();
    Ok(answer)
}

/// Lines without the empty ones that the tags of a document leave behind.
fn neat(text: &str) -> String {
    let mut lines = String::new();
    let mut empty = 0;
    let tidy = |part: &str| part.split([' ', '\u{a0}', '\u{c}']).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    for line in text.lines() {
        // The cells of a table stay a little apart.
        let line = line.split('\t').map(tidy).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("   ");
        empty = if line.is_empty() { empty + 1 } else { 0 };
        if empty < 2 && !(line.is_empty() && lines.is_empty()) {
            lines.push_str(&line);
            lines.push('\n');
        }
    }
    lines.truncate(lines.trim_end().len());
    lines
}

/// The words of a document, without its looks.
pub fn words(path: &str) -> Answer<Value> {
    const NONE: &str = "There is no text in this file that can be shown";
    let full = existing(path)?;
    let about = full.metadata().map_err(why)?;
    let end = full.extension().and_then(|end| end.to_str()).unwrap_or_default().to_lowercase();
    let reader = words::reader(&end).filter(|_| about.is_file()).ok_or(NONE)?;
    let mut text = neat(&words::whole(&full, about.len(), reader, &AtomicBool::new(false)).ok_or(NONE)?);
    if text.is_empty() {
        return Err(NONE.into());
    }
    let is_long = text.len() > MOST_WORDS;
    if is_long {
        text.truncate((0..=MOST_WORDS).rev().find(|at| text.is_char_boundary(*at)).unwrap_or(0));
    }
    Ok(json!({ "text": text, "more": is_long }))
}

/// A font as it is. The browser checks it before it draws a single letter.
pub fn font(path: &str) -> Answer<Value> {
    let full = existing(path)?;
    let about = full.metadata().map_err(why)?;
    let end = full.extension().and_then(|end| end.to_str()).unwrap_or_default().to_lowercase();
    if !about.is_file() || about.len() > LARGEST_FONT || !["ttf", "otf", "woff", "woff2"].contains(&end.as_str()) {
        return Err("This font cannot be shown".into());
    }
    Ok(base64(&std::fs::read(full).map_err(why)?).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shape_of_a_page_is_known() {
        let text = "Title:           A\nPages:           12\nEncrypted:       no\nPage size:       595.28 x 841.89 pts (A4)\nPage rot:        0\n";
        let (pages, shape) = facts(text).unwrap();
        assert_eq!((pages, (shape * 100.0).round()), (12, 141.0));
        assert!(facts(&text.replace("rot:        0", "rot:        90")).unwrap().1 < 1.0);
        assert!(facts("Syntax Error: no trailer").is_none());
    }

    /// Looks at real files, in the folder "Lab" of the home folder: try-finding.yml made them.
    #[test]
    #[ignore]
    fn lab() {
        let mut names: Vec<_> = std::fs::read_dir(home().join("Lab")).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        for name in names {
            let path = format!("Lab/{name}");
            let start = std::time::Instant::now();
            let small = thumbs::thumb(&path, false);
            println!("LAB {name}: small picture {small:?} in {} ms", start.elapsed().as_millis());
            if let Ok(Value::String(place)) = small {
                std::fs::copy(home().join(place), format!("/tmp/pictures/{name}.png")).unwrap();
            }
            if name.ends_with(".pdf") {
                let start = std::time::Instant::now();
                let first = page(&path, 1);
                println!("LAB   page 1 {first:?} in {} ms, page 2 {:?}", start.elapsed().as_millis(), page(&path, 2));
                if let Ok(first) = first {
                    std::fs::copy(home().join(first["picture"].as_str().unwrap()), format!("/tmp/pictures/{name}.jpg")).unwrap();
                }
            }
            let start = std::time::Instant::now();
            match words(&path) {
                Ok(all) => println!("LAB   words in {} ms, more: {}: {:?}", start.elapsed().as_millis(), all["more"], all["text"].as_str().unwrap().chars().take(160).collect::<String>()),
                Err(error) => println!("LAB   {error}"),
            }
        }
    }

    #[test]
    fn words_come_in_neat_lines() {
        assert_eq!(neat(" \n\n Hello   you \n\n\n \n last\u{a0} one\n\n"), "Hello you\n\nlast one");
        assert_eq!(neat(" \n "), "");
        assert_eq!(neat("Lion \t 30\t\t\n"), "Lion   30");
    }
}
