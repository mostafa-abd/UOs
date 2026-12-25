//! Scanners, by "scanimage" of SANE. Scanners of the last ten years need no driver: the part
//! "airscan" speaks the language that all of them know, over Wi-Fi and over a cable.
//!
//! scan.list            { ready, scanners: [{ id, name, sources, modes, resolutions, width, height }] }
//! scan.start           id, { mode, resolution, source, format, folder, name, x, y, width, height }
//!                      tells "scan" events { page, percent } and answers { files: [paths] }
//! scan.stop

use crate::files;
use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::{env, fs};

const PROGRAM: &str = "/usr/bin/scanimage";
/// Between the parts of a line. No name of a scanner has it.
const PART: char = '\u{1f}';
const FOLDER: &str = "Pictures/Scans";
/// A stack of paper can be long, but not endless.
const MOST_PAGES: usize = 500;

/// What the last search found. Only these can be used.
static FOUND: Mutex<Vec<Scanner>> = Mutex::new(Vec::new());
static WORK: Mutex<Option<Child>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, Default, PartialEq)]
struct Scanner {
    id: String,
    name: String,
    sources: Vec<String>,
    modes: Vec<String>,
    resolutions: Vec<u64>,
    /// The size of the glass in millimeters.
    size: (f64, f64),
}

/* ---------- What a scanner can do ---------- */

/// Finds "--mode Lineart|Gray|Color [Gray]" and returns "Lineart|Gray|Color".
fn choices<'a>(about: &'a str, option: &str) -> Option<&'a str> {
    let line = about.lines().map(str::trim).find_map(|line| line.strip_prefix(option)?.strip_prefix(' '))?;
    let end = line.rfind(" [").unwrap_or(line.len());
    Some(line[..end].trim())
}

fn words(about: &str, option: &str) -> Vec<String> {
    choices(about, option).into_iter().flat_map(|all| all.split('|')).map(|word| word.trim().to_owned()).filter(|word| !word.is_empty()).collect()
}

/// "75|150|300dpi", or "1..1200dpi (in steps of 1)", from which the usual ones are taken.
fn resolutions(about: &str) -> Vec<u64> {
    let Some(all) = choices(about, "--resolution") else { return Vec::new() };
    let number = |text: &str| text.trim().trim_end_matches("dpi").parse::<f64>().ok().map(|number| number as u64);
    if let Some((least, most)) = all.split(' ').next().and_then(|range| range.split_once("..")) {
        let (Some(least), Some(most)) = (number(least), number(most)) else { return Vec::new() };
        return [75, 100, 150, 200, 300, 600, 1200].into_iter().filter(|usual| (least..=most).contains(usual)).collect();
    }
    all.split('|').filter_map(number).collect()
}

/// The longer end of "0..215.9mm (in steps of 0.1)".
fn length(about: &str, option: &str) -> f64 {
    let range = choices(about, option).and_then(|range| range.split(' ').next()?.split_once(".."));
    range.and_then(|(_, most)| most.trim_end_matches("mm").parse().ok()).unwrap_or(0.0)
}

impl Scanner {
    fn read(id: &str, name: &str, about: &str) -> Self {
        Scanner {
            id: id.into(), name: name.into(), sources: words(about, "--source"), modes: words(about, "--mode"),
            resolutions: resolutions(about), size: (length(about, "-x"), length(about, "-y")),
        }
    }

    fn view(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "resolutions": self.resolutions, "width": self.size.0, "height": self.size.1,
            "sources": self.sources.iter().map(|source| json!({ "id": source, "name": source_name(source), "pages": is_feeder(source) })).collect::<Vec<_>>(),
            "modes": self.modes.iter().filter_map(|mode| Some(json!({ "id": mode_word(mode)?, "name": mode_name(mode_word(mode)?) }))).collect::<Vec<_>>(),
        })
    }

    /// What this scanner calls "color", "gray" or "lines".
    fn mode(&self, word: &str) -> Option<&str> {
        self.modes.iter().map(String::as_str).find(|mode| mode_word(mode) == Some(word))
    }
}

