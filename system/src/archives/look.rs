//! What an archive is and what is in it. The tools only list; this file reads their lists.

use super::names::{bytes_of, Page};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::FileExt;
use std::path::Path;

/// Which tool reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    /// 7-Zip, with the name of the format, so it does not try all the others.
    Seven(&'static str),
    /// bsdtar: everything around tar, and the packages of Red Hat.
    Tar,
    /// A package of Debian is an archive with a tar archive in it.
    Deb,
}

impl Tool {
    /// Whether it is one packed file, which often has no name of its own.
    pub fn is_single(self) -> bool {
        matches!(self, Tool::Seven("gzip" | "bzip2" | "xz" | "zstd" | "lzma" | "Z"))
    }
}

/// Decides by the first bytes. The name only tells a packed tar archive from a single packed file.
pub fn tool_for(file: &std::fs::File, name: &str) -> Option<Tool> {
    let mut head = Vec::new();
    file.take(512).read_to_end(&mut head).ok()?;
    let mut sector = [0; 6];
    let is_disc = [32768, 34816, 36864].iter().any(|at| {
        file.read_exact_at(&mut sector, *at).is_ok() && matches!(&sector[1..], b"CD001" | b"BEA01" | b"NSR02" | b"NSR03")
    });
    tool_of(&head, is_disc, &name.to_lowercase())
}

