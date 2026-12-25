//! The text that is in a file: plain text, the documents of offices, e-books and PDF files.

use super::fold::Fold;
use super::{sheet, zip};
use crate::archives::room::Room;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Of a very long file only the beginning is read.
const MOST_TEXT: u64 = 8 << 20;
/// Larger documents are full of pictures. Their names can still be found.
const LARGEST: u64 = 150 << 20;
const PDF_TIME: Duration = Duration::from_secs(12);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reader {
    Text,
    Markup,
    Rich,
    Zip,
    Pdf,
}

/// How a file is read, by the end of its name.
pub fn reader(end: &str) -> Option<Reader> {
    Some(match end {
        "txt" | "md" | "log" | "csv" | "tsv" | "json" | "xml" | "ini" | "conf" | "cfg" | "toml" | "yaml" | "yml" | "sh" | "py"
        | "js" | "mjs" | "jsx" | "ts" | "tsx" | "css" | "rs" | "c" | "h" | "cpp" | "hpp" | "java" | "kt" | "go" | "rb" | "php"
        | "lua" | "sql" | "tex" | "srt" | "vtt" | "diff" | "patch" | "vcf" | "ics" | "eml" | "bib" | "org" | "rst" | "bat" | "ps1" => {
            Reader::Text
        }
        "html" | "htm" | "xhtml" | "fb2" => Reader::Markup,
        "rtf" => Reader::Rich,
        "docx" | "docm" | "xlsx" | "xlsm" | "pptx" | "pptm" | "odt" | "ods" | "odp" | "ott" | "epub" => Reader::Zip,
        "pdf" => Reader::Pdf,
        _ => return None,
    })
}

/// The parts of a document that hold its text.
fn is_text_part(name: &str) -> bool {
    let is_page = |folder: &str| name.strip_prefix(folder).is_some_and(|rest| rest.ends_with(".xml") && !rest.contains('/'));
    matches!(name, "word/document.xml" | "word/footnotes.xml" | "word/endnotes.xml" | "content.xml")
        || is_page("ppt/slides/")
        || is_page("ppt/notesSlides/")
        || (!name.starts_with("META-INF/") && [".xhtml", ".html", ".htm"].iter().any(|end| name.ends_with(end)))
}

/// Tags that can stand in the middle of a word.
const INSIDE_WORDS: [&str; 16] = [
    "span", "r", "rPr", "t", "b", "i", "u", "a", "em", "strong", "font", "proofErr", "lastRenderedPageBreak", "lang", "bookmarkStart", "bookmarkEnd",
];

/// Tags that begin a new line.
const LINES: [&str; 13] = ["p", "br", "h", "h1", "h2", "h3", "h4", "h5", "h6", "li", "tr", "table-row", "title"];

const CELLS: [&str; 4] = ["table-cell", "td", "th", "tc"];

/// The words between the tags. The end of a paragraph or a cell parts two words, and the cells of
/// a table stay in one line.
fn plain(markup: &str, text: &mut String) {
    let mut rest = markup;
    let mut is_in_cell = false;
    while let Some(at) = rest.find('<') {
        text.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('>') else { return };
        let tag = &rest[at + 1..at + end];
        rest = &rest[at + end + 1..];
        let name = tag.trim_start_matches('/').split(|letter: char| letter.is_whitespace() || letter == '/').next().unwrap_or_default();
        // Scripts and styles of a web page are no text.
        if matches!(name, "script" | "style") && !tag.starts_with('/') && !tag.ends_with('/') {
            rest = &rest[rest.find("</").unwrap_or(0)..];
        }
        let name = name.rsplit(':').next().unwrap_or_default();
        if CELLS.contains(&name) {
            is_in_cell = !tag.starts_with('/') && !tag.ends_with('/');
            text.push(if is_in_cell { ' ' } else { '\t' });
        } else if !INSIDE_WORDS.contains(&name) {
            let is_line = LINES.contains(&name) && (tag.starts_with('/') || name == "br") && !is_in_cell;
            text.push(if is_line { '\n' } else { ' ' });
        }
    }
    text.push_str(rest);
}