/// Each driver has words of its own for the same three things.
fn mode_word(mode: &str) -> Option<&'static str> {
    let mode = mode.to_ascii_lowercase();
    let has = |part: &str| mode.contains(part);
    if has("color") || has("colour") {
        Some("color")
    } else if has("gray") || has("grey") {
        Some("gray")
    } else if has("lineart") || has("black") || has("binary") {
        Some("lines")
    } else {
        None
    }
}

fn mode_name(word: &str) -> &'static str {
    match word {
        "color" => "Color",
        "gray" => "Gray",
        _ => "Black and white",
    }
}

fn is_feeder(source: &str) -> bool {
    let source = source.to_ascii_lowercase();
    source.contains("adf") || source.contains("feeder") || source.contains("duplex")
}

fn source_name(source: &str) -> &str {
    let lower = source.to_ascii_lowercase();
    match (is_feeder(source), lower.contains("duplex") || lower.contains("both")) {
        (true, true) => "Paper feeder, both sides",
        (true, false) => "Paper feeder",
        _ if lower.contains("flatbed") => "Glass",
        _ => source,
    }
}

/* ---------- Which there are ---------- */

fn is_there() -> bool {
    Path::new(PROGRAM).exists()
}

/// "Canon" and "MG3600 series" as "Canon MG3600 series". Many models say their maker themselves.
fn full_name(maker: &str, model: &str) -> String {
    let (maker, model) = (maker.trim(), model.trim());
    let is_known = !["", "Noname", "eSCL", "WSD"].contains(&maker) && !model.to_lowercase().starts_with(&maker.to_lowercase());
    if is_known { format!("{maker} {model}") } else { model.to_owned() }
}

fn parse_list(text: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let [id, maker, model] = line.split(PART).collect::<Vec<_>>()[..] else { continue };
        let name = full_name(maker, model);
        // A camera is no scanner, and one scanner often answers in two languages.
        if id.starts_with("v4l:") || id.starts_with('-') || id.is_empty() || found.iter().any(|(_, other)| *other == name) {
            continue;
        }
        found.push((id.to_owned(), name));
    }
    found
}

/// Looks for scanners, which takes some seconds. Without the programs for it, "ready" is false.
pub fn list() -> Answer<Value> {
    if !is_there() {
        return Ok(json!({ "ready": false, "scanners": [] }));
    }
    if BUSY.load(Ordering::SeqCst) {
        let known: Vec<Value> = FOUND.lock().unwrap().iter().map(Scanner::view).collect();
        return Ok(json!({ "ready": true, "scanners": known }));
    }
    let format = format!("%d{PART}%v{PART}%m%n");
    let text = run(PROGRAM, &["--formatted-device-list", &format], 60).unwrap_or_default();
    let found = parse_list(&text).into_iter().map(|(id, name)| {
        let about = run(PROGRAM, &["--device-name", &id, "--all-options"], 30).unwrap_or_default();
        Scanner::read(&id, &name, &about)
    });
    let found: Vec<Scanner> = found.collect();
    let view: Vec<Value> = found.iter().map(Scanner::view).collect();
    *FOUND.lock().unwrap() = found;
    Ok(json!({ "ready": true, "scanners": view }))
}

/* ---------- A scan ---------- */

struct Wish {
    args: Vec<String>,
    /// Pages come from a feeder until it is empty.
    many: bool,
    format: &'static str,
}

