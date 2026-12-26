//! The next big version of Debian, the base of the system. Files and apps stay. Every part of the
//! system changes at once, so this does not happen under a running desktop:
//!
//! 1. A release of ours says that it is ready for the next base. The word stands in the list that
//!    our key has signed. Without it nothing of this is offered.
//! 2. "load" asks the servers what would happen, and stops for anything that does not fit. Then it
//!    downloads everything. The system stays as it is.
//! 3. "start" leaves a link for systemd. The next start of the computer does only the upgrade:
//!    <https://www.freedesktop.org/software/systemd/man/latest/systemd.offline-updates.html>
//! 4. The version from before is kept, and the first start after it is a trial, like after every
//!    update (trial.rs). When no desktop comes, or the power went, the version from before starts.
//! 5. That version stays for some weeks, for whoever wants to go back by hand.

use crate::run::{run, Answer};
use crate::update::{self, now, Server};
use crate::{repair, safe, trial, when, Facts};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

/// Their names, and the numbers that people know. A system goes one step at a time.
const BASES: [(&str, u32); 3] = [("trixie", 13), ("forky", 14), ("duke", 15)];
const STATE: &str = "/var/lib/universal-os/base.json";
/// Beside the files of the people, so no kept version of the system holds the downloads. It is a
/// subvolume of its own, so the earlier versions of files do not hold them either.
const FOLDER: &str = "/home/.next-base";
/// systemd starts only the upgrade while this is there.
const LINK: &str = "/system-update";
pub const UNIT: &str = "universal-os-base.service";
/// In the list of our server. See image/package/control.
const FIELD: &str = "Universal-OS-Bases: ";
/// The version from before is not thinned out for so long.
const STAYS: u64 = 28 * 24 * HOUR;
const HOUR: u64 = 3600;
const GB: u64 = 1 << 30;
/// Free after everything is unpacked.
const RESERVE: u64 = 2 * GB;

/* ---------- What is known ---------- */

fn read_state() -> Value {
    update::read_state_in(Path::new(STATE))
}

fn note(changes: Value) {
    if let Err(error) = update::note_in(Path::new(STATE), changes) {
        eprintln!("The state of the upgrade was not saved: {error}");
    }
}

fn name_in(release: &str) -> Option<&str> {
    release.lines().find_map(|line| line.strip_prefix("VERSION_CODENAME=")).map(|name| name.trim_matches('"'))
}

/// The base that runs, such as "trixie".
pub fn current() -> String {
    let text = fs::read_to_string("/etc/os-release").unwrap_or_default();
    name_in(&text).unwrap_or(BASES[0].0).to_owned()
}

fn number(name: &str) -> Option<u32> {
    BASES.iter().find(|(base, _)| *base == name).map(|(_, number)| *number)
}

fn after(name: &str) -> Option<&'static str> {
    let at = BASES.iter().position(|(base, _)| *base == name)?;
    BASES.get(at + 1).map(|(base, _)| *base)
}

/// What the list of our server says: the newest version there, and whether it is ready for this base.
fn is_ready_in(record: &str, installed: &str, base: &str) -> bool {
    let first = record.split("\n\n").next().unwrap_or_default();
    let field = |key: &str| first.lines().find_map(|line| line.strip_prefix(key)).map(str::trim);
    // A newer one comes first. It may know more about the next base.
    field("Version: ") == Some(installed) && field(FIELD).is_some_and(|names| names.split(' ').any(|name| name == base))
}

/// After each look at the servers.
pub fn look_for_offer() {
    let offer = after(&current()).filter(|base| {
        // Without the notes of dpkg, only what the server has signed is shown.
        let shown = update::options(&[Server::Ours]).and_then(|options| {
            let options: Vec<&str> = options.iter().map(String::as_str).collect();
            run("apt-cache", &[&["-o", "Dir::State::status=/dev/null"], &options[..], &["--no-all-versions", "show", "universal-os"]].concat(), 60)
        });
        let installed = run("dpkg-query", &["--show", "--showformat=${Version}", "universal-os"], 20).unwrap_or_default();
        shown.is_ok_and(|record| is_ready_in(&record, installed.trim(), base))
    });
    if read_state()["offer"].as_str() != offer {
        note(json!({ "offer": offer }));
    }
}