/// "&amp;" is "&". Only the few names that every such file knows, and numbers.
fn decode(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        plain.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(12).position(|byte| byte == b';');
        let letter = end.and_then(|end| match &rest[1..end] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            name => {
                let number = name.strip_prefix('#')?;
                let number = match number.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16),
                    None => number.parse(),
                };
                char::from_u32(number.ok()?)
            }
        });
        plain.push(letter.unwrap_or('&'));
        rest = &rest[if letter.is_some() { end.unwrap_or(0) + 1 } else { 1 }..];
    }
    plain.push_str(rest);
    plain
}

/// The text of a RTF file, without the names of its fonts and colors.
fn from_rich(source: &[u8]) -> String {
    let (mut text, mut at, mut depth, mut silent) = (String::new(), 0, 0i32, None::<i32>);
    let mut skip = 0;
    while let Some(&byte) = source.get(at) {
        at += 1;
        match byte {
            b'{' => {
                depth += 1;
                if source[at..].starts_with(b"\\*") {
                    silent = silent.or(Some(depth));
                }
            }
            b'}' => {
                if silent == Some(depth) {
                    silent = None;
                }
                depth -= 1;
            }
            b'\\' => {
                let Some(&next) = source.get(at) else { break };
                if next == b'\'' {
                    let code = source.get(at + 1..at + 3).and_then(|code| u8::from_str_radix(std::str::from_utf8(code).ok()?, 16).ok());
                    at += 3;
                    if skip > 0 {
                        skip -= 1;
                    } else if silent.is_none() {
                        text.push(code.map_or(' ', |code| encoding_rs::WINDOWS_1252.decode(&[code]).0.chars().next().unwrap_or(' ')));
                    }
                    continue;
                }
                if !next.is_ascii_alphabetic() {
                    at += 1;
                    if silent.is_none() {
                        text.push(if next == b'~' { ' ' } else { next as char });
                    }
                    continue;
                }
                let letters = source[at..].iter().take_while(|byte| byte.is_ascii_alphabetic()).count();
                let word = &source[at..at + letters];
                at += letters;
                let digits = source[at..].iter().take_while(|byte| byte.is_ascii_digit() || **byte == b'-').count();
                let number: i32 = std::str::from_utf8(&source[at..at + digits]).ok().and_then(|digits| digits.parse().ok()).unwrap_or(0);
                at += digits;
                if source.get(at) == Some(&b' ') {
                    at += 1;
                }
                match word {
                    b"fonttbl" | b"colortbl" | b"stylesheet" | b"info" | b"pict" => silent = silent.or(Some(depth)),
                    b"par" | b"line" | b"row" if silent.is_none() => text.push('\n'),
                    b"par" | b"line" | b"tab" | b"cell" | b"row" => text.push(' '),
                    b"u" if silent.is_none() => {
                        text.extend(char::from_u32(number.rem_euclid(65536) as u32));
                        // One letter for programs that do not know this one follows.
                        skip = 1;
                    }
                    _ => {}
                }
            }
            b'\r' | b'\n' => {}
            _ if skip > 0 => skip -= 1,
            _ if silent.is_none() => text.push(if byte.is_ascii() { byte as char } else { ' ' }),
            _ => {}
        }
    }
    text
}

/// Text in UTF-8, in UTF-16 with its mark, or in the old alphabet of Windows for this file.
fn from_bytes(bytes: &[u8]) -> Option<String> {
    if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return Some(encoding.decode(bytes).0.into_owned());
    }
    // A file with zeros is no text, whatever its name says.
    if bytes.iter().take(4096).any(|byte| *byte == 0) {
        return None;
    }
    let end = bytes.len() as u64 == MOST_TEXT;
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.to_owned()),
        // The end can have been cut in the middle of a letter.
        Err(error) if end && error.valid_up_to() + 4 > bytes.len() => Some(String::from_utf8_lossy(&bytes[..error.valid_up_to()]).into_owned()),
        Err(_) => Some(encoding_rs::WINDOWS_1256.decode(bytes).0.into_owned()),
    }
}