/// Turns what the page wishes into arguments. Everything has to be in the lists of the scanner.
fn wish(scanner: &Scanner, options: &Value) -> Answer<Wish> {
    let mut args = vec!["--device-name".to_owned(), scanner.id.clone()];
    if !scanner.modes.is_empty() {
        let word = options["mode"].as_str().unwrap_or("color");
        let mode = scanner.mode(word).or_else(|| scanner.mode("color")).or_else(|| scanner.mode("gray"));
        args.extend(mode.map(|mode| ["--mode".to_owned(), mode.to_owned()]).into_iter().flatten());
    }
    if let Some(wanted) = options["resolution"].as_u64().or(Some(300)).filter(|_| !scanner.resolutions.is_empty()) {
        let nearest = scanner.resolutions.iter().min_by_key(|one| one.abs_diff(wanted)).unwrap();
        args.extend(["--resolution".to_owned(), nearest.to_string()]);
    }
    let source = match options["source"].as_str() {
        Some(source) => Some(scanner.sources.iter().find(|known| *known == source).ok_or("This scanner has no such place for paper")?),
        None => scanner.sources.iter().find(|source| !is_feeder(source)).or(scanner.sources.first()),
    };
    args.extend(source.map(|source| ["--source".to_owned(), source.clone()]).into_iter().flatten());
    for (key, option, most) in [("x", "-l", scanner.size.0), ("y", "-t", scanner.size.1), ("width", "-x", scanner.size.0), ("height", "-y", scanner.size.1)] {
        if let Some(value) = options[key].as_f64().filter(|value| (0.0..=most).contains(value)) {
            args.extend([option.to_owned(), format!("{value:.1}")]);
        }
    }
    let format = match options["format"].as_str().unwrap_or("png") {
        "png" => "png",
        "jpeg" | "jpg" => "jpg",
        "pdf" => "pdf",
        _ => return Err("Unknown kind of file".into()),
    };
    Ok(Wish { args, many: source.is_some_and(|source| is_feeder(source)), format })
}

/// Reads "Progress: 12.3%" and "Scanning page 2", which end in both kinds of line ends.
fn follow(output: impl Read, mut tell: impl FnMut(usize, u64)) -> String {
    let (mut line, mut last, mut page, mut told) = (Vec::new(), String::new(), 1, (0, 101));
    for byte in std::io::BufReader::new(output).bytes().map_while(Result::ok) {
        if byte != b'\r' && byte != b'\n' {
            line.push(byte);
            continue;
        }
        let text = String::from_utf8_lossy(&line).trim().to_owned();
        line.clear();
        if let Some(number) = text.strip_prefix("Scanning page ") {
            page = number.parse().unwrap_or(page);
        } else if let Some(percent) = text.strip_prefix("Progress: ").and_then(|text| text.trim_end_matches('%').parse::<f64>().ok()) {
            let now = (page, percent.clamp(0.0, 100.0) as u64);
            if now != told {
                tell(now.0, now.1);
                told = now;
            }
        } else if text.starts_with("scanimage: ") {
            last = text["scanimage: ".len()..].to_owned();
        }
    }
    last
}

/// What the words of SANE mean for somebody who stands in front of the scanner.
fn plain(reason: &str) -> String {
    let texts = [
        ("out of documents", "There is no paper in the feeder"),
        ("Document feeder jammed", "The paper is stuck"),
        ("cover is open", "The scanner is open"),
        ("Device busy", "The scanner is busy. Try again in a moment"),
        ("Invalid argument", "The scanner is not there any more. Is it on?"),
        ("Error during device I/O", "The scanner does not answer. Is it on, and in the same network?"),
        ("Access to resource has been denied", "The scanner refused. It may be locked"),
    ];
    let known = texts.iter().find(|(part, _)| reason.contains(part)).map(|(_, text)| (*text).to_owned());
    known.unwrap_or_else(|| if reason.is_empty() { "The scanner stopped".into() } else { reason.to_owned() })
}

/// Pages wait here until all of them are there. It is in memory.
fn draft_folder() -> Answer<PathBuf> {
    let base = env::var_os("XDG_RUNTIME_DIR").map_or_else(env::temp_dir, PathBuf::from);
    let folder = base.join("universal-os-scan");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).map_err(files::why)?;
    Ok(folder)
}

