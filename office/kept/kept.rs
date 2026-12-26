//! What a Word, Excel or PowerPoint file has that saving it in this program would drop.
//!
//! The file is opened and saved once in memory, without the edits of the user, and the two
//! packages are compared: what is missing then is missing because the program does not know it.
//! `office/fetch.sh` of Universal OS copies this file into the programs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// The parts of a package: name and content.
pub type Parts = BTreeMap<String, Vec<u8>>;

/// Parts that say something to the user. The first match counts.
const PARTS: &[(&str, &str)] = &[
    ("vbaproject", "macros"),
    ("vbadata", "macros"),
    ("/macrosheets/", "macros"),
    ("/dialogsheets/", "macros"),
    ("_xmlsignatures/", "digital signatures"),
    ("/chartsheets/", "chart sheets"),
    ("/charts/chart", "charts"),
    ("/chartex", "charts"),
    ("/diagrams/data", "SmartArt"),
    (".glb", "3D models"),
    ("/slicer", "slicers"),
    ("/timeline", "timelines"),
    ("/pivottables/", "pivot tables"),
    ("/pivotcache/", "pivot tables"),
    ("/model/", "the data model"),
    ("/querytables/", "data connections"),
    ("/connections.xml", "data connections"),
    ("/externallinks/", "links to other workbooks"),
    ("/ctrlprops/", "form controls"),
    ("/activex/", "form controls"),
    ("/richdata/", "pictures and data types in cells"),
    ("/ink/", "ink drawings"),
    ("/embeddings/", "embedded files"),
    ("/threadedcomments/", "comments"),
    ("/comments", "comments"),
    ("/notesslides/", "notes"),
    ("/glossary/document", "building blocks"),
    ("/fonts/", "embedded fonts"),
    ("/webextensions/", "add-ins"),
    ("customui/", "custom ribbon tabs"),
];

/// Tags in the text, the sheets and the slides. `true`: every single one counts. `false`: only
/// when none is left, because neighbours may be joined.
const TAGS: &[(&str, bool, &str)] = &[
    ("w:drawing", true, "pictures and shapes"),
    ("w:pict", true, "pictures and shapes"),
    ("w:object", true, "embedded files"),
    ("m:oMath", true, "equations"),
    ("w:footnoteReference", true, "footnotes"),
    ("w:endnoteReference", true, "endnotes"),
    ("w:commentReference", true, "comments"),
    ("w:altChunk", true, "inserted documents"),
    ("w:ins", false, "tracked changes"),
    ("w:del", false, "tracked changes"),
    ("w:sdt", false, "content controls"),
    ("w:tbl", true, "tables"),
    ("am3d:model3d", true, "3D models"),
    ("conditionalFormatting", false, "conditional formatting"),
    ("dataValidation", false, "rules for what a cell accepts"),
    ("f", false, "formulas"),
    ("hyperlink", false, "links"),
    ("x14:sparklineGroup", false, "sparklines"),
    ("p:pic", true, "pictures"),
    ("p:sp", true, "shapes"),
    ("p:cxnSp", true, "shapes"),
    ("p:graphicFrame", true, "tables and charts"),
    ("p:transition", false, "slide transitions"),
    ("p:timing", false, "animations"),
    ("xdr:pic", true, "pictures"),
    ("xdr:sp", true, "shapes"),
    ("xdr:cxnSp", true, "shapes"),
    ("xdr:graphicFrame", true, "charts"),
    ("xdr:style", false, "the look of drawn shapes"),
    ("a:hlinkClick", false, "links"),
];

/// What `before` has and `after` has not, in words, each word once.
pub fn dropped(before: &Parts, after: &Parts) -> Vec<&'static str> {
    let mut words = Vec::new();
    let mut say = |word| {
        if !words.contains(&word) {
            words.push(word);
        }
    };
    let (had, has) = (kinds(before), kinds(after));
    for (word, n) in &had {
        if *n > has.get(word).copied().unwrap_or(0) {
            say(*word);
        }
    }
    // The same picture twice may become one part, so the content counts and not the number.
    let pictures = |parts: &Parts| -> BTreeSet<Vec<u8>> { media(parts).map(|(_, bytes)| bytes.clone()).collect() };
    if !pictures(before).is_subset(&pictures(after)) {
        say("pictures and media");
    }
    let (had, has) = (tags(before), tags(after));
    // Old drawings may come back as new ones.
    let drawings = |n: &[usize]| n[0] + n[1];
    for (i, (_, each, word)) in TAGS.iter().enumerate() {
        let lost = match i {
            0 => drawings(&had) > drawings(&has),
            1 => false,
            _ if *each => had[i] > has[i],
            _ => had[i] > 0 && has[i] == 0,
        };
        if lost {
            say(*word);
        }
    }
    if !text(before).is_subset(&text(after)) {
        say("some of the text");
    }
    words
}

