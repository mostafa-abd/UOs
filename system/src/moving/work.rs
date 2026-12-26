//! Puts the programs of a package in place, one after the other, and keeps the state of each: `waiting`,
//! `working`, `ready`, `ask` (the person has to do something once) or `no` (it cannot come). `ready` is
//! only said after the app is there and every file was compared, and, where a sign-in is part of it,
//! after the person has looked. The states are on the disk, so it goes on after a restart.

use super::package::{windows_parts, Package, Part, Program, Sums};
use super::place::{self, Source};
use super::{browsers, kept, registry};
use crate::files::{home, why};
use crate::run::Answer;
use crate::{apps, engine, owner, safe, socket, traces, wine};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

/// The programs that Flathub has, by their name in the package.
const STORE: [(&str, &str); 33] = [
    ("firefox", "org.mozilla.firefox"), ("opera", "com.opera.Opera"), ("vlc", "org.videolan.VLC"), ("libreoffice", "org.libreoffice.LibreOffice"),
    ("wps", "com.wps.Office"), ("vscode", "com.visualstudio.code"), ("android-studio", "com.google.AndroidStudio"), ("postman", "com.getpostman.Postman"),
    ("discord", "com.discordapp.Discord"), ("telegram", "org.telegram.desktop"), ("zoom", "us.zoom.Zoom"), ("slack", "com.slack.Slack"),
    ("spotify", "com.spotify.Client"), ("steam", "com.valvesoftware.Steam"), ("minecraft", "com.mojang.Minecraft"), ("gimp", "org.gimp.GIMP"),
    ("krita", "org.kde.krita"), ("inkscape", "org.inkscape.Inkscape"), ("blender", "org.blender.Blender"), ("audacity", "org.audacityteam.Audacity"),
    ("obs", "com.obsproject.Studio"), ("handbrake", "fr.handbrake.ghb"), ("thunderbird", "org.mozilla.Thunderbird"), ("filezilla", "org.filezillaproject.Filezilla"),
    ("qbittorrent", "org.qbittorrent.qBittorrent"), ("anydesk", "com.anydesk.Anydesk"), ("dropbox", "com.dropbox.Client"), ("chromium", "org.chromium.Chromium"),
    ("mpv", "io.mpv.Mpv"), ("bitwarden", "com.bitwarden.desktop"), ("okular", "org.kde.okular"), ("keepassxc", "org.keepassxc.KeePassXC"),
    ("signal", "org.signal.Signal"),
];

/// Only looking shows whether these are still signed in.
const SIGNED_IN: [&str; 4] = ["telegram", "firefox", "thunderbird", "filezilla"];

const LOOK: &str = "Please open it and check that everything is there";

static BUSY: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
static ONE: Mutex<()> = Mutex::new(());
static NEWS: Mutex<Option<Sender<Value>>> = Mutex::new(None);

#[derive(Debug, PartialEq)]
enum Way {
    /// Brave is part of the system.
    Here,
    /// From the maker, through the keeper: Chrome and Edge.
    Maker,
    Store(&'static str),
    Wine,
    Web,
    Instead,
    Nothing,
}

fn way(program: &Program) -> Way {
    let has_program = program.parts.iter().any(|part| part.kind == "program");
    match program.id.as_str() {
        "brave" => return Way::Here,
        "chrome" | "edge" => return Way::Maker,
        _ => {}
    }
    match program.way.as_str() {
        "wine" | "unknown" if has_program => Way::Wine,
        "web" => Way::Web,
        "alternative" => Way::Instead,
        "linux" => STORE.iter().find(|(id, _)| *id == program.id).map_or(Way::Nothing, |(_, app)| Way::Store(app)),
        _ => Way::Nothing,
    }
}

/// The app of Flathub for a program of the package.
pub fn app(id: &str) -> Option<&'static str> {
    STORE.iter().find(|(own, _)| *own == id).map(|(_, app)| *app).filter(|app| is_there(app))
}