fn pages_in(folder: &Path) -> Vec<PathBuf> {
    let mut pages: Vec<PathBuf> = (1..=MOST_PAGES).map(|page| folder.join(page.to_string())).take_while(|page| page.exists()).collect();
    // The last one can be cut off when the scan was stopped.
    pages.retain(|page| page.metadata().is_ok_and(|about| about.len() > 0));
    pages
}

pub fn start(id: &str, options: &Value, tell: impl FnMut(Value)) -> Answer<Value> {
    let scanner = FOUND.lock().unwrap().iter().find(|scanner| scanner.id == id).cloned().ok_or("This scanner is not there any more")?;
    let wish = wish(&scanner, options)?;
    let folder = options["folder"].as_str().unwrap_or(FOLDER);
    if folder == FOLDER {
        fs::create_dir_all(files::home().join(FOLDER)).map_err(files::why)?;
    }
    let folder = files::existing(folder)?;
    let name = match options["name"].as_str() {
        Some(name) => files::good_name(name)?.to_owned(),
        None => format!("Scan {}", run("date", &["+%Y-%m-%d at %H.%M.%S"], 5)?.trim()),
    };
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("The scanner is still at work".into());
    }
    let result = scan(&wish, &folder, &name, tell);
    BUSY.store(false, Ordering::SeqCst);
    result
}

fn scan(wish: &Wish, folder: &Path, name: &str, mut tell: impl FnMut(Value)) -> Answer<Value> {
    STOPPED.store(false, Ordering::SeqCst);
    let draft = draft_folder()?;
    let kind = if wish.format == "png" { "png" } else { "jpeg" };
    let mut command = Command::new(PROGRAM);
    command.args(&wish.args).args(["--progress", "--format", kind, &format!("--batch={}/%d", draft.display())]);
    if !wish.many {
        command.arg("--batch-count=1");
    }
    let child = command.env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn();
    let mut child = child.map_err(|error| format!("The scanner did not start: {error}"))?;
    let errors = child.stderr.take();
    *WORK.lock().unwrap() = Some(child);
    let reason = errors.map(|errors| follow(errors, |page, percent| tell(json!({ "page": page, "percent": percent })))).unwrap_or_default();
    if let Some(mut child) = WORK.lock().unwrap().take() {
        let _ = child.wait();
    }
    let mut pages = pages_in(&draft);
    let stopped = STOPPED.load(Ordering::SeqCst);
    if stopped {
        pages.pop();
    }
    let result = if pages.is_empty() {
        Err(if stopped { "The scan was stopped".into() } else { plain(&reason) })
    } else {
        keep(&pages, folder, name, wish.format)
    };
    let _ = fs::remove_dir_all(draft);
    result
}

/// Puts the pages into the folder of the user: one PDF, or one picture for each page.
fn keep(pages: &[PathBuf], folder: &Path, name: &str, format: &str) -> Answer<Value> {
    let mut kept = Vec::new();
    if format == "pdf" {
        let pictures = pages.iter().map(|page| fs::read(page).map_err(files::why)).collect::<Answer<Vec<_>>>()?;
        let to = files::free(folder, &format!("{name}.pdf"));
        fs::write(&to, crate::pdf::from_jpegs(&pictures)?).map_err(files::why)?;
        kept.push(to);
    } else {
        for page in pages {
            let to = files::free(folder, &format!("{name}.{format}"));
            fs::copy(page, &to).map_err(files::why)?;
            kept.push(to);
        }
    }
    Ok(json!({ "files": kept.iter().filter_map(|file| files::page_path(file)).collect::<Vec<_>>() }))
}