/// A file as it was when it was looked at: where, when written, how long.
type Seen = (PathBuf, Option<SystemTime>, u64);
static LOOKED_AT: Mutex<Vec<(Seen, Vec<&'static str>)>> = Mutex::new(Vec::new());

/// What saving over the file at `path` would drop. `again` opens and saves its content, `parts`
/// takes a package apart. The answer is kept until the file changes.
pub fn on_disk(path: &Path, parts: fn(&[u8]) -> Option<Parts>, again: impl FnOnce(&[u8]) -> Option<Vec<u8>>) -> Vec<&'static str> {
    let ours = ["docx", "docm", "dotx", "dotm", "xlsx", "xlsm", "xltx", "xltm", "pptx", "potx", "ppsx"];
    let end = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let Some(info) = std::fs::metadata(path).ok().filter(|_| ours.contains(&end.as_str())) else { return Vec::new() };
    let seen = (path.to_path_buf(), info.modified().ok(), info.len());
    if let Ok(list) = LOOKED_AT.lock()
        && let Some((_, words)) = list.iter().find(|(s, _)| *s == seen)
    {
        return words.clone();
    }
    let Ok(before) = std::fs::read(path) else { return Vec::new() };
    // A file with a password is no package, and nothing can be said about it.
    if !before.starts_with(b"PK") {
        return Vec::new();
    }
    let has = || again(&before).and_then(|after| parts(&after));
    let words = match parts(&before).and_then(|had| Some((had, has()?))) {
        Some((had, has)) => dropped(&had, &has),
        None => vec!["parts that could not be checked"],
    };
    if let Ok(mut list) = LOOKED_AT.lock() {
        list.retain(|(s, _)| s.0 != seen.0);
        list.push((seen, words.clone()));
    }
    words
}

fn kinds(parts: &Parts) -> BTreeMap<&'static str, usize> {
    let mut out = BTreeMap::new();
    for name in parts.keys() {
        let name = format!("/{}", name.to_ascii_lowercase());
        if name.ends_with(".rels") {
            continue;
        }
        if let Some((_, word)) = PARTS.iter().find(|(part, _)| name.contains(part)) {
            *out.entry(*word).or_insert(0) += 1;
        }
    }
    out
}

fn media(parts: &Parts) -> impl Iterator<Item = (&String, &Vec<u8>)> {
    parts.iter().filter(|(name, _)| name.to_ascii_lowercase().contains("/media/"))
}

/// Every word that somebody can read. Signs between words do not count: they have more than one
/// spelling in such files. A number or date that a slide fills in by itself does not count either.
fn text(parts: &Parts) -> BTreeSet<String> {
    let mut words = BTreeSet::new();
    for (name, bytes) in parts {
        let name = name.to_ascii_lowercase();
        let ours = ["word/document", "word/header", "word/footer", "word/footnotes", "word/endnotes", "word/comments", "xl/sharedstrings",
            "xl/worksheets/", "xl/comments", "xl/drawings/", "ppt/slides/", "ppt/notesslides/"];
        if !name.ends_with(".xml") || !ours.iter().any(|start| name.starts_with(start)) {
            continue;
        }
        let xml = String::from_utf8_lossy(bytes);
        let (mut line, mut skip) = (String::new(), 0usize);
        for piece in xml.split('<').skip(1) {
            let (tag, after) = piece.split_once('>').unwrap_or((piece, ""));
            let (tag, closed) = (tag.split([' ', '\n', '\r', '\t']).next().unwrap_or(""), tag.ends_with('/'));
            match tag.trim_end_matches('/') {
                "mc:Fallback" | "a:fld" | "rPh" if !closed => skip += 1,
                "/mc:Fallback" | "/a:fld" | "/rPh" => skip = skip.saturating_sub(1),
                "w:t" | "w:delText" | "a:t" | "m:t" | "t" if !closed && skip == 0 => line.push_str(after),
                "/w:p" | "/a:p" | "/si" | "/is" | "w:tab" | "w:br" | "w:cr" | "w:sym" | "w:noBreakHyphen" | "w:softHyphen" | "a:br" => {
                    line.push(' ')
                }
                _ => {}
            }
        }
        words.extend(plain(&line).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned));
    }
    words
}