/// What the person sees at the end of the work on a program: the state, and why. `look` is whether the
/// person says that it is right.
fn outcome(program: &Program, way: &Way, missing: bool) -> (&'static str, String, bool) {
    let why = |own: &str| if program.why.is_empty() { own.to_owned() } else { program.why.clone() };
    match way {
        Way::Web => ("ask", "It opens in the browser. Please sign in there once".into(), false),
        Way::Instead => ("no", format!("It is only available for Windows. {} serves the same purpose and is available in the Store", if program.target.is_empty() { "Another program" } else { &program.target }), false),
        Way::Nothing if program.way == "linux" => ("no", "It is not available in the Store. The data that came with it is in your home folder".into(), false),
        Way::Nothing => ("no", why("It cannot run on Universal OS yet"), false),
        _ if missing => ("ask", "Some of its data is on a Windows drive that is not available now. Please connect the drive and try again".into(), false),
        Way::Wine => ("ask", "This is the Windows version. Please open it and check that it works".into(), true),
        _ if program.sign_in.is_some() => ("ask", "Please open its sign-ins with the password that you chose in Windows".into(), false),
        _ if program.expect == "ask" => ("ask", why("Please open it and sign in once"), true),
        _ if program.data && SIGNED_IN.contains(&program.id.as_str()) => ("ask", LOOK.into(), true),
        _ => ("ready", String::new(), false),
    }
}

/* ---------- What is known ---------- */

fn note() -> PathBuf {
    kept::folder().join("state.json")
}

fn read() -> Value {
    let all: Value = serde_json::from_str(&fs::read_to_string(note()).unwrap_or_default()).unwrap_or_default();
    if all["version"] == 1 { all } else { json!({ "version": 1, "items": {}, "sites": {}, "running": false }) }
}

fn change(work: impl FnOnce(&mut Value)) -> Answer<Value> {
    let _one = ONE.lock().unwrap();
    let mut all = read();
    work(&mut all);
    fs::create_dir_all(kept::folder()).map_err(why)?;
    safe::write(&note(), all.to_string().as_bytes(), 0o600).map_err(why)?;
    Ok(all)
}

pub fn tell(value: Value) {
    if let Some(sender) = NEWS.lock().unwrap().as_ref() {
        let _ = sender.send(value);
    }
}

pub fn set(id: &str, state: &str, reason: &str, look: bool) {
    let item = json!({ "state": state, "why": reason, "look": look });
    tell(json!({ "id": id, "state": state, "why": reason, "look": look }));
    if let Err(reason) = change(|all| all["items"][id] = item) {
        eprintln!("The state of the move was not saved: {reason}");
    }
}

pub fn state() -> Value {
    let mut all = read();
    all["busy"] = BUSY.load(Ordering::Relaxed).into();
    all["kept"] = kept::state();
    all
}

/// Another package than the last one begins anew.
fn begin_with(package: &Package) -> Answer<Value> {
    change(|all| {
        if all["mark"] != package.mark().as_str() {
            *all = json!({ "version": 1, "mark": package.mark(), "seen": all["seen"], "items": {}, "sites": {} });
        }
        all["running"] = true.into();
    })
}

/// The person has looked at a program: it is as it was, or something is missing.
pub fn say(id: &str, good: bool) -> Answer<Value> {
    if read()["items"][id]["look"] != true {
        return Err("This program does not require an answer".into());
    }
    if good { set(id, "ready", "", false) } else { set(id, "ask", "You reported that something is missing. Please sign in there or try again", true) }
    Ok(state())
}

/// What the person saw on a page: still signed in, or not.
pub fn say_site(site: &str, good: Option<bool>) -> Answer<Value> {
    if site.is_empty() || site.len() > 200 || super::signin::site_of(site) != site {
        return Err("This is not a site".into());
    }
    let word = match good {
        None => "waiting",
        Some(true) => "ready",
        Some(false) => "ask",
    };
    change(|all| all["sites"][site] = word.into())?;
    Ok(state())
}

/// The window opened by itself for this package, and does so only once.
pub fn seen(mark: &str) -> Answer<Value> {
    change(|all| all["seen"] = mark.into())?;
    Ok(state())
}