/// The next start does the upgrade.
pub fn is_waiting() -> bool {
    fs::read_link(LINK).is_ok_and(|target| target == Path::new(FOLDER))
}

/// The version of the system before the upgrade, while its weeks last.
pub fn kept_version() -> Option<String> {
    kept_in(&read_state(), now())
}

fn kept_in(state: &Value, now: u64) -> Option<String> {
    let until = state["before"]["until"].as_u64()?;
    // With a clock that was wrong, it is not kept for ever.
    state["before"]["name"].as_str().filter(|_| until > now && until - now <= STAYS).map(str::to_owned)
}

/// The upgrade is done, and this version was there before it.
pub fn keep_for_weeks(before: &str) {
    let here = current();
    let from = BASES.iter().map(|(base, number)| (after(base), number)).find(|(next, _)| *next == Some(here.as_str())).map(|(_, number)| number);
    note(json!({ "before": { "name": before, "until": now() + STAYS, "from": from }, "offer": null }));
}

pub fn state() -> Value {
    let state = read_state();
    let running = update::is_unit_running(UNIT);
    let here = current();
    let next = after(&here);
    let of_next = |key: &str| if state[key]["base"].as_str() == next { state[key].clone() } else { Value::Null };
    let before = kept_version().filter(|name| update::is_kept(name));
    json!({
        "now": number(&here), "next": next.and_then(number), "offered": next.is_some() && state["offer"].as_str() == next,
        "running": running, "step": if running { state["step"].clone() } else { Value::Null },
        "percent": if running { json!(when::progress(&state["step"])) } else { Value::Null },
        "error": if running { Value::Null } else { state["error"].clone() },
        "ready": of_next("ready"), "waiting": is_waiting(), "failed": of_next("failed"),
        "back": before.map(|name| json!({ "name": name, "until": state["before"]["until"], "from": state["before"]["from"] })),
    })
}

/* ---------- Where Debian comes from ---------- */

/// "trixie-security" becomes "forky-security". Addresses and all else in the line stay.
fn renamed(line: &str, from: &str, to: &str) -> String {
    let part = |word: &str| match word.strip_prefix(from) {
        Some(rest) if rest.is_empty() || rest.starts_with('-') => format!("{to}{rest}"),
        _ => word.to_owned(),
    };
    line.split(' ').map(part).collect::<Vec<_>>().join(" ")
}

fn host_of(address: &str) -> Option<&str> {
    address.split_once("://")?.1.split(['/', ':']).next().filter(|host| !host.is_empty())
}

fn is_debian(host: &str) -> bool {
    host == "debian.org" || host.ends_with(".debian.org")
}

/// What a file of apt says after the upgrade, and the hosts in it that are not Debian. Their
/// entries stay as they are.
fn follow(text: &str, is_list: bool, from: &str, to: &str) -> (String, Vec<String>) {
    let mut foreign = Vec::new();
    let mut change = |entry: &str, addresses: Vec<&str>| {
        let hosts: Vec<&str> = addresses.into_iter().filter_map(host_of).collect();
        if !hosts.is_empty() && hosts.iter().all(|host| is_debian(host)) {
            return entry.lines().map(|line| if line.starts_with('#') { line.to_owned() } else { renamed(line, from, to) }).collect::<Vec<_>>().join("\n");
        }
        for host in hosts.into_iter().filter(|host| !is_debian(host)) {
            if !foreign.iter().any(|other| other == host) {
                foreign.push(host.to_owned());
            }
        }
        entry.to_owned()
    };
    let new = if is_list {
        let line = |line: &str| {
            let is_used = line.trim_start().starts_with("deb");
            change(line, if is_used { line.split_whitespace().filter(|word| word.contains("://")).collect() } else { vec![] })
        };
        text.lines().map(line).collect::<Vec<_>>().join("\n")
    } else {
        let stanza = |stanza: &str| {
            let field = |key: &str| stanza.lines().find_map(|line| line.strip_prefix(key));
            let is_off = field("Enabled:").is_some_and(|word| word.trim() == "no");
            change(stanza, if is_off { vec![] } else { field("URIs:").unwrap_or_default().split_whitespace().collect() })
        };
        text.split("\n\n").map(stanza).collect::<Vec<_>>().join("\n\n")
    };
    (new.trim_end().to_owned() + "\n", foreign)
}