/// The text with its signs instead of their XML names.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        let (name, next) = after.split_once(';').unwrap_or((after, ""));
        let number = name.strip_prefix("#x").map(|n| u32::from_str_radix(n, 16)).or(name.strip_prefix('#').map(str::parse));
        out.push(number.and_then(|n| n.ok()).and_then(char::from_u32).unwrap_or(' '));
        rest = next;
    }
    out + rest
}

/// How often each of `TAGS` is in the text, the sheets and the slides.
fn tags(parts: &Parts) -> Vec<usize> {
    let mut out = vec![0; TAGS.len()];
    for (name, bytes) in parts {
        let name = name.to_ascii_lowercase();
        let text = name.strip_prefix("word/").is_some_and(|n| {
            ["document", "header", "footer", "footnotes", "endnotes"].iter().any(|p| n.starts_with(p)) && n.ends_with(".xml")
        });
        let sheet = name.starts_with("xl/worksheets/") && name.ends_with(".xml");
        let slide = name.starts_with("ppt/slides/") && name.ends_with(".xml");
        let drawing = name.starts_with("xl/drawings/") && name.ends_with(".xml");
        if text || sheet || slide || drawing {
            count(bytes, &mut out);
        }
    }
    out
}

fn count(xml: &[u8], out: &mut [usize]) {
    let mut at = 0;
    // The picture for old programs, beside the real one.
    let mut spare = 0usize;
    while let Some(i) = xml[at..].iter().position(|b| *b == b'<') {
        at += i + 1;
        let end = xml[at..].iter().position(|b| matches!(b, b' ' | b'>' | b'\n' | b'\r' | b'\t')).map_or(xml.len(), |n| at + n);
        let tag = &xml[at..end];
        if tag == b"mc:Fallback" {
            spare += 1;
        } else if tag == b"/mc:Fallback" {
            spare = spare.saturating_sub(1);
        } else if spare == 0 {
            let tag = tag.strip_suffix(b"/").unwrap_or(tag);
            if let Some(i) = TAGS.iter().position(|(name, ..)| name.as_bytes() == tag) {
                out[i] += 1;
            }
        }
        at = end;
    }
}

/// What the program tells before it writes over the file.
pub fn message(words: &[&str], program: &str) -> String {
    format!(
        "This file has something that {program} cannot keep: {}. If you save over the file, it is gone from it. Save a copy to keep the original as it is.",
        words.join(", ")
    )
}