/// Forgets a package after all of it is done.
pub fn done() -> Answer<Value> {
    if BUSY.load(Ordering::Relaxed) {
        return Err("The move is still in progress".into());
    }
    change(|all| {
        all["running"] = false.into();
        all["finished"] = true.into();
    })?;
    Ok(state())
}

/* ---------- The work ---------- */

fn go_on(id: &str) -> impl FnMut(u64) -> bool {
    let (id, mut all, mut told) = (id.to_owned(), 0, 0);
    move |size| {
        all += size;
        // Enough for a bar that moves, and not a message for each small part.
        if all - told > 8 << 20 {
            told = all;
            tell(json!({ "id": id, "bytes": all }));
        }
        !STOP.load(Ordering::Relaxed)
    }
}

/// The metadata of an app from Flathub, which names the folders that it keeps for itself.
fn metadata(app: &str) -> String {
    fs::read_to_string(traces::flatpaks().join("app").join(app).join("current/active/metadata")).unwrap_or_default()
}

fn is_there(app: &str) -> bool {
    traces::flatpaks().join("app").join(app).join("current").exists()
}

fn install(program: &Program, way: &Way) -> Answer<()> {
    let id = program.id.clone();
    let step = move |value: Value| tell(json!({ "id": id, "percent": value["percent"], "step": "install" }));
    match way {
        Way::Store(app) if !is_there(app) => apps::install(app, step).map(drop),
        Way::Maker => add_from_maker(&program.id),
        Way::Wine => wine::setup(step).map(drop),
        _ => Ok(()),
    }
}

/// The keeper brings it from the server of its maker, checked with the key of the maker.
fn add_from_maker(id: &str) -> Answer<()> {
    if browsers::find(id)?.is_installed() {
        return Ok(());
    }
    socket::ask(owner::KEEPER, &json!({ "ask": "add-browser", "browser": id }), |_| ())?;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let state = socket::ask(owner::KEEPER, &json!({ "ask": "browsers" }), |_| ())?;
        if state["running"] == true {
            tell(json!({ "id": id, "step": state["step"] }));
            continue;
        }
        return match state["error"].as_str() {
            Some(reason) => Err(reason.to_owned()),
            None if browsers::find(id)?.is_installed() => Ok(()),
            None => Err("The program was not installed".into()),
        };
    }
}

/// Where the things of a part are now: in the package, or on a drive of the old computer.
fn source(package: &Package, part: &Part) -> Option<(PathBuf, PathBuf, bool)> {
    match &part.inside {
        Some(inside) => Some((package.root.clone(), inside.clone(), true)),
        None => {
            let found = kept::on_old_drives(package, &part.from)?;
            Some((found.parent()?.to_owned(), found.file_name()?.into(), false))
        }
    }
}

/// Puts the data of a program into the home folder. Returns whether something could not be found.
fn place_data(package: &Package, sums: &Sums, program: &Program, way: &Way, home: &Path, on_bytes: &mut dyn FnMut(u64) -> bool) -> Answer<bool> {
    let about = if let Way::Store(app) = way { metadata(app) } else { String::new() };
    let mut missing = false;
    for part in program.parts.iter().filter(|part| part.kind == "data") {
        let Some(to) = &part.to else { continue };
        let Some((root, inside, is_checked)) = source(package, part) else { missing = true; continue };
        let to = if let Way::Store(app) = way { place::for_flatpak(app, &about, to) } else { to.clone() };
        place::put(&Source { root: &root, part: &inside, sums: is_checked.then_some(sums) }, &place::below(home, &to)?, on_bytes)?;
    }
    Ok(missing)
}

/// Where something of Windows is in the space of a program: all on drive C, and for the user there.
pub fn on_drive_c(from: &str, windows_user: &str, user: &str) -> Option<PathBuf> {
    let (_, parts) = windows_parts(from).filter(|(_, parts)| !parts.is_empty())?;
    let own = windows_parts(windows_user).map(|(_, parts)| parts).filter(|own| !own.is_empty()).unwrap_or_default();
    let is_own = !own.is_empty() && parts.len() >= own.len() && parts.iter().zip(&own).all(|(a, b)| a.eq_ignore_ascii_case(b));
    let rest = if is_own { &parts[own.len()..] } else { &parts[..] };
    let mut path = if is_own { Path::new("users").join(user) } else { PathBuf::new() };
    path.extend(rest);
    // Windows does not tell capital letters apart, and Wine writes this folder in small ones.
    if let Ok(rest) = path.clone().strip_prefix("Users") {
        path = Path::new("users").join(rest);
    }
    Some(path)
}