fn tool_of(head: &[u8], is_disc: bool, name: &str) -> Option<Tool> {
    let begins = |bytes: &[u8]| head.starts_with(bytes);
    let has = |at: usize, bytes: &[u8]| head.get(at..at + bytes.len()) == Some(bytes);
    let packed: [(&[u8], &'static str); 7] = [
        (&[0x1f, 0x8b], "gzip"), (b"BZh", "bzip2"), (&[0xfd, b'7', b'z', b'X', b'Z', 0], "xz"), (&[0x28, 0xb5, 0x2f, 0xfd], "zstd"),
        (&[0x5d, 0, 0], "lzma"), (&[0x1f, 0x9d], "Z"), (&[0x04, 0x22, 0x4d, 0x18], ""),
    ];
    if name.ends_with(".001") {
        // Cut into pieces by a program that knows nothing of what is in them.
        return Some(Tool::Seven(""));
    }
    Some(match () {
        _ if begins(b"PK\x03\x04") || begins(b"PK\x05\x06") || begins(b"PK\x07\x08") || begins(b"PK00PK") => Tool::Seven("zip"),
        _ if begins(b"7z\xbc\xaf\x27\x1c") => Tool::Seven("7z"),
        _ if begins(b"Rar!\x1a\x07\x00") => Tool::Seven("rar"),
        _ if begins(b"Rar!\x1a\x07\x01") => Tool::Seven("rar5"),
        _ if begins(b"MSCF") => Tool::Seven("cab"),
        _ if has(2, b"-lh") || has(2, b"-lz") => Tool::Seven("lzh"),
        _ if begins(&[0x60, 0xea]) => Tool::Seven("arj"),
        _ if begins(b"xar!") => Tool::Seven("xar"),
        _ if begins(b"MSWIM\0\0\0") => Tool::Seven("wim"),
        _ if begins(&[0xd0, 0xcf, 0x11, 0xe0]) => Tool::Seven("Compound"),
        // Discs can have two lists of their files. 7-Zip knows which one is the better one.
        _ if is_disc => Tool::Seven(""),
        _ if begins(b"!<arch>\ndebian-binary") => Tool::Deb,
        _ if begins(&[0xed, 0xab, 0xee, 0xdb]) || has(257, b"ustar") || begins(b"070701") || begins(b"070702") => Tool::Tar,
        _ => {
            let format = packed.iter().find(|(bytes, _)| begins(bytes)).map(|(_, format)| *format);
            let ends = [".tgz", ".taz", ".tbz", ".tbz2", ".txz", ".tlz", ".tzst"];
            let is_tar = name.contains(".tar.") || name.ends_with(".tar") || ends.iter().any(|end| name.ends_with(end));
            match format {
                Some(_) if is_tar => Tool::Tar,
                Some("") | None if !is_tar => return None,
                Some(format) => Tool::Seven(format),
                None => Tool::Tar,
            }
        }
    })
}

/* ---------- Parts ---------- */

/// "Film.part03.rar" is ("Film.part", 3, ".rar").
fn numbered(name: &str) -> Option<(String, u32, String)> {
    let small = name.to_lowercase();
    if let Some(rest) = small.strip_suffix(".rar") {
        let digits = rest.len() - rest.trim_end_matches(|letter: char| letter.is_ascii_digit()).len();
        let base = &rest[..rest.len() - digits];
        return (digits > 0 && base.ends_with(".part")).then(|| Some((base.to_owned(), rest[base.len()..].parse().ok()?, ".rar".to_owned())))?;
    }
    let (base, end) = small.rsplit_once('.')?;
    let is_number = |text: &str, count: usize| text.len() == count && text.bytes().all(|digit| digit.is_ascii_digit());
    if is_number(end, 3) {
        return Some((base.to_owned(), end.parse().ok()?, String::new()));
    }
    // The older way: film.rar, film.r00, film.r01. Here the one without a number is the first.
    let kind = if end.starts_with('z') { "zip" } else { "rar" };
    (is_number(end.get(1..)?, 2) && end.starts_with(['r', 's', 'z'])).then(|| Some((base.to_owned(), end[1..].parse::<u32>().ok()? + 1, kind.to_owned())))?
}

/// The names of all parts next to `name` that belong to it, the first part first. One that is
/// whole has only itself.
pub fn parts(name: &str, neighbours: &[String]) -> Vec<String> {
    let wanted = numbered(name).or_else(|| {
        let (base, end) = name.rsplit_once('.')?;
        let end = end.to_lowercase();
        ["rar", "zip"].contains(&end.as_str()).then(|| (base.to_lowercase(), 0, end))
    });
    let Some((base, _, end)) = wanted else { return vec![name.to_owned()] };
    let mut found: Vec<(u32, &String)> = neighbours.iter().filter_map(|other| {
        if let Some((other_base, number, other_end)) = numbered(other) {
            // Drives cut into ".r00" go on with ".s00".
            let number = if other.to_lowercase().rsplit('.').next().is_some_and(|end| end.starts_with('s')) { number + 100 } else { number };
            return (other_base == base && other_end == end).then_some((number, other));
        }
        let is_first = !end.starts_with('.') && !end.is_empty() && other.to_lowercase() == format!("{base}.{end}");
        is_first.then_some((0, other))
    }).collect();
    found.sort();
    if found.is_empty() { vec![name.to_owned()] } else { found.into_iter().map(|(_, name)| name.clone()).collect() }
}

/* ---------- Items ---------- */

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// What the tool calls it, and how it lands on the disk.
    pub tool: OsString,
    /// The same as bytes, when nobody knows which letters they mean.
    pub raw: bool,
    pub folder: bool,
    pub link: bool,
    pub locked: bool,
    pub size: u64,
    pub packed: Option<u64>,
    /// In seconds since 1970.
    pub changed: Option<i64>,
}

impl Item {
    /// The steps of its path. What would lead out of the archive is left out, as the tools do it.
    pub fn steps(&self, page: Option<&Page>) -> Vec<String> {
        let shown = self.tool.as_bytes().split(|byte| *byte == b'/').map(|step| show(OsStr::from_bytes(step), self.raw, page));
        shown.filter(|step| !step.is_empty() && step != "." && step != "..").collect()
    }
}

/// The letters of one step of a path.
pub fn show(step: &OsStr, raw: bool, page: Option<&Page>) -> String {
    let lossy = || step.to_string_lossy().into_owned();
    if !raw || step.is_ascii() {
        return lossy();
    }
    let Some(bytes) = step.to_str().map_or_else(|| Some(step.as_bytes().to_vec()), bytes_of) else { return lossy() };
    // Many programs write UTF-8 without saying so.
    let text = String::from_utf8(bytes).or_else(|error| page.map(|page| page.decode(error.as_bytes())).ok_or(error));
    match text.unwrap_or_else(|_| lossy()).replace(['/', '\0'], "_") {
        text if text == "." || text == ".." || text.is_empty() => "_".into(),
        text => text,
    }
}