/// The start of [`message`], to know it again.
pub fn is_message(text: &str) -> bool {
    text.starts_with("This file has something that ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(list: &[(&str, &str)]) -> Parts {
        list.iter().map(|(name, text)| (name.to_string(), text.as_bytes().to_vec())).collect()
    }

    #[test]
    fn nothing_is_dropped_when_everything_is_there() {
        let file = parts(&[
            ("word/document.xml", "<w:body><w:drawing/><w:ins a='1'/></w:body>"),
            ("word/media/image1.png", "x"),
            ("word/charts/chart1.xml", ""),
        ]);
        assert!(dropped(&file, &file).is_empty());
    }

    #[test]
    fn missing_parts_have_a_name() {
        let before = parts(&[
            ("xl/workbook.xml", ""),
            ("xl/slicers/slicer1.xml", ""),
            ("xl/slicerCaches/slicerCache1.xml", ""),
            ("xl/slicers/_rels/slicer1.xml.rels", ""),
            ("xl/calcChain.xml", ""),
            ("xl/charts/chart1.xml", ""),
            ("xl/charts/chart2.xml", ""),
        ]);
        let after = parts(&[("xl/workbook.xml", ""), ("xl/charts/chart7.xml", "")]);
        assert_eq!(dropped(&before, &after), ["charts", "slicers"]);
    }

    #[test]
    fn a_picture_that_was_there_twice_may_be_there_once() {
        let before = parts(&[("word/media/image1.png", "x"), ("word/media/image2.png", "x"), ("word/media/image3.png", "y")]);
        assert!(dropped(&before, &parts(&[("word/media/a.png", "x"), ("word/media/b.png", "y")])).is_empty());
        assert_eq!(dropped(&before, &parts(&[("word/media/a.png", "x")])), ["pictures and media"]);
    }

    #[test]
    fn tags_are_counted_without_the_spare_picture() {
        let before = parts(&[(
            "word/document.xml",
            "<mc:AlternateContent><mc:Choice><w:drawing></w:drawing></mc:Choice><mc:Fallback><w:pict/></mc:Fallback></mc:AlternateContent><w:pict/>",
        )]);
        assert!(dropped(&before, &parts(&[("word/document.xml", "<w:drawing/><w:drawing/>")])).is_empty());
        assert_eq!(dropped(&before, &parts(&[("word/document.xml", "<w:drawing/>")])), ["pictures and shapes"]);
    }

    #[test]
    fn text_may_be_cut_in_other_pieces_but_not_missing() {
        let doc = |xml: &str| parts(&[("word/document.xml", xml)]);
        let before = doc("<w:p><w:t>Say &quot;he</w:t><w:t xml:space='preserve'>llo&quot; </w:t><w:tab/><w:t>\u{645}\u{631}\u{62d}\u{628}\u{627}</w:t></w:p>");
        assert!(dropped(&before, &doc("<w:p><w:t>\u{645}\u{631}\u{62d}\u{628}\u{627}</w:t></w:p><w:p><w:t>Say \"hello\"</w:t></w:p>")).is_empty());
        assert_eq!(dropped(&before, &doc("<w:p><w:t>Say hello</w:t></w:p>")), ["some of the text"]);
        let numbered = parts(&[("ppt/slides/slide1.xml", "<a:p><a:fld id='1'><a:t>7</a:t></a:fld></a:p>")]);
        assert!(dropped(&numbered, &parts(&[("ppt/slides/slide1.xml", "")])).is_empty());
        assert_eq!(plain("a&amp;b&#x41;&#66;&lt;"), "a bAB ");
    }

    #[test]
    fn the_look_of_shapes_in_a_sheet_counts() {
        let before = parts(&[("xl/drawings/drawing1.xml", "<xdr:sp><xdr:style/></xdr:sp>")]);
        assert_eq!(dropped(&before, &parts(&[("xl/drawings/drawing1.xml", "<xdr:sp/>")])), ["the look of drawn shapes"]);
    }

    #[test]
    fn neighbours_may_be_joined() {
        let before = parts(&[("word/document.xml", "<w:ins/><w:ins/><w:insideH/>")]);
        assert!(dropped(&before, &parts(&[("word/document.xml", "<w:ins/>")])).is_empty());
        assert_eq!(dropped(&before, &parts(&[("word/document.xml", "<w:insideH/>")])), ["tracked changes"]);
    }

    #[test]
    fn a_file_is_looked_at_again_only_when_it_changed() {
        let path = std::env::temp_dir().join(format!("kept-{}.docx", std::process::id()));
        // A package begins with "PK". The name of its only part stands behind that here.
        let pack = |bytes: &[u8]| Some(parts(&[(std::str::from_utf8(bytes).ok()?.strip_prefix("PK")?, "")]));
        let gone = |_: &[u8]| Some(b"PKword/document.xml".to_vec());
        std::fs::write(&path, "PKword/vbaProject.bin").unwrap();
        assert_eq!(on_disk(&path, pack, gone), ["macros"]);
        assert_eq!(on_disk(&path, pack, |_| panic!("again")), ["macros"]);
        std::fs::write(&path, "PKword/document.xml").unwrap();
        assert!(on_disk(&path, pack, gone).is_empty());
        std::fs::remove_file(&path).unwrap();
        assert!(on_disk(&path, pack, |_| panic!("no file")).is_empty());
        std::fs::write(&path, "PKword/styles.xml").unwrap();
        assert_eq!(on_disk(&path, pack, |_| None), ["parts that could not be checked"]);
        std::fs::write(&path, b"PK\xff damaged").unwrap();
        assert_eq!(on_disk(&path, pack, gone), ["parts that could not be checked"], "a package that cannot be read");
        std::fs::write(&path, "a file with a password").unwrap();
        assert!(on_disk(&path, |_| None, |_| panic!("no package")).is_empty());
        std::fs::remove_file(&path).unwrap();
        assert!(on_disk(Path::new("a.txt"), pack, |_| panic!("not ours")).is_empty());
    }

    #[test]
    fn the_message_is_known_again() {
        assert!(is_message(&message(&["slicers", "charts"], "Tables")));
        assert!(message(&["slicers", "charts"], "Tables").contains("slicers, charts"));
    }
}