fn place_windows(package: &Package, sums: &Sums, program: &Program, on_bytes: &mut dyn FnMut(u64) -> bool) -> Answer<bool> {
    let mut missing = false;
    let name = |path: &Path| format!("C:\\{}", path.to_string_lossy().replace('/', "\\"));
    wine::adopt(&program.id, &program.name, |drive, user| {
        let (mut folders, mut files) = (Vec::new(), Vec::new());
        let mut places = vec![(package.user.clone(), format!("C:\\users\\{user}"))];
        for part in &program.parts {
            let Some((root, inside, is_checked)) = source(package, part) else {
                if part.kind == "program" {
                    return Err("Its files are on a Windows drive that is not available now".into());
                }
                missing = true;
                continue;
            };
            if part.kind == "registry" {
                let bytes = fs::read(root.join(&inside)).map_err(why)?;
                if sums.get(&inside) != super::package::sum_of(&bytes[..], |_| ()).ok().as_ref() {
                    return Err("The settings of this program in the package are damaged".into());
                }
                files.push(bytes);
                continue;
            }
            let to = on_drive_c(&part.from, &package.user, user).ok_or("This place cannot be used")?;
            place::put(&Source { root: &root, part: &inside, sums: is_checked.then_some(sums) }, &place::below(drive, &to)?, on_bytes)?;
            places.push((part.from.clone(), name(&to)));
            if part.kind == "program" {
                place::let_run(&drive.join(&to));
                folders.push(to);
            }
        }
        Ok(wine::Brought { folders, registry: registry::join(&files, &places) })
    })?;
    Ok(missing)
}

/// `Err` is a reason to try it again later.
fn bring(package: &Package, sums: &Sums, program: &Program) -> Answer<(&'static str, String, bool)> {
    let way = way(program);
    // Two programs that write the same files would destroy them.
    let browser = browsers::find(&program.id).ok();
    let is_open = || if program.id == "brave" { engine::runs() } else { browser.is_some_and(browsers::Browser::runs) };
    if is_open() {
        return Err(browsers::OPEN.into());
    }
    install(program, &way)?;
    if is_open() {
        return Err(browsers::OPEN.into());
    }
    let mut on_bytes = go_on(&program.id);
    let missing = match way {
        Way::Wine => place_windows(package, sums, program, &mut on_bytes)?,
        Way::Web | Way::Instead => false,
        _ => place_data(package, sums, program, &way, &home(), &mut on_bytes)?,
    };
    Ok(outcome(program, &way, missing))
}

fn run(package: &Package) -> Answer<()> {
    package.check_names()?;
    let sums = package.sums()?;
    for program in &package.programs {
        let state = read()["items"][&program.id]["state"].as_str().unwrap_or("waiting").to_owned();
        if state != "waiting" && state != "working" {
            continue;
        }
        if STOP.load(Ordering::Relaxed) {
            return Ok(());
        }
        set(&program.id, "working", "", false);
        match bring(package, &sums, program) {
            Ok((state, reason, look)) => set(&program.id, state, &reason, look),
            Err(reason) if reason == place::STOPPED => set(&program.id, "waiting", "", false),
            // The others may still work, also when the internet is away for a moment.
            // What follows after the first line is for technicians.
            Err(reason) => set(&program.id, "waiting", reason.lines().next().unwrap_or_default(), false),
        }
    }
    if !STOP.load(Ordering::Relaxed) {
        let mut on_bytes = go_on("files");
        let items = read()["items"].take();
        let is_waiting = |program: &&Program| !["ready", "ask", "no"].contains(&items[&program.id]["state"].as_str().unwrap_or_default());
        let waiting = package.programs.iter().filter(is_waiting).map(|program| program.name.clone()).collect();
        let all = kept::move_all(package, waiting, &mut |step| on_bytes(step["bytes"].as_u64().unwrap_or(0)))?;
        tell(json!({ "kept": all }));
    }
    Ok(())
}