fn from_zip(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let parts = zip::parts(&mut file)?;
    if parts.iter().any(|part| part.name == "xl/workbook.xml") {
        return from_workbook(&mut file, &parts);
    }
    let (mut markup, mut text) = (0, String::new());
    for part in parts.iter().filter(|part| is_text_part(&part.name)) {
        let Some(bytes) = zip::unpack(&mut file, part) else { continue };
        markup += bytes.len() as u64;
        plain(&String::from_utf8_lossy(&bytes), &mut text);
        text.push(' ');
        if markup > 6 * MOST_TEXT || text.len() as u64 > MOST_TEXT {
            break;
        }
    }
    Some(decode(&text))
}

fn from_workbook(file: &mut File, parts: &[zip::Part]) -> Option<String> {
    let mut read = |part: &zip::Part| zip::unpack(file, part).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let list = parts.iter().find(|part| part.name == "xl/sharedStrings.xml").and_then(&mut read).unwrap_or_default();
    let strings = sheet::strings(&list, plain);
    let mut text = String::new();
    for part in parts.iter().filter(|part| part.name.starts_with("xl/worksheets/") && part.name.ends_with(".xml")) {
        sheet::add(&read(part).unwrap_or_default(), &strings, &mut text);
        text.push('\n');
        if text.len() as u64 > MOST_TEXT {
            break;
        }
    }
    // Some programs write their sheets in another way. Then at least the words are known.
    if text.trim().is_empty() {
        text = strings.join("\n");
    }
    Some(decode(&text))
}