/// The scanner first brings its lamp back, so it gets the signal that a person would send.
pub fn stop() -> Answer<Value> {
    STOPPED.store(true, Ordering::SeqCst);
    if let Some(child) = WORK.lock().unwrap().as_ref() {
        unsafe { libc::kill(child.id() as i32, libc::SIGINT) };
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABOUT: &str = "
All options specific to device `airscan:e0:Canon':
  Standard:
    --resolution 75|150|300|600dpi [300]
        Sets the resolution of the scanned image.
    --mode Lineart|Gray|Color [Color]
        Selects the scan mode (e.g., lineart, monochrome, or color).
    --source Flatbed|ADF|ADF Duplex [Flatbed]
        Selects the scan source (such as a document-feeder).
  Geometry:
    -l 0..215.9mm [0]
        Top-left x position of scan area.
    -t 0..297mm [0]
    -x 0..215.9mm [215.9]
    -y 0..297mm [297]
";

    #[test]
    fn a_scanner_says_what_it_can() {
        let scanner = Scanner::read("airscan:e0:Canon", "Canon", ABOUT);
        assert_eq!(scanner.resolutions, [75, 150, 300, 600]);
        assert_eq!(scanner.sources, ["Flatbed", "ADF", "ADF Duplex"]);
        assert_eq!(scanner.size, (215.9, 297.0));
        let view = scanner.view();
        assert_eq!(view["sources"][2], json!({ "id": "ADF Duplex", "name": "Paper feeder, both sides", "pages": true }));
        assert_eq!(view["modes"][0], json!({ "id": "lines", "name": "Black and white" }));
        assert_eq!(resolutions("    --resolution 1..1200dpi (in steps of 1) [50]"), [75, 100, 150, 200, 300, 600, 1200]);
        assert!(resolutions("nothing").is_empty());
    }

    #[test]
    fn a_wish_becomes_arguments() {
        let scanner = Scanner::read("a", "A", ABOUT);
        let args = |options: Value| wish(&scanner, &options).map(|wish| wish.args.join(" "));
        assert_eq!(args(json!({})).unwrap(), "--device-name a --mode Color --resolution 300 --source Flatbed");
        let feeder = wish(&scanner, &json!({ "source": "ADF", "mode": "lines", "resolution": 310, "format": "pdf" })).unwrap();
        assert_eq!(feeder.args.join(" "), "--device-name a --mode Lineart --resolution 300 --source ADF");
        assert!(feeder.many && feeder.format == "pdf");
        assert!(args(json!({ "width": 100, "height": 500 })).unwrap().ends_with("-x 100.0"));
        assert!(args(json!({ "source": "--help" })).is_err());
        assert!(args(json!({ "format": "exe" })).is_err());
    }

    #[test]
    fn each_scanner_is_there_once() {
        let line = |id: &str, maker: &str, model: &str| format!("{id}{PART}{maker}{PART}{model}\n");
        let text = [
            line("v4l:/dev/video0", "Noname", "Camera"), line("escl:https://1.2.3.4", "Canon", "MG3600"),
            line("airscan:e0:Canon MG3600", "eSCL", "Canon MG3600"), line("test:0", "Noname", "frontend-tester"), "broken\n".into(),
        ];
        let names: Vec<String> = parse_list(&text.concat()).into_iter().map(|(_, name)| name).collect();
        assert_eq!(names, ["Canon MG3600", "frontend-tester"]);
    }

    #[test]
    fn progress_and_problems_are_read() {
        let text = "Scanning infinity pages, incrementing by 1, numbering from 1\nScanning page 1\nProgress: 0.0%\rProgress: 50.5%\rProgress: 50.9%\r\nScanning page 2\nProgress: 1.0%\rscanimage: sane_start: Document feeder out of documents\n";
        let mut seen = Vec::new();
        let reason = follow(text.as_bytes(), |page, percent| seen.push((page, percent)));
        assert_eq!(seen, [(1, 0), (1, 50), (2, 1)]);
        assert_eq!(plain(&reason), "There is no paper in the feeder");
        assert_eq!(plain(""), "The scanner stopped");
    }
}