/// Works in the background. Says at once when it cannot begin.
pub fn start(package: Package, again: &[String]) -> Answer<Value> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("The move is still in progress".into());
    }
    STOP.store(false, Ordering::Relaxed);
    let begun = begin_with(&package).and_then(|_| {
        change(|all| {
            for id in again {
                all["items"][id] = json!({ "state": "waiting", "why": "", "look": false });
            }
        })
    });
    if let Err(reason) = begun {
        BUSY.store(false, Ordering::SeqCst);
        return Err(reason);
    }
    std::thread::spawn(move || {
        let done = run(&package);
        let is_stopped = STOP.load(Ordering::Relaxed);
        // What still waits is tried again after the next start of the desktop.
        let waits = |all: &Value| all["items"].as_object().is_some_and(|items| items.values().any(|item| item["state"] == "waiting"));
        let _ = change(|all| all["running"] = (!is_stopped && (done.is_err() || waits(all))).into());
        BUSY.store(false, Ordering::SeqCst);
        tell(json!({ "done": true, "why": done.err() }));
    });
    Ok(state())
}

pub fn stop() -> Value {
    STOP.store(true, Ordering::Relaxed);
    state()
}

/// Passes on how far it is, and goes on with what a restart or a power cut has ended.
pub fn listen(mut on_news: impl FnMut(Value)) {
    let (sender, news) = channel();
    *NEWS.lock().unwrap() = Some(sender);
    std::thread::spawn(|| {
        owner::wait_until_open();
        // The disk with the package is opened a moment after the desktop.
        for _ in 0..20 {
            if read()["running"] != true || BUSY.load(Ordering::Relaxed) {
                return;
            }
            let found = super::package::find().ok().flatten().filter(|package| read()["mark"] == package.mark().as_str());
            if let Some(package) = found {
                let _ = start(package, &[]);
                return;
            }
            std::thread::sleep(Duration::from_secs(15));
        }
    });
    news.into_iter().for_each(|value| on_news(value));
}

#[cfg(test)]
mod tests {
    use super::super::package::tests::Made;
    use super::*;

    fn program(id: &str, way: &str, parts: Value, more: Value) -> Program {
        let mut one = json!({ "id": id, "name": id, "keep": true, "data": true, "way": way, "parts": parts, "expect": "ready" });
        for (key, value) in more.as_object().into_iter().flatten() {
            one[key] = value.clone();
        }
        let made = Made::new(&format!("work-{id}"), &json!({ "version": 1, "programs": [one] }), &[]);
        Package::open(&made.package()).unwrap().programs.remove(0)
    }

    #[test]
    fn each_program_gets_its_way() {
        let own = json!([{ "kind": "program", "from": "C:\\Games\\X", "in": "data/x/1" }]);
        assert_eq!(way(&program("brave", "linux", json!([]), json!({}))), Way::Here);
        assert_eq!(way(&program("edge", "linux", json!([]), json!({}))), Way::Maker);
        assert_eq!(way(&program("vlc", "linux", json!([]), json!({}))), Way::Store("org.videolan.VLC"));
        assert_eq!(way(&program("claude", "linux", json!([]), json!({}))), Way::Nothing);
        assert_eq!(way(&program("npp", "wine", own.clone(), json!({}))), Way::Wine);
        assert_eq!(way(&program("some", "unknown", own, json!({}))), Way::Wine);
        assert_eq!(way(&program("some2", "unknown", json!([]), json!({}))), Way::Nothing);
        assert_eq!(way(&program("figma", "web", json!([]), json!({}))), Way::Web);
    }

