//! Scanners that need no driver. They speak eSCL, which is a few pages of the web: one says what
//! the scanner can, one takes a job, and one gives a page after the other.

use super::{Scanner, Source};
use crate::dnssd::{self, Offer};
use crate::run::{run_with, Answer};
use std::fs;
use std::path::Path;
use std::time::Duration;

const KINDS: [&str; 2] = ["_uscan._tcp", "_uscans._tcp"];
/// Where ipp-usb puts the scanners that are plugged in with a cable.
const CABLES: std::ops::Range<u16> = 60000..60006;
/// Sizes are written in these.
const PER_INCH: f64 = 300.0;

/* ---------- XML, as far as it is needed ---------- */

/// All parts with this name, whatever stands before the colon: "<scan:Width>10</scan:Width>".
fn parts<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let (mut found, mut rest) = (Vec::new(), text);
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let Some(end) = rest.find('>') else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        let full = tag.split([' ', '\n', '\t', '\r']).next().unwrap_or_default();
        if tag.ends_with('/') || full.rsplit(':').next() != Some(name) || full.starts_with('/') {
            continue;
        }
        let Some(stop) = after.find(&format!("</{full}>")) else { break };
        found.push(after[..stop].trim());
        rest = &after[stop..];
    }
    found
}

fn part<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    parts(text, name).first().copied()
}

fn count(text: &str, name: &str) -> f64 {
    part(text, name).and_then(|text| text.parse().ok()).unwrap_or(0.0)
}

/* ---------- What a scanner can do ---------- */

fn mode_word(mode: &str) -> Option<&'static str> {
    match mode {
        "RGB24" => Some("color"),
        "Grayscale8" => Some("gray"),
        "BlackAndWhite1" => Some("lines"),
        _ => None,
    }
}

fn mode_code(word: &str) -> &'static str {
    match word {
        "lines" => "BlackAndWhite1",
        "gray" => "Grayscale8",
        _ => "RGB24",
    }
}

fn resolutions(caps: &str) -> Vec<u64> {
    let mut all: Vec<u64> = parts(caps, "XResolution").iter().filter_map(|text| text.parse().ok()).collect();
    if let Some(range) = part(caps, "XResolutionRange") {
        let (least, most) = (count(range, "Min") as u64, count(range, "Max") as u64);
        all.extend([75, 100, 150, 200, 300, 600, 1200].into_iter().filter(|usual| (least..=most).contains(usual)));
    }
    all.sort_unstable();
    all.dedup();
    all
}

fn read(base: &str, name: &str, caps: &str) -> Option<Scanner> {
    let model = part(caps, "MakeAndModel").filter(|model| !model.is_empty());
    let mut scanner = Scanner { id: format!("escl {base}"), name: model.unwrap_or(name).to_owned(), ..Scanner::default() };
    let places = [
        ("Platen", "PlatenInputCaps", "Glass", false), ("Adf", "AdfSimplexInputCaps", "Paper feeder", true),
        ("Duplex", "AdfDuplexInputCaps", "Paper feeder, both sides", true),
    ];
    for (id, tag, name, pages) in places {
        let Some(inside) = part(caps, tag) else { continue };
        let size = (count(inside, "MaxWidth") / PER_INCH * 25.4, count(inside, "MaxHeight") / PER_INCH * 25.4);
        scanner.sources.push(Source { id: id.into(), name: name.into(), pages });
        if scanner.sources.len() == 1 {
            scanner.size = size;
            scanner.resolutions = resolutions(inside);
            for word in parts(inside, "ColorMode").into_iter().filter_map(mode_word) {
                if !scanner.modes.iter().any(|mode| mode == word) {
                    scanner.modes.push(word.into());
                }
            }
        }
    }
    (!scanner.sources.is_empty()).then_some(scanner)
}

/* ---------- The pages of the scanner ---------- */

/// Asks one page. The scanner is in the same network and has a certificate that it made itself.
fn curl(more: &[&str], address: &str, body: Option<&str>, seconds: u64) -> Answer<(u16, String)> {
    let limit = seconds.to_string();
    let mut args = vec![
        "--silent", "--show-error", "--insecure", "--noproxy", "*", "--proto", "=http,https", "--connect-timeout", "5", "--max-time", &limit,
        "--write-out", "\n%{http_code} %header{location}",
    ];
    if body.is_some() {
        args.extend(["--header", "content-type: text/xml", "--data-binary", "@-"]);
    }
    args.extend(more);
    args.extend(["--", address]);
    let text = run_with("curl", &args, body, seconds + 5).map_err(|_| "The scanner does not answer. Is it on, and in the same network?")?;
    let (body, last) = text.rsplit_once('\n').unwrap_or_default();
    let (code, location) = last.split_once(' ').unwrap_or((last, ""));
    Ok((code.parse().unwrap_or(0), if code == "201" { location.trim() } else { body }.to_owned()))
}