/// Only the entries of Debian.
fn only_debian(text: &str, is_list: bool) -> String {
    let is_ours = |entry: &&str| {
        let mut hosts = entry.split_whitespace().filter_map(host_of).peekable();
        hosts.peek().is_some() && hosts.all(is_debian)
    };
    if is_list {
        let used = text.lines().filter(|line| line.trim_start().starts_with("deb"));
        return used.filter(is_ours).map(|line| format!("{line}\n")).collect();
    }
    let without_notes = |stanza: &str| stanza.lines().filter(|line| !line.starts_with('#')).map(|line| format!("{line}\n")).collect::<String>();
    let all: Vec<String> = text.split("\n\n").map(without_notes).collect();
    let is_on = |stanza: &&str| !stanza.lines().any(|line| line.strip_prefix("Enabled:").is_some_and(|word| word.trim() == "no"));
    all.iter().map(String::as_str).filter(|stanza| is_on(stanza)).filter(is_ours).map(|stanza| format!("{stanza}\n")).collect()
}

/// The files that tell apt where to look, and whether each has one entry in a line.
fn source_files() -> Vec<(PathBuf, bool)> {
    let mut all = vec![Path::new("/etc/apt/sources.list").to_owned()];
    let mut more: Vec<_> = fs::read_dir("/etc/apt/sources.list.d").into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    more.sort();
    all.extend(more);
    let kind = |file: &Path| file.extension().and_then(|end| end.to_str()).filter(|end| ["list", "sources"].contains(end)).map(|end| end == "list");
    all.into_iter().filter(|file| file.exists()).filter_map(|file| kind(&file).map(|is_list| (file, is_list))).collect()
}

/// Rules about the old base count for the new one.
fn follow_rules(text: &str, from: &str, to: &str) -> String {
    text.replace(&format!("n={from}"), &format!("n={to}"))
}

/// The settings of apt for the new base, in a folder of their own. Says who else brings packages.
fn write_sources(from: &str, to: &str) -> Answer<Vec<String>> {
    let say = |error: std::io::Error| error.to_string();
    let folder = Path::new(FOLDER);
    let (sources, rules) = (folder.join("sources"), folder.join("rules"));
    for place in [&sources, &rules] {
        let _ = fs::remove_dir_all(place);
        fs::create_dir_all(place).map_err(say)?;
    }
    let mut foreign = Vec::new();
    let mut has_debian = false;
    for (file, is_list) in source_files() {
        // It is written new for the drivers of this computer.
        let is_for_drivers = file == Path::new(repair::SOURCES);
        let text = if is_for_drivers { repair::sources_for(to) } else { fs::read_to_string(&file).map_err(say)? };
        let (new, others) = follow(&text, is_list, from, to);
        let new = only_debian(&new, is_list);
        has_debian = has_debian || !new.trim().is_empty();
        fs::write(sources.join(file.file_name().unwrap_or_default()), new).map_err(say)?;
        foreign.extend(others);
    }
    if !has_debian {
        return Err("The Debian sources were changed manually, so the upgrade cannot find them".into());
    }
    for file in Server::own_files() {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        symlink(&file, sources.join(format!("universal-os-{name}"))).map_err(say)?;
    }
    for entry in fs::read_dir("/etc/apt/preferences.d").into_iter().flatten().flatten() {
        let text = if entry.path() == Path::new(repair::PINS) { repair::pins_for(to) } else { fs::read_to_string(entry.path()).map_err(say)? };
        fs::write(rules.join(entry.file_name()), follow_rules(&text, from, to)).map_err(say)?;
    }
    // These load a file from the internet while they are installed, and the upgrade has none. The
    // usual updates bring them afterwards.
    let later = "Package: firmware-b43-installer firmware-b43legacy-installer\nPin: release o=Debian\nPin-Priority: -1\n";
    fs::write(rules.join("universal-os-later.pref"), later).map_err(say)?;
    foreign.sort();
    foreign.dedup();
    Ok(foreign)
}