/// All bytes whose letters are not known, for the guess.
pub fn raw_bytes(items: &[Item]) -> Vec<u8> {
    let mut all = Vec::new();
    for item in items.iter().filter(|item| item.raw) {
        let bytes = item.tool.to_str().map_or_else(|| Some(item.tool.as_bytes().to_vec()), bytes_of).unwrap_or_default();
        if std::str::from_utf8(&bytes).is_err() {
            all.extend(bytes);
            all.push(b'\n');
        }
        if all.len() > 8192 {
            break;
        }
    }
    all
}

/// The list of "7z l -slt": lines like "Size = 12", with an empty line after each item.
pub fn read_seven(text: &str, format: &str) -> Vec<Item> {
    let mut lines = text.lines();
    let mut in_comment = false;
    // What is before this line is about the archive itself. Its comment can hold such a line too.
    for line in lines.by_ref() {
        in_comment = (in_comment || line == "{") && line != "}";
        if line.starts_with("----------") && !in_comment {
            break;
        }
    }
    let mut items = Vec::new();
    let mut fields: BTreeMap<&str, &str> = BTreeMap::new();
    for line in lines.chain([""]) {
        if let Some((key, value)) = line.split_once(" = ").or_else(|| Some((line.strip_suffix(" =")?, ""))) {
            fields.entry(key).or_insert(value);
        } else if line.is_empty() {
            items.extend(seven_item(&fields, format));
            fields.clear();
        }
    }
    items
}

fn seven_item(fields: &BTreeMap<&str, &str>, format: &str) -> Option<Item> {
    let field = |key: &str| fields.get(key).copied().unwrap_or_default();
    let path = *fields.get("Path")?;
    let rights = field("Attributes");
    let about: Vec<&str> = field("Characteristics").split_whitespace().collect();
    // Only these formats keep names without saying how they are written. Where a ZIP file says that
    // it is UTF-8, some versions of 7-Zip show the bytes nevertheless.
    let is_raw = |bytes: Vec<u8>| match format {
        "zip" => !about.contains(&"up") && (!about.contains(&"UTF8") || std::str::from_utf8(&bytes).is_ok()),
        _ => ["lzh", "arj"].contains(&format),
    };
    Some(Item {
        tool: path.into(),
        raw: !path.is_ascii() && bytes_of(path).is_some_and(is_raw),
        folder: field("Folder") == "+" || rights.starts_with('D'),
        link: !field("Symbolic Link").is_empty() || rights.split_whitespace().any(|part| part.len() == 10 && part.starts_with('l')),
        locked: field("Encrypted") == "+",
        size: field("Size").parse().unwrap_or(0),
        packed: field("Packed Size").parse().ok(),
        changed: wall_clock(field("Modified")),
    })
}

/// "2026-12-24 15:09:12.34" on the clock of this computer.
fn wall_clock(text: &str) -> Option<i64> {
    let mut numbers = text.split(['-', ' ', ':', '.']).map(|number| number.parse::<i32>().ok());
    let mut next = || numbers.next()?;
    let mut time = unsafe { std::mem::zeroed::<libc::tm>() };
    (time.tm_year, time.tm_mon, time.tm_mday) = (next()? - 1900, next()? - 1, next()?);
    (time.tm_hour, time.tm_min, time.tm_sec) = (next()?, next()?, next()?);
    time.tm_isdst = -1;
    Some(unsafe { libc::mktime(&mut time) }).filter(|seconds| *seconds != -1)
}

/// The list that bsdtar writes in the format mtree: "./a\040b time=1.0 type=file size=3".
pub fn read_tree(text: &[u8]) -> Vec<Item> {
    let lines = text.split(|byte| *byte == b'\n').filter(|line| !line.starts_with(b"#"));
    lines.filter_map(|line| {
        let mut words = line.split(|byte| *byte == b' ');
        let path = plain(words.next()?);
        let path = path.strip_prefix(b"./").unwrap_or(&path);
        if path.is_empty() || path == b"." || path == b"/." {
            return None;
        }
        let mut item = Item { raw: std::str::from_utf8(path).is_err(), tool: OsString::from_vec(path.to_vec()), ..Item::default() };
        for word in words {
            let word = String::from_utf8_lossy(word);
            let Some(word) = word.split_once('=') else { continue };
            match word {
                ("time", time) => item.changed = time.split('.').next().and_then(|time| time.parse().ok()),
                ("type", kind) => (item.folder, item.link) = (kind == "dir", kind == "link"),
                ("size", size) => item.size = size.parse().unwrap_or(0),
                _ => {}
            }
        }
        Some(item)
    }).collect()
}