fn base_of(offer: &Offer) -> String {
    let way = if offer.kind == "_uscans._tcp" { "https" } else { "http" };
    let folder = offer.say("rs").trim_matches('/');
    let folder = if folder.is_empty() || !folder.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"/-_".contains(&byte)) { "eSCL" } else { folder };
    format!("{way}://{}/{folder}", offer.place())
}

fn ask(base: &str, name: &str) -> Option<Scanner> {
    let (code, caps) = curl(&[], &format!("{base}/ScannerCapabilities"), None, 8).ok()?;
    if code == 200 { read(base, name, &caps) } else { None }
}

/// The scanners in this network, and those on a cable.
pub fn find() -> Vec<Scanner> {
    let offers = std::thread::spawn(|| dnssd::look(&KINDS, Duration::from_millis(2500)));
    let cables = fs::exists("/usr/sbin/ipp-usb").unwrap_or(false);
    let cables = CABLES.filter(|_| cables).map(|port| (format!("http://localhost:{port}/eSCL"), "Scanner".to_owned()));
    // The same scanner speaks both ways, and the plain one is faster to start with.
    let mut places: Vec<(String, String)> = cables.collect();
    for offer in offers.join().unwrap_or_default() {
        let name = Some(offer.say("ty")).filter(|name| !name.is_empty()).unwrap_or(&offer.name).to_owned();
        if !places.iter().any(|(base, _)| base.contains(&format!("//{}:", offer.address))) {
            places.push((base_of(&offer), name));
        }
    }
    let asked: Vec<_> = places.into_iter().map(|(base, name)| std::thread::spawn(move || ask(&base, &name))).collect();
    asked.into_iter().filter_map(|one| one.join().ok().flatten()).collect()
}

/* ---------- A scan ---------- */

pub struct Job {
    pub source: String,
    pub mode: String,
    pub resolution: u64,
    /// In millimeters: from the left, from the top, how wide and how high.
    pub area: (f64, f64, f64, f64),
}

fn words(job: &Job) -> String {
    let inch = |millimeters: f64| (millimeters / 25.4 * PER_INCH).round() as u64;
    let (x, y, width, height) = job.area;
    let source = if job.source == "Platen" { "Platen" } else { "Feeder" };
    let duplex = if source == "Feeder" { format!("<scan:Duplex>{}</scan:Duplex>", job.source == "Duplex") } else { String::new() };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scan:ScanSettings xmlns:pwg="http://www.pwg.org/schemas/2010/12/sm" xmlns:scan="http://schemas.hp.com/imaging/escl/2011/05/03">
<pwg:Version>2.0</pwg:Version><pwg:ScanRegions><pwg:ScanRegion><pwg:Height>{}</pwg:Height><pwg:ContentRegionUnits>escl:ThreeHundredthsOfInches</pwg:ContentRegionUnits><pwg:Width>{}</pwg:Width><pwg:XOffset>{}</pwg:XOffset><pwg:YOffset>{}</pwg:YOffset></pwg:ScanRegion></pwg:ScanRegions>
<pwg:InputSource>{source}</pwg:InputSource><scan:ColorMode>{}</scan:ColorMode><scan:XResolution>{}</scan:XResolution><scan:YResolution>{}</scan:YResolution>{duplex}
<pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat><scan:DocumentFormatExt>image/jpeg</scan:DocumentFormatExt></scan:ScanSettings>"#,
        inch(height), inch(width), inch(x), inch(y), mode_code(&job.mode), job.resolution, job.resolution,
    )
}

/// The place of a job. Some scanners name themselves by a name that nobody here knows.
fn place_of(base: &str, location: &str) -> Option<String> {
    let folder = base.splitn(4, '/').nth(3).unwrap_or_default();
    let path = location.splitn(4, '/').nth(3).filter(|_| location.contains("://")).unwrap_or(location.trim_start_matches('/'));
    let good = path.starts_with(&format!("{folder}/")) && path.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"/-_.".contains(&byte)) && !path.contains("..");
    good.then(|| format!("{}/{}", base[..base.len() - folder.len()].trim_end_matches('/'), path.trim_end_matches('/')))
}