/// Makes apt see only the new base, and keep its lists and packages there.
fn options() -> Vec<String> {
    let places = [
        ("Dir::Etc::sourcelist", "/dev/null".to_owned()),
        ("Dir::Etc::sourceparts", format!("{FOLDER}/sources")),
        ("Dir::Etc::preferences", "/dev/null".to_owned()),
        ("Dir::Etc::preferencesparts", format!("{FOLDER}/rules")),
        ("Dir::State::lists", format!("{FOLDER}/lists")),
        ("Dir::Cache::archives", format!("{FOLDER}/packages")),
        ("Dir::Cache::pkgcache", String::new()),
        ("Dir::Cache::srcpkgcache", String::new()),
    ];
    places.into_iter().flat_map(|(name, place)| ["-o".to_owned(), format!("{name}={place}")]).collect()
}

/* ---------- What would happen ---------- */

#[derive(Debug, Default, PartialEq)]
struct Changes {
    /// "libc6=2.42-1"
    new: Vec<String>,
    gone: Vec<String>,
}

/// Lines like "Inst libc6 [2.41-12] (2.42-1 Debian:testing [amd64])" and "Remv python3.13 [3.13.5]".
fn changes_in(simulation: &str) -> Changes {
    let mut found = Changes::default();
    for line in simulation.lines() {
        if let Some(rest) = line.strip_prefix("Inst ") {
            let version = rest.split_once('(').and_then(|(_, rest)| rest.split([' ', ')']).next());
            if let (Some(name), Some(version)) = (rest.split(' ').next(), version) {
                found.new.push(format!("{name}={version}"));
            }
        } else if let Some(name) = line.strip_prefix("Remv ").and_then(|rest| rest.split(' ').next()) {
            found.gone.push(name.to_owned());
        }
    }
    found
}

/// Without these there is no desktop. Everything that they need stays with them.
fn is_ours(name: &str) -> bool {
    name.starts_with("universal-os") || name == "brave-browser"
}

/// The room of all new packages. The version from before keeps the old ones.
fn unpacked(records: &str) -> u64 {
    records.lines().filter_map(|line| line.strip_prefix("Installed-Size: ")?.trim().parse::<u64>().ok()).sum::<u64>() * 1024
}

/// What the person has asked for by name, out of what would go.
fn missed_by_people(gone: &[String], chosen: &str) -> Vec<String> {
    gone.iter().filter(|name| chosen.lines().any(|line| line.trim() == name.as_str())).cloned().collect()
}

fn simulate(options: &[String]) -> Answer<Changes> {
    let text = update::apt(options, &["--simulate", "dist-upgrade"], 600).map_err(|reason| format!("The parts of the new version are not compatible with each other on this computer ({reason})"))?;
    let changes = changes_in(&text);
    if let Some(name) = changes.gone.iter().find(|name| is_ours(name)) {
        return Err(format!("The new version would remove {name}, which this system requires"));
    }
    if changes.new.is_empty() {
        return Err("The servers do not offer the new version yet".into());
    }
    Ok(changes)
}

/// So many bytes are not here yet.
fn left_to_load(options: &[String]) -> Answer<u64> {
    let addresses = update::apt(options, &["-qq", "--print-uris", "dist-upgrade"], 600)?;
    Ok(when::found("", &addresses)["bytes"].as_u64().unwrap_or(0))
}