    #[test]
    fn ready_is_only_said_when_it_is_known() {
        let state = |program: &Program, missing| {
            let (state, reason, look) = outcome(program, &way(program), missing);
            assert!(state == "ready" || !reason.is_empty());
            (state, look)
        };
        assert_eq!(state(&program("vlc", "linux", json!([]), json!({})), false), ("ready", false));
        assert_eq!(state(&program("vlc", "linux", json!([]), json!({})), true), ("ask", false));
        assert_eq!(state(&program("telegram", "linux", json!([]), json!({})), false), ("ask", true));
        assert_eq!(state(&program("telegram", "linux", json!([]), json!({ "data": false })), false), ("ready", false));
        assert_eq!(state(&program("discord", "linux", json!([]), json!({ "expect": "ask", "why": "Sign in" })), false), ("ask", true));
        assert_eq!(state(&program("edge", "linux", json!([]), json!({ "signin": "signin/edge.uosmove" })), false), ("ask", false));
        assert_eq!(state(&program("claude", "linux", json!([]), json!({})), false), ("no", false));
        assert_eq!(state(&program("photoshop", "alternative", json!([]), json!({})), false), ("no", false));
        assert_eq!(state(&program("npp", "wine", json!([{ "kind": "program", "from": "C:\\N", "in": "data/npp/1" }]), json!({})), false), ("ask", true));
    }

    #[test]
    fn places_of_windows_are_on_drive_c() {
        let at = |from: &str| on_drive_c(from, "C:\\Users\\Sam", "live").unwrap().to_str().unwrap().to_owned();
        assert_eq!(at("c:\\users\\sam\\AppData\\Roaming\\X"), "users/live/AppData/Roaming/X");
        assert_eq!(at("D:\\Games\\X"), "Games/X");
        assert_eq!(at("C:\\Users\\Public\\Y"), "users/Public/Y");
        assert_eq!(at("C:\\Users\\Samuel\\Y"), "users/Samuel/Y");
        assert!(on_drive_c("C:\\", "C:\\Users\\Sam", "live").is_none() && on_drive_c("C:\\a\\..\\b", "", "live").is_none());
    }

    #[test]
    fn data_goes_where_the_app_looks_for_it() {
        let list = json!({ "version": 1, "programs": [{ "id": "vlc", "name": "VLC", "keep": true, "data": true, "way": "linux", "parts": [
            { "kind": "data", "from": "C:\\Users\\Sam\\AppData\\Roaming\\vlc", "to": "~/.config/vlc", "in": "data/vlc/1" },
            { "kind": "data", "from": "Q:\\gone", "to": "~/.config/gone", "in": null }] }] });
        let made = Made::new("data", &list, &[("data/vlc/1/vlcrc", "x")]);
        let package = Package::open(&made.package()).unwrap();
        let (sums, one) = (package.sums().unwrap(), &package.programs[0]);
        assert!(place_data(&package, &sums, one, &way(one), &made.home(), &mut |_| true).unwrap());
        assert_eq!(fs::read_to_string(made.home().join(".var/app/org.videolan.VLC/config/vlc/vlcrc")).unwrap(), "x");
    }

    /// The whole way of a package on a real drive of Windows, which the script that starts this makes.
    #[test]
    #[ignore = "needs a drive with a package, and writes to the home folder that HOME names"]
    fn a_whole_move() {
        assert!(home().starts_with("/tmp"), "only with a home folder for this");
        let stop_now = || drop(stop());
        let wait = |ends: bool| {
            for turn in 0.. {
                std::thread::sleep(Duration::from_millis(50));
                if ends && turn == 4 {
                    stop_now();
                }
                if !BUSY.load(Ordering::Relaxed) {
                    return state();
                }
            }
            unreachable!()
        };
        let package = || super::super::package::find().unwrap().expect("no package was found");
        println!("found: {}", package().view());
        println!("checked: {:?}", package().check(|_, _| ()));
        let begun = fs::read_to_string(note()).is_ok();
        start(package(), &[]).unwrap();
        println!("stopped: {}", wait(!begun)["kept"]["paths"]);
        start(package(), &[]).unwrap();
        println!("after it went on: {}", wait(false));
        for one in state()["kept"]["left"].as_array().unwrap().clone() {
            kept::give(one["from"].as_str().unwrap()).unwrap();
        }
        start(package(), &[]).unwrap();
        let end = wait(false);
        println!("after the decisions: complete {}, left {}", end["kept"]["complete"], end["kept"]["left"]);
        println!("changed since: {:?}", kept::changed());
    }
}