/// Brings the pages into the folder as "1", "2" and so on, and returns why it ended.
pub fn scan(base: &str, job: &Job, folder: &Path, stopped: impl Fn() -> bool, mut tell: impl FnMut(usize)) -> Answer<String> {
    let begin = || curl(&[], &format!("{base}/ScanJobs"), Some(&words(job)), 30);
    let (mut code, mut location) = begin()?;
    // It may still warm up, or finish what somebody else began.
    for _ in 0..10 {
        if code != 503 || stopped() {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
        (code, location) = begin()?;
    }
    let place = match code {
        201 => place_of(base, &location).ok_or("The scanner gave an answer that is not understood")?,
        409 => return Ok("sane_start: Document feeder out of documents".into()),
        503 => return Err("The scanner is busy. Try again in a moment".into()),
        _ => return Err(format!("The scanner did not start ({code})")),
    };
    let (mut page, mut waited) = (1, 0);
    let reason = loop {
        if stopped() {
            break String::new();
        }
        tell(page);
        let file = folder.join(page.to_string());
        let (code, _) = curl(&["--output", &file.to_string_lossy()], &format!("{place}/NextDocument"), None, 180)?;
        match code {
            200 => (page, waited) = (page + 1, 0),
            503 if waited < 60 => {
                waited += 1;
                std::thread::sleep(Duration::from_secs(1));
            }
            // No page is left.
            _ => {
                let _ = fs::remove_file(&file);
                break if page == 1 { "sane_start: Document feeder out of documents".into() } else { String::new() };
            }
        }
        // The glass has one page, and some scanners would wait for the next one.
        if code == 200 && job.source == "Platen" {
            break String::new();
        }
    };
    let _ = curl(&["--request", "DELETE"], &place, None, 10);
    Ok(reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPS: &str = r#"<?xml version="1.0"?><scan:ScannerCapabilities xmlns:scan="x" xmlns:pwg="y">
<pwg:Version>2.63</pwg:Version><pwg:MakeAndModel>HP OfficeJet 8010</pwg:MakeAndModel>
<scan:Platen><scan:PlatenInputCaps><scan:MinWidth>8</scan:MinWidth><scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>3508</scan:MaxHeight>
<scan:SettingProfiles><scan:SettingProfile name="p1"><scan:ColorModes><scan:ColorMode>Grayscale8</scan:ColorMode><scan:ColorMode>RGB24</scan:ColorMode></scan:ColorModes>
<scan:SupportedResolutions><scan:DiscreteResolutions><scan:DiscreteResolution><scan:XResolution>300</scan:XResolution><scan:YResolution>300</scan:YResolution></scan:DiscreteResolution>
<scan:DiscreteResolution><scan:XResolution>75</scan:XResolution><scan:YResolution>75</scan:YResolution></scan:DiscreteResolution></scan:DiscreteResolutions></scan:SupportedResolutions></scan:SettingProfile></scan:SettingProfiles></scan:PlatenInputCaps></scan:Platen>
<scan:Adf><scan:AdfSimplexInputCaps><scan:MaxWidth>2550</scan:MaxWidth></scan:AdfSimplexInputCaps><scan:Empty/></scan:Adf></scan:ScannerCapabilities>"#;

    #[test]
    fn a_scanner_says_what_it_can() {
        let scanner = read("http://1.2.3.4:80/eSCL", "x", CAPS).unwrap();
        assert_eq!((scanner.name.as_str(), scanner.id.as_str()), ("HP OfficeJet 8010", "escl http://1.2.3.4:80/eSCL"));
        assert_eq!(scanner.sources.iter().map(|source| source.id.as_str()).collect::<Vec<_>>(), ["Platen", "Adf"]);
        assert_eq!((scanner.modes, scanner.resolutions), (vec!["gray".to_owned(), "color".to_owned()], vec![75, 300]));
        assert_eq!(scanner.size.0.round(), 216.0);
        assert!(read("http://1.2.3.4:80/eSCL", "x", "<html></html>").is_none());
        assert_eq!(resolutions("<a:XResolutionRange><a:Min>50</a:Min><a:Max>250</a:Max></a:XResolutionRange>"), [75, 100, 150, 200]);
    }

    #[test]
    fn a_job_stays_with_its_scanner() {
        let base = "http://192.168.1.9:80/eSCL";
        assert_eq!(place_of(base, "http://HP8010.local/eSCL/ScanJobs/12-a").unwrap(), "http://192.168.1.9:80/eSCL/ScanJobs/12-a");
        assert_eq!(place_of(base, "/eSCL/ScanJobs/12").unwrap(), "http://192.168.1.9:80/eSCL/ScanJobs/12");
        for bad in ["http://evil.example/other", "/eSCL/../x", "/eSCL/a b", ""] {
            assert_eq!(place_of(base, bad), None, "{bad}");
        }
        let job = Job { source: "Duplex".into(), mode: "gray".into(), resolution: 300, area: (0.0, 0.0, 210.0, 297.0) };
        let words = words(&job);
        assert!(words.contains("<pwg:InputSource>Feeder<") && words.contains("<scan:Duplex>true<") && words.contains("<pwg:Width>2480<"));
        assert_eq!(part(&words, "ColorMode"), Some("Grayscale8"));
    }
}