fn in_gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / GB as f64)
}

/// What stops the upgrade before anything is asked or changed.
fn problem_here() -> Option<&'static str> {
    if update::on_old_version() {
        return Some("An older version of the system is running. Restart, or return to it permanently");
    }
    if trial::pending().is_some() {
        return Some("The last update is waiting for its first start. First restart the computer");
    }
    if when::on_battery().is_some() {
        return Some("First connect the computer to power");
    }
    None
}

/* ---------- Loading ---------- */

pub fn load() -> Answer<()> {
    let next = after(&current()).filter(|base| read_state()["offer"].as_str() == Some(base));
    if next.is_none() {
        return Err("There is no new version of the base yet".into());
    }
    if update::is_unit_running(UNIT) || update::is_running() || update::is_unit_running(repair::UNIT) {
        return Err("The system is currently being changed. Try again when this is finished".into());
    }
    if let Some(problem) = problem_here() {
        return Err(problem.into());
    }
    note(json!({ "error": null, "step": "check", "ready": null, "failed": null }));
    run("systemctl", &["start", "--no-block", UNIT], 20).map(drop)
}

fn make_folder() -> Answer<()> {
    let say = |error: std::io::Error| error.to_string();
    if !Path::new(FOLDER).exists() {
        run("btrfs", &["subvolume", "create", FOLDER], 60)?;
    }
    fs::set_permissions(FOLDER, fs::Permissions::from_mode(0o755)).map_err(say)?;
    for name in ["lists", "packages"] {
        fs::create_dir_all(Path::new(FOLDER).join(name).join("partial")).map_err(say)?;
    }
    Ok(())
}

fn drop_folder() {
    if Path::new(FOLDER).exists() && run("btrfs", &["subvolume", "delete", FOLDER], 300).is_err() {
        let _ = fs::remove_dir_all(FOLDER);
    }
}

fn get_ready(from: &str, to: &str) -> Answer<Value> {
    if let Some(problem) = problem_here() {
        return Err(problem.into());
    }
    make_folder()?;
    let foreign = write_sources(from, to)?;
    let options = options();
    update::apt(&options, &["--error-on=any", "update"], 1800).map_err(|reason| format!("The servers of the new version could not be reached ({reason})"))?;
    let changes = simulate(&options)?;
    let bytes = left_to_load(&options)?;
    let chosen = run("apt-mark", &["showmanual"], 60).unwrap_or_default();
    let words: Vec<&str> = options.iter().map(String::as_str).chain(["show"]).chain(changes.new.iter().map(String::as_str)).collect();
    let size = unpacked(&run("apt-cache", &words, 300)?);
    let needed = bytes + size + RESERVE;
    let free = update::free("/");
    if free < needed {
        return Err(format!("The upgrade requires {} of free space, and there are {}. Cleaner can free some space", in_gb(needed), in_gb(free)));
    }
    update::has_space().map_err(|()| "The part of the disk for the start files is full")?;
    note(json!({ "step": "load" }));
    when::watch_apt(&update::command(&options, &["--download-only", "dist-upgrade"]), "load", 12 * HOUR)
        .map_err(|reason| format!("The new version could not be downloaded ({reason}). The files that were already downloaded are kept for the next attempt"))?;
    Ok(json!({
        "base": to, "count": changes.new.len(), "bytes": bytes, "size": size, "foreign": foreign,
        "gone": missed_by_people(&changes.gone, &chosen), "time": now(),
    }))
}

/// The work of the service.
pub fn run_load() -> bool {
    let _one = update::alone();
    let from = current();
    let result = after(&from).ok_or_else(|| "There is no new version of the base yet".to_owned()).and_then(|to| get_ready(&from, to));
    when::forget_progress();
    let is_good = result.is_ok();
    match result {
        Ok(ready) => note(json!({ "step": null, "ready": ready })),
        Err(reason) => {
            eprintln!("{reason}");
            note(json!({ "step": null, "error": reason }));
        }
    }
    is_good
}

