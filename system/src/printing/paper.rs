//! Makes a PDF of everything that can be printed. Brave draws it, because it is there anyway and
//! knows every script and every kind of picture. It runs without a window, in a folder of its own,
//! without scripts and without a network.

use crate::files;
use crate::run::{run, Answer};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const BROWSER: &str = "/opt/brave.com/brave/brave";
const LARGEST_TEXT: u64 = 8 << 20;

/// The PDF, and whether it is only there for this print.
pub struct Sheet {
    pub path: PathBuf,
    is_ours: bool,
}

impl Drop for Sheet {
    fn drop(&mut self) {
        // CUPS has its own copy by now.
        if self.is_ours {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub fn scratch() -> Answer<PathBuf> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or("There is no place for the pages")?.join("universal-os-print");
    fs::create_dir_all(&folder).map_err(files::why)?;
    Ok(folder)
}

pub fn clear() {
    if let Some(folder) = std::env::var_os("XDG_RUNTIME_DIR") {
        let _ = fs::remove_dir_all(PathBuf::from(folder).join("universal-os-print"));
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The address of a file for a page. Everything but plain letters is written as its number.
fn address(path: &Path) -> String {
    let mut text = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/._-".contains(&byte) { text.push(byte as char) } else { text += &format!("%{byte:02X}") }
    }
    text
}

fn papers(name: &str) -> &'static str {
    match name.to_lowercase().split(['.', '_']).next().unwrap_or_default() {
        "letter" => "letter",
        "legal" => "legal",
        "a3" => "A3",
        "a5" => "A5",
        "a6" => "105mm 148mm",
        "4x6" => "4in 6in",
        "5x7" => "5in 7in",
        _ => "A4",
    }
}

fn page(wish: &Value, margin: &str, body: &str) -> String {
    let paper = papers(wish["paper"].as_str().unwrap_or_default());
    let way = if wish["landscape"] == true { "landscape" } else { "portrait" };
    let title = escape(wish["title"].as_str().unwrap_or_default());
    format!(
        "<!doctype html><meta charset=\"utf-8\"><title>{title}</title><style>@page{{size:{paper} {way};margin:{margin}}}html{{print-color-adjust:exact}}body{{margin:0;color:#000;background:#fff;font:11pt/1.5 Inter,system-ui,sans-serif;overflow-wrap:anywhere}}img{{max-width:100%}}table{{border-collapse:collapse}}</style>{body}"
    )
}

/// A page with this file in it, or null for a file that is a PDF already.
fn page_of(file: &Path, wish: &Value) -> Answer<Option<String>> {
    let mut start = [0; 5];
    let is_pdf = fs::File::open(file).and_then(|mut file| std::io::Read::read_exact(&mut file, &mut start)).is_ok() && &start == b"%PDF-";
    if is_pdf {
        return Ok(None);
    }
    match files::kind_of(file, false) {
        "picture" => {
            let picture = format!("<style>body{{display:grid;place-items:center;height:100vh}}img{{max-height:100vh;object-fit:contain}}</style><img src=\"{}\">", address(file));
            Ok(Some(page(wish, "8mm", &picture)))
        }
        "text" => {
            if fs::metadata(file).map_err(files::why)?.len() > LARGEST_TEXT {
                return Err("This text is too long to print".into());
            }
            let text = String::from_utf8_lossy(&fs::read(file).map_err(files::why)?).into_owned();
            Ok(Some(page(wish, "18mm 16mm", &format!("<pre dir=\"auto\" style=\"margin:0;white-space:pre-wrap;font:9.5pt/1.5 'JetBrains Mono','DejaVu Sans Mono',monospace\">{}</pre>", escape(&text)))))
        }
        _ => Err("Open this file and print it from its own app".into()),
    }
}

fn draw(html: &str) -> Answer<Sheet> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let folder = scratch()?;
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let (source, target, data) = (folder.join(format!("{number}.html")), folder.join(format!("{number}.pdf")), folder.join(format!("data-{number}")));
    fs::write(&source, html).map_err(files::why)?;
    let result = run(BROWSER, &[
        "--headless=new", &format!("--user-data-dir={}", data.display()), "--no-first-run", "--no-default-browser-check", "--disable-gpu", "--disable-breakpad",
        "--disable-extensions", "--disable-sync", "--disable-background-networking", "--host-resolver-rules=MAP * ~NOTFOUND", "--blink-settings=scriptEnabled=false",
        "--no-pdf-header-footer", &format!("--print-to-pdf={}", target.display()), &address(&source),
    ], 90);
    let _ = fs::remove_file(&source);
    let _ = fs::remove_dir_all(&data);
    let sheet = Sheet { path: target, is_ours: true };
    if fs::metadata(&sheet.path).is_ok_and(|about| about.len() > 0) {
        return Ok(sheet);
    }
    Err(result.err().map_or("The pages could not be drawn".into(), |reason| format!("The pages could not be drawn ({reason})")))
}

/// `wish` has the path of a file, or html that one of our apps made.
pub fn pdf(wish: &Value) -> Answer<Sheet> {
    if let Some(html) = wish["html"].as_str() {
        return draw(&page(wish, "18mm 16mm", html));
    }
    let file = files::existing(wish["path"].as_str().unwrap_or_default())?;
    match page_of(&file, wish)? {
        None => Ok(Sheet { path: file, is_ours: false }),
        Some(html) => draw(&html),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_page_has_its_paper_and_nothing_of_the_text_is_markup() {
        let page = page(&json!({ "title": "<b>", "paper": "Letter", "landscape": true }), "1cm", "");
        assert!(page.contains("size:letter landscape") && page.contains("&lt;b&gt;"));
        assert_eq!(papers("iso_a5_148x210mm"), "A4");
        assert_eq!((papers("A5"), papers("")), ("A5", "A4"));
    }

    #[test]
    fn names_of_files_do_not_end_an_address() {
        assert_eq!(address(Path::new("/home/a/b\" c#1.png")), "file:///home/a/b%22%20c%231.png");
    }
}