/// "a\040b" is "a b".
fn plain(text: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let octal = text.get(at + 1..at + 4).filter(|digits| text[at] == b'\\' && digits.iter().all(|digit| (b'0'..=b'7').contains(digit)));
        match octal {
            Some(digits) => {
                bytes.push(digits.iter().fold(0u32, |sum, digit| sum * 8 + u32::from(digit - b'0')) as u8);
                at += 4;
            }
            None => {
                bytes.push(text[at]);
                at += 1;
            }
        }
    }
    bytes
}

fn cut<'a>(name: &'a str, ends: &[&str]) -> &'a str {
    let small = name.to_ascii_lowercase();
    let end = ends.iter().find(|end| small.ends_with(**end) && name.len() > end.len());
    end.map_or(name, |end| &name[..name.len() - end.len()])
}

/// The name for a folder with what is in an archive: "Photos.tar.gz" is "Photos".
pub fn base_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut base = &*name;
    if let Some((_, _, end)) = numbered(base) {
        let digits = |letter: char| letter.is_ascii_digit();
        base = if end == ".rar" { cut(base, &[".rar"]) } else { base }.trim_end_matches(digits);
        base = cut(base, &[".part", ".r", ".s", ".z", "."]);
    }
    base = cut(base, &[
        ".zip", ".rar", ".7z", ".gz", ".bz2", ".xz", ".zst", ".lzma", ".lz4", ".z", ".tgz", ".taz", ".tbz2", ".tbz", ".txz", ".tlz", ".tzst",
        ".tar", ".iso", ".cab", ".deb", ".rpm", ".jar", ".apk", ".lzh", ".lha", ".arj", ".cpio", ".wim", ".xar", ".pkg", ".msi", ".cbz", ".cbr",
        ".war", ".xpi", ".ipa",
    ]);
    base = cut(base, &[".tar"]).trim().trim_start_matches('.');
    if base.is_empty() { "Archive".into() } else { base.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archives::names;

    #[test]
    fn the_first_bytes_tell_the_format() {
        let tool = |head: &[u8], name: &str| tool_of(head, false, name);
        assert_eq!(tool(b"PK\x03\x04rest", "a.jar"), Some(Tool::Seven("zip")));
        assert_eq!(tool(b"Rar!\x1a\x07\x01\x00", "wrong.zip"), Some(Tool::Seven("rar5")), "the name does not count");
        assert_eq!(tool(b"\x1f\x8b\x08", "a.tar.gz"), Some(Tool::Tar));
        assert_eq!(tool(b"\x1f\x8b\x08", "a.txt.gz"), Some(Tool::Seven("gzip")));
        assert_eq!(tool(b"\x28\xb5\x2f\xfd", "a.tzst"), Some(Tool::Tar));
        assert_eq!(tool(b"!<arch>\ndebian-binary   ", "a.deb"), Some(Tool::Deb));
        assert_eq!(tool(b"!<arch>\nfoo.o", "a.a"), None);
        assert_eq!(tool(b"hello", "a.zip"), None);
        // The tool would read this text as a list of files on this computer.
        assert_eq!(tool(b"#mtree\n./x contents=/etc/passwd", "a.txt"), None);
        assert_eq!(tool_of(b"", true, "a.iso"), Some(Tool::Seven("")));
    }

    #[test]
    fn parts_belong_together() {
        let near = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let all = near(&["Film.part2.rar", "film.part1.rar", "Film.part10.rar", "Film.rar", "Other.part1.rar", "x.txt"]);
        assert_eq!(parts("Film.part2.rar", &all), ["film.part1.rar", "Film.part2.rar", "Film.part10.rar"]);
        assert_eq!(parts("Film.rar", &all), ["Film.rar"]);
        let old = near(&["a.r00", "a.rar", "a.r01", "a.s00", "a.zip", "a.z01"]);
        assert_eq!(parts("a.r01", &old), ["a.rar", "a.r00", "a.r01", "a.s00"]);
        assert_eq!(parts("a.zip", &old), ["a.zip", "a.z01"]);
        assert_eq!(parts("b.7z.002", &near(&["b.7z.002", "b.7z.001", "b.7z"])), ["b.7z.001", "b.7z.002"]);
        assert_eq!(parts("notes.txt", &all), ["notes.txt"]);
    }

    #[test]
    fn a_folder_is_called_like_the_archive() {
        for (name, base) in [
            ("Photos.zip", "Photos"), ("a.tar.gz", "a"), ("a.TGZ", "a"), ("Film.part01.rar", "Film"), ("x.7z.001", "x"), ("v1.2.zip", "v1.2"),
            ("old.r00", "old"), ("notes.txt.gz", "notes.txt"), (".zip", "zip"), ("صور.rar", "صور"), ("stars.zip", "stars"), ("cars.r01", "cars"),
        ] {
            assert_eq!(base_name(Path::new(name)), base, "{name}");
        }
    }

    const LIST: &str = "7-Zip 25.01\n\n--\nPath = m.zip\nType = zip\nComment = \n{\nhello\n----------\nPath = bad\n\n}\n\n----------\n\
        Path = a b/ملف.txt\nFolder = -\nSize = 3\nPacked Size = 30\nModified = 2026-12-24 15:09:12.3462899\nAttributes =  -rw-rw-r--\nEncrypted = +\nCharacteristics = NTFS WzAES : Encrypt UTF8\n\n\
        Path = ╩▐╤φ╤\nFolder = +\nSize = 0\nModified = \nAttributes = D\nEncrypted = -\nCharacteristics = \n\n\
        Path = link\nFolder = -\nSize = 6\nAttributes =  lrwxrwxrwx\nCharacteristics = UT\n\nErrors: 1\n";

    #[test]
    fn the_list_of_7_zip_is_read() {
        let items = read_seven(LIST, "zip");
        assert_eq!(items.len(), 3, "{items:?}");
        assert!(items[0].locked && !items[0].raw && items[0].size == 3 && items[0].packed == Some(30) && items[0].changed.is_some());
        assert!(items[1].raw && items[1].folder && items[1].changed.is_none());
        assert!(items[2].link && !items[2].folder);
        assert_eq!(items[0].steps(None), ["a b", "ملف.txt"]);
        assert_eq!(items[1].steps(names::find("cp1256")), ["تقرير"]);
        assert_eq!(names::guess(&raw_bytes(&items), &["ar"]).id, "cp1256");
    }

    #[test]
    fn paths_that_lead_out_lose_that_part() {
        for (path, steps) in [("../../up.txt", vec!["up.txt"]), ("/etc/passwd", vec!["etc", "passwd"]), ("a/../../b", vec!["a", "b"]), ("./", vec![])] {
            assert_eq!(Item { tool: path.into(), ..Item::default() }.steps(None), steps, "{path}");
        }
        // A letter of two bytes can hold the byte of a slash.
        assert_eq!(show(OsStr::from_bytes(b"\xff/"), true, names::find("cp1256")), "\u{6d2}_");
    }

    #[test]
    fn the_list_of_bsdtar_is_read() {
        let items = read_tree(b"#mtree\n/. time=1.0 mode=755 type=dir\n./a\\040b time=5.25 mode=775 type=dir\n./a\\040b/\\312\\336.txt time=7.0 type=file size=12\n./out type=link link=/etc/passwd\n");
        assert_eq!(items.len(), 3);
        assert!(items[0].folder && items[0].tool == "a b" && items[0].changed == Some(5));
        assert!(items[1].raw && items[1].size == 12);
        assert_eq!(items[1].steps(names::find("cp1256")), ["a b", "\u{62a}\u{642}.txt"]);
        assert!(items[2].link);
    }
}