/// Forgets the downloads and the plan for the next start.
pub fn cancel() -> Answer<()> {
    if is_waiting() {
        fs::remove_file(LINK).map_err(|error| error.to_string())?;
    }
    run("systemctl", &["stop", UNIT], 60)?;
    drop_folder();
    note(json!({ "ready": null, "error": null, "step": null }));
    Ok(())
}

/// The next start of the computer does the upgrade.
pub fn start() -> Answer<()> {
    let next = after(&current());
    if next.is_none() || read_state()["ready"]["base"].as_str() != next || !Path::new(FOLDER).exists() {
        return Err("The new version has not been downloaded yet".into());
    }
    if let Some(problem) = problem_here() {
        return Err(problem.into());
    }
    if is_waiting() {
        return Ok(());
    }
    symlink(FOLDER, LINK).map_err(|error| format!("The next start could not be prepared ({error})"))
}

/* ---------- The start that only upgrades ---------- */

/// The picture of the start shows how far it is. There is no desktop that could.
fn show(args: &[&str]) {
    let _ = run("plymouth", args, 10);
}

/// The files in /etc/apt follow, those of others stay as they are.
fn switch_sources(from: &str, to: &str) -> Answer<()> {
    let put = |file: &Path, text: String| safe::write(file, text.as_bytes(), 0o644).map_err(|error| format!("{}: {error}", file.display()));
    let read = |file: &Path| fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()));
    for (file, is_list) in source_files() {
        put(&file, follow(&read(&file)?, is_list, from, to).0)?;
    }
    for entry in fs::read_dir("/etc/apt/preferences.d").into_iter().flatten().flatten() {
        put(&entry.path(), follow_rules(&read(&entry.path())?, from, to))?;
    }
    repair::follow_base(to)
}

/// Files with choices of people that packages write anew when they are set up.
const CHOICES: [&str; 2] = ["/etc/default/keyboard", "/etc/default/locale"];

fn choices_in(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let files = CHOICES.iter().map(|file| root.join(file.trim_start_matches('/')));
    files.filter_map(|file| fs::read(&file).ok().map(|bytes| (file, bytes))).collect()
}

/// Answers whether one of them had changed.
fn put_back(choices: &[(PathBuf, Vec<u8>)]) -> Answer<bool> {
    let mut has_changed = false;
    for (file, bytes) in choices {
        if fs::read(file).ok().as_ref() != Some(bytes) {
            safe::write(file, bytes, 0o644).map_err(|error| format!("{}: {error}", file.display()))?;
            has_changed = true;
        }
    }
    Ok(has_changed)
}

fn upgrade(facts: &Facts, from: &str, to: &str) -> Answer<()> {
    if let Some(problem) = problem_here() {
        return Err(problem.into());
    }
    let configure = ["DEBIAN_FRONTEND=noninteractive", "dpkg", "--force-confdef", "--force-confold", "--configure", "-a"];
    run("env", &configure, HOUR)?;
    let options = options();
    // Updates can have come since the download.
    let changes = simulate(&options)?;
    if left_to_load(&options)? > 0 {
        return Err("Some parts have changed since the download. Download it again".into());
    }
    let ready = read_state()["ready"].clone();
    if update::free("/") < ready["size"].as_u64().unwrap_or(0) + RESERVE / 2 {
        return Err("There is no longer enough free space".into());
    }

    // From here on, turning off the computer waits until this is done.
    unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
    // The version from before should not find plans of a time that is over.
    note(json!({ "ready": null, "error": null, "step": null }));
    let before = trial::keep_before()?;
    trial::begin_base(&before, to).inspect_err(|_| trial::forget_update(None))?;
    let choices = choices_in(Path::new("/"));
    switch_sources(from, to)?;
    let go = || when::watch_apt_with(&update::command(&options, &["--no-download", "dist-upgrade"]), "base", 4 * HOUR, &|percent| {
        show(&["system-update", &format!("--progress={percent}")]);
    });
    let result = go().or_else(|reason| {
        eprintln!("The upgrade stopped ({reason}), and goes on");
        let _ = run("env", &configure, HOUR);
        if let Err(reason) = update::apt(&options, &["--no-download", "--fix-broken", "install"], HOUR) {
            eprintln!("Broken packages were not repaired: {reason}");
        }
        go()
    });
    // The menu leads to the version from before now: see trial.rs.
    result.map_err(|reason| format!("The upgrade could not be finished ({reason})"))?;
    if put_back(&choices)? {
        // The keyboard is needed before the disk is open, so the start image has a copy.
        run("update-initramfs", &["-u"], HOUR)?;
    }
    update::refresh_start_programs(facts)?;
    run("update-grub", &[], 300)?;
    keep_for_weeks(&before);
    update::remember_base(number(to), changes.new.len());
    trial::end_update(&before)
}