/// PDF files come from everywhere, so the tool that reads them works in a closed room.
fn from_pdf(path: &Path, stop: &AtomicBool) -> Option<String> {
    let args = ["-q", "-enc", "UTF-8", "-l", "400", "/in/file.pdf", "-"];
    let mut tool = Room::new().show(path, "/in/file.pdf").command("/usr/bin/pdftotext", args);
    let mut tool = tool.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let pipe = tool.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.take(MOST_TEXT).read_to_end(&mut bytes);
        bytes
    });
    let end = Instant::now() + PDF_TIME;
    while !reader.is_finished() {
        if stop.load(Ordering::Relaxed) || Instant::now() > end {
            let _ = tool.kill();
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    let _ = tool.kill();
    let _ = tool.wait();
    Some(String::from_utf8_lossy(&reader.join().ok()?).into_owned())
}

/// The text of a file as a search compares it, or nothing when it cannot be read.
pub fn read(path: &Path, size: u64, reader: Reader, fold: &Fold, stop: &AtomicBool) -> Option<String> {
    whole(path, size, reader, stop).map(|text| fold.text(&text))
}

/// The text of a file as it is written.
pub fn whole(path: &Path, size: u64, reader: Reader, stop: &AtomicBool) -> Option<String> {
    if size == 0 || size > LARGEST {
        return None;
    }
    let bytes = || {
        let mut bytes = Vec::new();
        File::open(path).ok()?.take(MOST_TEXT).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    };
    Some(match reader {
        Reader::Zip => from_zip(path)?,
        Reader::Pdf => from_pdf(path, stop)?,
        Reader::Rich => from_rich(&bytes()?),
        Reader::Text => from_bytes(&bytes()?)?,
        Reader::Markup => {
            let mut text = String::new();
            plain(&from_bytes(&bytes()?)?, &mut text);
            decode(&text)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_as(name: &str, bytes: &[u8]) -> String {
        let path = std::env::temp_dir().join(format!("universal-os-words-{}-{name}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let reader = reader(name.rsplit('.').next().unwrap()).unwrap();
        let text = read(&path, bytes.len() as u64, reader, &Fold::new(), &AtomicBool::new(false)).unwrap_or_default();
        std::fs::remove_file(path).unwrap();
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn documents_give_their_text() {
        let word = r#"<w:p><w:r><w:t>Hel</w:t></w:r><w:proofErr/><w:r><w:t>lo Ros&amp;Co</w:t></w:r></w:p><w:p><w:t>&#1605;&#x631;حبا</w:t></w:p>"#;
        let file = zip::pack(&[("[Content_Types].xml", "<no/>"), ("word/styles.xml", "<a>style</a>"), ("word/document.xml", word)]);
        assert_eq!(read_as("a.docx", &file), "hello ros&co مرحبا");
        let file = zip::pack(&[("ppt/slides/slide1.xml", "<a:t>One</a:t>"), ("ppt/slides/_rels/slide1.xml", "<a>no</a>"), ("ppt/slides/slide2.xml", "<a:t>Two</a:t>")]);
        assert_eq!(read_as("b.pptx", &file), "one two");
        let file = zip::pack(&[("content.xml", "<text:p>Line <text:span>on</text:span>e</text:p><text:p>two</text:p>")]);
        assert_eq!(read_as("c.odt", &file), "line one two");
        assert_eq!(read_as("d.docx", b"PK\x05\x06 not a document"), "");
        let sheet = r#"<row><c t="s"><v>0</v></c><c><v>12.5</v></c></row>"#;
        let file = zip::pack(&[("xl/workbook.xml", ""), ("xl/sharedStrings.xml", "<sst><si><t>Rent &amp; food</t></si></sst>"), ("xl/worksheets/sheet1.xml", sheet)]);
        assert_eq!(read_as("e.xlsx", &file), "rent & food 12.5");
        let file = zip::pack(&[("xl/workbook.xml", ""), ("xl/sharedStrings.xml", "<sst><si><t>Rent</t></si></sst>"), ("xl/worksheets/sheet1.xml", "<x:c/>")]);
        assert_eq!(read_as("f.xlsx", &file), "rent");
    }

    #[test]
    fn a_paragraph_is_a_line() {
        let mut text = String::new();
        plain("<p>One <b>t</b>wo</p><p>three<br/>four</p><td>a</td><td>b</td>", &mut text);
        assert_eq!(text.lines().map(str::trim).collect::<Vec<_>>(), ["One two", "three", "four", "a\t b"]);
        text.clear();
        plain("<table:table-row><table:table-cell><text:p>Lion</text:p></table:table-cell><table:table-cell/><table:table-cell><text:p>30</text:p></table:table-cell></table:table-row><p>x</p>", &mut text);
        assert_eq!(text.split_whitespace().collect::<Vec<_>>(), ["Lion", "30", "x"]);
        assert_eq!(text.lines().count(), 2);
        assert_eq!(from_rich(br"{\rtf1 one\par two}"), "one\ntwo");
    }

    #[test]
    fn text_is_read_in_its_alphabet() {
        assert_eq!(read_as("a.txt", "Größe 5".as_bytes()), "große 5");
        assert_eq!(read_as("b.txt", b"\xff\xfeH\0i\0"), "hi");
        assert_eq!(read_as("c.txt", b"\xe3\xd1\xcd\xc8\xc7"), "مرحبا");
        assert_eq!(read_as("d.txt", b"MZ\0\0binary"), "");
        assert_eq!(read_as("e.html", b"<style>a{color:red}</style><p>Some <b>bo</b>ld</p><script>let a = 1</script>text"), "some bold text");
        let rich = br"{\rtf1{\fonttbl{\f0 Times;}}{\*\generator Other;}\f0 Plain \b bold\b0  \'e9t\'e9\par \u1605?\u1585?}";
        assert_eq!(read_as("f.rtf", rich), "plain bold ete مر");
    }

    /// A small PDF file with one page. The tool finds its parts itself, without a table of them.
    fn page(text: &str) -> String {
        let words = format!("BT /F1 24 Tf 72 700 Td ({text}) Tj ET");
        format!(
            "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
             3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>endobj\n\
             4 0 obj<</Length {}>>stream\n{words}\nendstream endobj\n5 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj\n\
             trailer<</Root 1 0 R/Size 6>>\n%%EOF\n",
            words.len()
        )
    }

    #[test]
    fn a_pdf_gives_its_words() {
        assert_eq!(read_as("a.pdf", page("Annual Report").as_bytes()), "annual report");
        assert_eq!(read_as("b.pdf", b"%PDF-1.4 broken"), "");
    }

    #[test]
    fn only_the_ends_that_can_be_read_are_read() {
        assert_eq!(reader("pdf"), Some(Reader::Pdf));
        assert_eq!(reader("jpg"), None);
    }
}
