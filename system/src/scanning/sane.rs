//! Older scanners, by "scanimage" of SANE, which knows several thousand models.

use super::{Scanner, Source, Wish};
use crate::run::{run, Answer};
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

const PROGRAM: &str = "/usr/bin/scanimage";
/// Between the parts of a line. No name of a scanner has it.
const PART: char = '\u{1f}';

static WORK: Mutex<Option<Child>> = Mutex::new(None);

pub fn is_there() -> bool {
    Path::new(PROGRAM).exists()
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

fn source(id: String) -> Source {
    let lower = id.to_ascii_lowercase();
    let both = lower.contains("duplex") || lower.contains("both");
    let pages = both || lower.contains("adf") || lower.contains("feeder");
    let name = match (pages, both) {
        (true, true) => "Paper feeder, both sides".into(),
        (true, false) => "Paper feeder".into(),
        _ if lower.contains("flatbed") => "Glass".into(),
        _ => id.clone(),
    };
    Source { id, name, pages }
}

fn read(id: &str, name: &str, about: &str) -> Scanner {
    let mut modes: Vec<String> = Vec::new();
    for word in words(about, "--mode").iter().filter_map(|mode| mode_word(mode)) {
        if !modes.iter().any(|mode| mode == word) {
            modes.push(word.into());
        }
    }
    Scanner {
        id: format!("sane {id}"), name: name.into(), sources: words(about, "--source").into_iter().map(source).collect(), modes,
        resolutions: resolutions(about), size: (length(about, "-x"), length(about, "-y")),
    }
}

/* ---------- Which there are ---------- */

/// "Canon" and "MG3600 series" as "Canon MG3600 series". Many models say their maker themselves.
fn full_name(maker: &str, model: &str) -> String {
    let (maker, model) = (maker.trim(), model.trim());
    let is_known = !["", "Noname", "eSCL", "WSD"].contains(&maker) && !model.to_lowercase().starts_with(&maker.to_lowercase());
    if is_known { format!("{maker} {model}") } else { model.to_owned() }
}

fn parse_list(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for line in text.lines() {
        let [id, maker, model] = line.split(PART).collect::<Vec<_>>()[..] else { continue };
        // A camera is no scanner, and those with eSCL are found without SANE.
        if !id.is_empty() && !["v4l:", "escl:", "-"].iter().any(|start| id.starts_with(start)) {
            found.push((id.to_owned(), full_name(maker, model)));
        }
    }
    found
}

pub fn find() -> Vec<Scanner> {
    if !is_there() {
        return Vec::new();
    }
    let format = format!("%d{PART}%v{PART}%m%n");
    let text = run(PROGRAM, &["--formatted-device-list", &format], 60).unwrap_or_default();
    let about = |id: &str| run(PROGRAM, &["--device-name", id, "--all-options"], 30).unwrap_or_default();
    parse_list(&text).into_iter().map(|(id, name)| read(&id, &name, &about(&id))).collect()
}

/* ---------- A scan ---------- */

fn arguments(device: &str, wish: &Wish, about: &str) -> Vec<String> {
    let mut args = vec!["--device-name".to_owned(), device.to_owned()];
    let mut add = |option: &str, value: String| args.extend([option.to_owned(), value]);
    if let Some(mode) = words(about, "--mode").into_iter().find(|mode| mode_word(mode).is_some() && mode_word(mode) == wish.mode.as_deref()) {
        add("--mode", mode);
    }
    if let Some(resolution) = wish.resolution {
        add("--resolution", resolution.to_string());
    }
    if let Some(source) = &wish.source {
        add("--source", source.id.clone());
    }
    let (x, y, width, height) = wish.area;
    if width > 0.0 && height > 0.0 {
        for (option, value) in [("-l", x), ("-t", y), ("-x", width), ("-y", height)] {
            add(option, format!("{value:.1}"));
        }
    }
    args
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
        } else if let Some(reason) = text.strip_prefix("scanimage: ") {
            last = reason.to_owned();
        }
    }
    last
}

/// Brings the pages into the folder as "1", "2" and so on, and returns why it ended.
pub fn scan(device: &str, wish: &Wish, folder: &Path, tell: impl FnMut(usize, u64)) -> Answer<String> {
    let about = run(PROGRAM, &["--device-name", device, "--all-options"], 30)?;
    let mut command = Command::new(PROGRAM);
    let format = if wish.format == "png" { "png" } else { "jpeg" };
    command.args(arguments(device, wish, &about)).args(["--progress", "--format", format, &format!("--batch={}/%d", folder.display())]);
    if !wish.source.as_ref().is_some_and(|source| source.pages) {
        command.arg("--batch-count=1");
    }
    let child = command.env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn();
    let mut child = child.map_err(|error| format!("The scanner did not start: {error}"))?;
    let errors = child.stderr.take();
    *WORK.lock().unwrap() = Some(child);
    let reason = errors.map(|errors| follow(errors, tell)).unwrap_or_default();
    if let Some(mut child) = WORK.lock().unwrap().take() {
        let _ = child.wait();
    }
    Ok(reason)
}

/// The scanner first brings its lamp back, so it gets the signal that a person would send.
pub fn stop() {
    if let Some(child) = WORK.lock().unwrap().as_ref() {
        unsafe { libc::kill(child.id() as i32, libc::SIGINT) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        let scanner = read("genesys:1", "Canon", ABOUT);
        assert_eq!((scanner.id.as_str(), scanner.size), ("sane genesys:1", (215.9, 297.0)));
        assert_eq!((scanner.resolutions.clone(), scanner.modes.clone()), (vec![75, 150, 300, 600], ["lines", "gray", "color"].map(str::to_owned).to_vec()));
        assert_eq!(scanner.sources[2], Source { id: "ADF Duplex".into(), name: "Paper feeder, both sides".into(), pages: true });
        assert_eq!(resolutions("    --resolution 1..1200dpi (in steps of 1) [50]"), [75, 100, 150, 200, 300, 600, 1200]);
        assert!(resolutions("nothing").is_empty());

        let wish = scanner.wish(&json!({ "source": "ADF", "mode": "lines", "format": "png", "width": 100 })).unwrap();
        let words = arguments("genesys:1", &wish, ABOUT).join(" ");
        assert_eq!(words, "--device-name genesys:1 --mode Lineart --resolution 300 --source ADF -l 0.0 -t 0.0 -x 100.0 -y 297.0");
    }

    #[test]
    fn cameras_and_others_are_left_out() {
        let line = |id: &str, maker: &str, model: &str| format!("{id}{PART}{maker}{PART}{model}\n");
        let text = [line("v4l:/dev/video0", "Noname", "Camera"), line("escl:https://1.2.3.4", "Canon", "MG3600"), line("genesys:1", "Canon", "LiDE 60"), "broken\n".into()];
        assert_eq!(parse_list(&text.concat()), [("genesys:1".to_owned(), "Canon LiDE 60".to_owned())]);
        assert_eq!(full_name("HP", "hp ScanJet"), "hp ScanJet");
    }

    #[test]
    fn progress_and_problems_are_read() {
        let text = "Scanning infinity pages, incrementing by 1, numbering from 1\nScanning page 1\nProgress: 0.0%\rProgress: 50.5%\rProgress: 50.9%\r\nScanning page 2\nProgress: 1.0%\rscanimage: sane_start: Document feeder out of documents\n";
        let mut seen = Vec::new();
        let reason = follow(text.as_bytes(), |page, percent| seen.push((page, percent)));
        assert_eq!(seen, [(1, 0), (1, 50), (2, 1)]);
        assert_eq!(reason, "sane_start: Document feeder out of documents");
    }
}