/// The whole work of the start that only upgrades. The unit has taken the link away before it, and
/// starts the computer again after it.
pub fn run_offline(facts: &Facts) -> bool {
    if is_waiting() || read_state()["ready"].is_null() {
        eprintln!("This is only for the start that systemd makes for it");
        return false;
    }
    unsafe { libc::sync() };
    let _one = update::alone();
    show(&["change-mode", "--system-upgrade"]);
    let from = current();
    let result = after(&from).ok_or_else(|| "There is nothing to do".to_owned()).and_then(|to| upgrade(facts, &from, to));
    if let Err(reason) = &result {
        eprintln!("{reason}");
        // Also seen when nothing was changed. After a change, the version from before says it.
        note(json!({ "error": reason, "step": null }));
    } else {
        drop_folder();
    }
    result.is_ok()
}

/// Written by the version from before, after the menu had to start it.
pub fn failed(base: &str) {
    drop_folder();
    note(json!({ "failed": { "base": base, "time": now() }, "ready": null, "error": null, "step": null }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_put_back() {
        let root = std::env::temp_dir().join(format!("uos-choices-{}", std::process::id()));
        fs::create_dir_all(root.join("etc/default")).unwrap();
        let file = root.join("etc/default/keyboard");
        fs::write(&file, "XKBOPTIONS=\"grp:alt_shift_toggle\"\n").unwrap();
        let choices = choices_in(&root);
        assert_eq!(put_back(&choices), Ok(false));
        fs::write(&file, "XKBOPTIONS=\"grp:lalt_lshift_toggle\"\n").unwrap();
        assert_eq!(put_back(&choices), Ok(true));
        assert!(fs::read_to_string(&file).unwrap().contains("grp:alt_shift_toggle"));
        // A file that was not there is not made.
        assert!(!root.join("etc/default/locale").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_system_goes_one_step_at_a_time() {
        assert_eq!((after("trixie"), after("forky"), after("duke"), after("sid")), (Some("forky"), Some("duke"), None, None));
        assert_eq!(name_in("NAME=x\nVERSION_CODENAME=trixie\nID=debian\n"), Some("trixie"));
        assert_eq!(name_in("PRETTY_NAME=\"Debian GNU/Linux forky/sid\"\nVERSION_CODENAME=\"forky\"\n"), Some("forky"));
    }

    #[test]
    fn only_a_release_that_says_so_is_ready() {
        let record = "Package: universal-os\nVersion: 0.9.0\nUniversal-OS-Bases: trixie forky\nDescription: x\n Universal-OS-Bases: duke\n\nPackage: universal-os\nVersion: 0.8.0\n";
        assert!(is_ready_in(record, "0.9.0", "forky"));
        assert!(!is_ready_in(record, "0.9.0", "duke") && !is_ready_in(record, "0.9.0", "fork"));
        // The newest one has to be installed first.
        assert!(!is_ready_in(record, "0.8.0", "forky"));
        assert!(!is_ready_in("Package: universal-os\nVersion: 0.9.0\n", "0.9.0", "forky") && !is_ready_in("", "", "forky"));
    }

    #[test]
    fn lists_follow_the_new_base() {
        let text = "# trixie of 2025\ndeb http://deb.debian.org/debian/ trixie main non-free-firmware\ndeb [arch=amd64] http://security.debian.org/debian-security/ trixie-security main\n\
            deb https://repo.example.org/trixie trixie main\n#deb http://deb.debian.org/debian trixie contrib\ndeb http://deb.debian.org/debian/ trixie-backports main\n";
        let (new, foreign) = follow(text, true, "trixie", "forky");
        assert_eq!(foreign, ["repo.example.org"]);
        assert!(new.contains("debian/ forky main non-free") && new.contains("[arch=amd64]") && new.contains(" forky-security main") && new.contains(" forky-backports main"));
        assert!(new.contains("deb https://repo.example.org/trixie trixie main\n#deb") && new.starts_with("# trixie of 2025\n"));
        let only = only_debian(&new, true);
        assert_eq!(only.lines().count(), 3);
        assert!(!only.contains("example"));
    }

    #[test]
    fn stanzas_follow_the_new_base() {
        let text = "# Debian\nTypes: deb\nURIs: http://deb.debian.org/debian\nSuites: trixie trixie-updates\nComponents: main\n\n\
            Types: deb\nURIs: https://code.example.com/apt\nSuites: trixie\nComponents: main\n\nEnabled: no\nTypes: deb\nURIs: https://off.example.com\nSuites: trixie\n";
        let (new, foreign) = follow(text, false, "trixie", "forky");
        assert_eq!(foreign, ["code.example.com"]);
        assert!(new.contains("Suites: forky forky-updates\n") && new.contains("example.com/apt\nSuites: trixie\n"));
        assert_eq!(only_debian(&new, false), "Types: deb\nURIs: http://deb.debian.org/debian\nSuites: forky forky-updates\nComponents: main\n\n");
        assert!(is_debian("deb.debian.org") && !is_debian("debian.org.example.com") && !is_debian("notdebian.org"));
        assert_eq!(follow_rules("Pin: release n=trixie-backports\n", "trixie", "forky"), "Pin: release n=forky-backports\n");
    }

    #[test]
    fn what_would_happen_is_read() {
        let text = "NOTE: This is only a simulation!\nRemv jmtpfs [0.5-4]\nInst libc6 [2.41-12] (2.42-5 Debian:testing [amd64]) []\nInst new (1:3+b1 Debian:testing [amd64])\nConf libc6 (2.42-5 Debian:testing [amd64])\n";
        let changes = changes_in(text);
        assert_eq!(changes, Changes { new: vec!["libc6=2.42-5".into(), "new=1:3+b1".into()], gone: vec!["jmtpfs".into()] });
        assert_eq!(missed_by_people(&["jmtpfs".into(), "gimp".into()], "labwc\ngimp\n"), ["gimp"]);
        assert!(is_ours("universal-os") && is_ours("universal-os-office") && is_ours("brave-browser") && !is_ours("brave"));
        assert_eq!(unpacked("Package: a\nInstalled-Size: 10\nSize: 3\n\nPackage: b\nInstalled-Size: 5\n"), 15 * 1024);
    }

    #[test]
    fn the_version_from_before_stays_for_some_weeks() {
        let state = json!({ "before": { "name": "2027-08-01_10-00-00", "until": 1000 + STAYS } });
        assert_eq!(kept_in(&state, 1000).as_deref(), Some("2027-08-01_10-00-00"));
        assert_eq!(kept_in(&state, 1000 + STAYS), None);
        assert_eq!(kept_in(&state, 0), None);
        assert_eq!(kept_in(&json!({}), 1), None);
    }

    #[test]
    fn apt_sees_only_the_new_base() {
        let options = options();
        assert_eq!(options.len(), 16);
        assert!(options.contains(&"Dir::Etc::sourcelist=/dev/null".to_owned()) && options.contains(&format!("Dir::Cache::archives={FOLDER}/packages")));
    }
}
