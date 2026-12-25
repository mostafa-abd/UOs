//! The readings for the monitor in the menu bar: processor, memory, graphics, network, disk,
//! temperature and battery. One thread reads a few small files of the kernel and tells the page
//! everything in one event. There is no thread while the monitor is off, and it sleeps while
//! nobody can see the screen.

use crate::owner;
use crate::processes::{disk_bytes, network_bytes, processor, value};
use crate::run::Answer;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const KINDS: [&str; 7] = ["processor", "memory", "graphics", "network", "disk", "temperature", "battery"];
/// After the first look there is nothing to compare with, so the second one comes soon.
const SOON: Duration = Duration::from_millis(500);
/// Some batteries answer slowly, and what they say changes slowly too.
const BATTERY_EVERY: Duration = Duration::from_secs(5);
/// New programs that draw are looked for this often.
const LOOK_EVERY: Duration = Duration::from_secs(15);

struct Wanted {
    every: u64,
    kinds: Vec<&'static str>,
    paused: bool,
    /// Grows with every change, so an old thread knows that it is not needed any more.
    round: u64,
}

static WANTED: Mutex<Wanted> = Mutex::new(Wanted { every: 2, kinds: Vec::new(), paused: false, round: 0 });
static CHANGED: Condvar = Condvar::new();
static TELL: OnceLock<Box<dyn Fn(Value) + Send + Sync>> = OnceLock::new();

pub fn listen(tell: impl Fn(Value) + Send + Sync + 'static) {
    let _ = TELL.set(Box::new(tell));
}

/// `{ every: 2, kinds: ["processor"] }`. Without kinds the monitor is off.
pub fn set(wish: &Value) -> Answer<Value> {
    let every = wish["every"].as_u64().filter(|every| [1, 2, 5].contains(every)).ok_or("Unknown request")?;
    let asked: Vec<&str> = wish["kinds"].as_array().ok_or("Unknown request")?.iter().filter_map(Value::as_str).collect();
    let kinds: Vec<&'static str> = KINDS.into_iter().filter(|kind| asked.contains(kind)).collect();
    let mut wanted = WANTED.lock().unwrap();
    if wanted.every == every && wanted.kinds == kinds {
        return Ok(Value::Null);
    }
    let is_on = !kinds.is_empty();
    (wanted.every, wanted.kinds, wanted.round) = (every, kinds, wanted.round + 1);
    let round = wanted.round;
    drop(wanted);
    CHANGED.notify_all();
    if is_on {
        std::thread::spawn(move || watch(round));
    }
    Ok(Value::Null)
}

/// The displays went off or came back.
pub fn pause(paused: bool) {
    WANTED.lock().unwrap().paused = paused;
    CHANGED.notify_all();
}

fn watch(round: u64) {
    let (kinds, every) = {
        let wanted = WANTED.lock().unwrap();
        (wanted.kinds.clone(), Duration::from_secs(wanted.every))
    };
    let mut reader = Reader::new(Path::new("/"), &kinds);
    reader.read();
    let mut wait = SOON;
    // An average over the time in which nobody looked would say nothing about now.
    let mut was_away = false;
    loop {
        let mut wanted = WANTED.lock().unwrap();
        let end = Instant::now() + wait;
        while wanted.round == round && (wanted.paused || Instant::now() < end) {
            was_away |= wanted.paused;
            wanted = if wanted.paused {
                CHANGED.wait(wanted).unwrap()
            } else {
                CHANGED.wait_timeout(wanted, end.saturating_duration_since(Instant::now())).unwrap().0
            };
        }
        if wanted.round != round {
            return;
        }
        drop(wanted);
        wait = every;
        if owner::is_locked() {
            was_away = true;
            continue;
        }
        let news = reader.read();
        if std::mem::take(&mut was_away) || reader.took > every * 3 {
            wait = SOON;
            continue;
        }
        if let Some(tell) = TELL.get() {
            tell(news);
        }
    }
}

/// What this computer can tell. `graphics` is a reason when it cannot.
pub fn sources() -> Answer<Value> {
    Ok(sources_of(Path::new("/")))
}

fn sources_of(root: &Path) -> Value {
    let graphics = Graphics::find(root);
    json!({
        "graphics": graphics.is_ok(),
        "graphicsProblem": graphics.err(),
        "temperature": thermometer(root).is_some(),
        "battery": battery(root).is_some(),
    })
}

/* ---------- Reading ---------- */

/// A file of the kernel that stays open. Each look reads it from its beginning.
struct Open {
    file: File,
    bytes: Vec<u8>,
}

impl Open {
    fn new(path: impl AsRef<Path>) -> Option<Self> {
        Some(Open { file: File::open(path).ok()?, bytes: vec![0; 8192] })
    }

    fn text(&mut self) -> &str {
        let mut size = 0;
        while let Ok(more @ 1..) = self.file.read_at(&mut self.bytes[size..], size as u64) {
            size += more;
            if size == self.bytes.len() {
                self.bytes.resize(size * 2, 0);
            }
        }
        std::str::from_utf8(&self.bytes[..size]).unwrap_or_default()
    }

    fn number(&mut self) -> Option<i64> {
        self.text().trim().parse().ok()
    }
}

/// Keeps which names in /sys belong to real devices. Asking each time would cost more than reading.
struct Devices {
    folder: PathBuf,
    known: HashMap<String, bool>,
}

impl Devices {
    fn new(folder: PathBuf) -> Self {
        Devices { folder, known: HashMap::new() }
    }

    /// Learns the names that are new, and forgets the others with them.
    fn learn<'a>(&mut self, names: impl Iterator<Item = &'a str> + Clone) {
        if names.clone().all(|name| self.known.contains_key(name)) {
            return;
        }
        self.known = names.map(|name| (name.to_owned(), self.folder.join(name).join("device").exists())).collect();
    }

    fn is_real(&self, name: &str) -> bool {
        self.known.get(name).copied().unwrap_or(false)
    }
}

struct Reader {
    at: Instant,
    /// The time between the last two looks.
    took: Duration,
    stat: Option<Open>,
    busy: (u64, u64),
    memory: Option<Open>,
    graphics: Option<Graphics>,
    network: Option<(Open, Devices)>,
    moved: (u64, u64),
    disk: Option<(Open, Devices)>,
    carried: (u64, u64),
    temperature: Option<Open>,
    battery: Option<Battery>,
    own: Duration,
}

/// How much was added per second. A counter that began again counts as nothing.
fn per_second(now: u64, before: u64, took: Duration) -> u64 {
    (now.saturating_sub(before) as f64 / took.as_secs_f64().max(0.001)) as u64
}

impl Reader {
    fn new(root: &Path, kinds: &[&str]) -> Self {
        let open = |kind: &str, path: &str| kinds.contains(&kind).then(|| Open::new(root.join(path))).flatten();
        Reader {
            at: Instant::now(),
            took: Duration::ZERO,
            stat: open("processor", "proc/stat"),
            busy: (0, 0),
            memory: open("memory", "proc/meminfo"),
            graphics: kinds.contains(&"graphics").then(|| Graphics::find(root).ok()).flatten(),
            network: open("network", "proc/net/dev").map(|file| (file, Devices::new(root.join("sys/class/net")))),
            moved: (0, 0),
            disk: open("disk", "proc/diskstats").map(|file| (file, Devices::new(root.join("sys/block")))),
            carried: (0, 0),
            temperature: kinds.contains(&"temperature").then(|| thermometer(root)).flatten(),
            battery: kinds.contains(&"battery").then(|| battery(root)).flatten(),
            own: own_time(),
        }
    }

    /// Everything that is wanted, compared with the look before.
    fn read(&mut self) -> Value {
        let now = Instant::now();
        let took = now - std::mem::replace(&mut self.at, now);
        self.took = took;
        let mut news = json!({});
        if let Some(file) = &mut self.stat {
            let (busy, all) = processor(file.text());
            let (busy_before, all_before) = std::mem::replace(&mut self.busy, (busy, all));
            let time = all.saturating_sub(all_before);
            if time > 0 {
                news["processor"] = percent(busy.saturating_sub(busy_before) as f64, time as f64);
            }
        }
        if let Some(file) = &mut self.memory {
            let text = file.text();
            let (all, free) = (value(text, "MemTotal") * 1024, value(text, "MemAvailable") * 1024);
            news["memory"] = json!({ "used": all.saturating_sub(free), "all": all });
        }
        if let Some(graphics) = &mut self.graphics {
            news["graphics"] = graphics.read(took).into();
        }
        if let Some((file, devices)) = &mut self.network {
            let text = file.text();
            devices.learn(text.lines().filter_map(|line| Some(line.split_once(':')?.0.trim())));
            let now = network_bytes(text, |name| devices.is_real(name));
            let before = std::mem::replace(&mut self.moved, now);
            news["network"] = json!({ "down": per_second(now.0, before.0, took), "up": per_second(now.1, before.1, took) });
        }
        if let Some((file, devices)) = &mut self.disk {
            let text = file.text();
            devices.learn(text.lines().filter_map(|line| line.split_whitespace().nth(2)));
            let now = disk_bytes(text, |name| devices.is_real(name));
            let before = std::mem::replace(&mut self.carried, now);
            news["disk"] = json!({ "read": per_second(now.0, before.0, took), "written": per_second(now.1, before.1, took) });
        }
        if let Some(file) = &mut self.temperature {
            news["temperature"] = file.number().map(|value| (value as f64 / 1000.0).round()).into();
        }
        if let Some(battery) = &mut self.battery {
            news["battery"] = battery.read();
        }
        let own = own_time();
        news["own"] = percent((own - std::mem::replace(&mut self.own, own)).as_secs_f64(), took.as_secs_f64().max(0.001));
        news
    }
}

/// With two digits behind the point, which only the time of the monitor itself needs.
fn percent(part: f64, all: f64) -> Value {
    ((part / all * 10_000.0).round() / 100.0).clamp(0.0, 100.0).into()
}

/// The processor time of this thread since it began.
fn own_time() -> Duration {
    let mut now = unsafe { std::mem::zeroed::<libc::timespec>() };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut now) };
    Duration::new(now.tv_sec as u64, now.tv_nsec as u32)
}

fn text_of(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default().trim().to_owned()
}

/// The folders in a folder of /sys, always in the same order.
fn folders(path: PathBuf) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(path).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    all.sort();
    all
}

/// The sensor of the processor. Others, such as one of a disk, would be read as if it was hot.
fn thermometer(root: &Path) -> Option<Open> {
    let sensors = folders(root.join("sys/class/hwmon"));
    for wanted in ["coretemp", "k10temp", "zenpower", "cpu_thermal", "acpitz"] {
        for sensor in sensors.iter().filter(|sensor| text_of(sensor.join("name")) == wanted) {
            // One processor has a sensor for each core and one for all of them.
            let labels = (1..=16).filter(|at| ["Package id 0", "Tctl", "Tdie"].contains(&text_of(sensor.join(format!("temp{at}_label"))).as_str()));
            let at = labels.chain([1]).next().unwrap_or(1);
            if let Some(mut file) = Open::new(sensor.join(format!("temp{at}_input"))) {
                if file.number().is_some_and(|value| value > 0) {
                    return Some(file);
                }
            }
        }
    }
    let zones = folders(root.join("sys/class/thermal"));
    let zone = zones.iter().find(|zone| text_of(zone.join("type")) == "x86_pkg_temp")?;
    Open::new(zone.join("temp"))
}

struct Battery {
    folder: PathBuf,
    read: Option<Instant>,
    last: Value,
}

fn battery(root: &Path) -> Option<Battery> {
    let is_battery = |folder: &PathBuf| text_of(folder.join("type")) == "Battery" && text_of(folder.join("scope")) != "Device";
    let folder = folders(root.join("sys/class/power_supply")).into_iter().find(is_battery)?;
    power_of(&folder).map(|_| Battery { folder, read: None, last: Value::Null })
}

/// In watts. Some batteries tell the current instead.
fn power_of(folder: &Path) -> Option<f64> {
    let number = |name: &str| text_of(folder.join(name)).parse::<f64>().ok().map(f64::abs);
    let power = number("power_now").map(|power| power / 1e6);
    power.or_else(|| Some(number("current_now")? * number("voltage_now")? / 1e12))
}

impl Battery {
    fn read(&mut self) -> Value {
        if self.read.is_none_or(|read| read.elapsed() >= BATTERY_EVERY) {
            self.read = Some(Instant::now());
            let watts = power_of(&self.folder).map(|watts| (watts * 10.0).round() / 10.0);
            self.last = json!({ "watts": watts, "charging": text_of(self.folder.join("status")) == "Charging" });
        }
        self.last.clone()
    }
}

/* ---------- Graphics ---------- */

/// How each driver tells how much it has to do.
enum Graphics {
    /// The driver keeps the number itself: amdgpu.
    Told { file: Open, power: PathBuf, driver: String },
    /// The driver tells for each program how long it kept each part busy: i915 and xe.
    Counted(Box<Clients>),
    /// The program of the maker writes a line now and then.
    Nvidia { child: Child, last: Arc<Mutex<Option<u64>>> },
}

impl Graphics {
    fn find(root: &Path) -> Answer<Self> {
        let is_card = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            name.strip_prefix("card").is_some_and(|number| number.bytes().all(|digit| digit.is_ascii_digit()))
        };
        let cards: Vec<(PathBuf, String)> = folders(root.join("sys/class/drm")).into_iter().filter(is_card).filter_map(|card| {
            let driver = fs::read_link(card.join("device/driver")).ok()?.file_name()?.to_string_lossy().into_owned();
            Some((card.join("device"), driver))
        }).collect();
        // The card that does the hard work comes first, when there are two.
        if cards.iter().any(|(_, driver)| driver.starts_with("nvidia")) {
            if let Some(nvidia) = Self::nvidia(&root.join("usr/bin/nvidia-smi")) {
                return Ok(nvidia);
            }
        }
        for (card, driver) in &cards {
            if let Some(mut file) = Open::new(card.join("gpu_busy_percent")) {
                if file.number().is_some() {
                    return Ok(Graphics::Told { file, power: card.join("power/runtime_status"), driver: driver.clone() });
                }
            }
        }
        if let Some((_, driver)) = cards.iter().find(|(_, driver)| ["i915", "xe"].contains(&driver.as_str())) {
            return Ok(Graphics::Counted(Box::new(Clients::new(root.join("proc"), driver))));
        }
        Err(match cards.first() {
            Some((_, driver)) => format!("The driver of the graphics card ({driver}) does not tell how busy it is"),
            None => "There is no driver for a graphics card".into(),
        })
    }

    fn nvidia(program: &Path) -> Option<Self> {
        let args = ["--query-gpu=utilization.gpu", "--format=csv,noheader,nounits", "--loop=2"];
        let mut child = Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let last = Arc::new(Mutex::new(None));
        let (output, news) = (child.stdout.take()?, Arc::clone(&last));
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                *news.lock().unwrap() = line.trim().parse().ok();
            }
        });
        Some(Graphics::Nvidia { child, last })
    }

    fn read(&mut self, took: Duration) -> Option<f64> {
        match self {
            // Reading would wake a card that sleeps.
            Graphics::Told { power, .. } if text_of(&*power) == "suspended" => Some(0.0),
            Graphics::Told { file, .. } => file.number().map(|value| value as f64),
            Graphics::Counted(clients) => clients.read(took),
            Graphics::Nvidia { last, .. } => last.lock().unwrap().map(|value| value as f64),
        }
    }
}

impl Drop for Graphics {
    fn drop(&mut self) {
        if let Graphics::Nvidia { child, .. } = self {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// The drivers that tell for each program how busy it keeps the card.
const TELLS_EACH: [&str; 3] = ["i915", "xe", "amdgpu"];

/// What the graphics card does, for the app Activity: all of it, and for each process.
pub struct Drawing {
    all: Answer<Graphics>,
    each: Option<Clients>,
    at: Instant,
}

impl Drawing {
    pub fn begin() -> Self {
        Self::of(Path::new("/"))
    }

    fn of(root: &Path) -> Self {
        let all = Graphics::find(root);
        let driver = match &all {
            Ok(Graphics::Told { driver, .. }) => driver.clone(),
            Ok(Graphics::Counted(clients)) => clients.driver.clone(),
            _ => String::new(),
        };
        let each = TELLS_EACH.contains(&driver.as_str()).then(|| Clients::new(root.join("proc"), &driver));
        Drawing { all, each, at: Instant::now() }
    }

    /// All of it in percent since the last look, or why nobody knows, and the share of each process.
    pub fn read(&mut self) -> (Value, HashMap<u32, f64>) {
        let took = self.at.elapsed();
        self.at = Instant::now();
        let (sum, shares) = self.each.as_mut().map(|clients| clients.look_at_each(took)).unwrap_or_default();
        let about = match &mut self.all {
            Ok(Graphics::Counted(_)) => json!({ "busy": sum, "each": true }),
            Ok(graphics) => json!({ "busy": graphics.read(took), "each": self.each.is_some() }),
            Err(reason) => json!({ "problem": reason, "each": false }),
        };
        (about, shares)
    }
}

/// The time each part of the card was busy, in nanoseconds or in cycles out of all there were.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Work {
    busy: u64,
    all: u64,
    parts: u64,
}

type Parts = HashMap<String, Work>;

/// What a program has open for drawing, from /proc/…/fdinfo: its number and its parts.
fn read_client(text: &str, driver: &str) -> Option<(u64, Parts)> {
    let lines = || text.lines().filter_map(|line| line.split_once(':')).map(|(key, value)| (key, value.trim()));
    let number = |value: &str| value.split_whitespace().next()?.parse::<u64>().ok();
    if !lines().any(|line| line == ("drm-driver", driver)) {
        return None;
    }
    type Place = fn(&mut Work) -> &mut u64;
    // The longest name comes first, or the second one would take it.
    let places: [(&str, Place); 4] = [
        ("drm-engine-capacity-", |work| &mut work.parts),
        ("drm-engine-", |work| &mut work.busy),
        ("drm-cycles-", |work| &mut work.busy),
        ("drm-total-cycles-", |work| &mut work.all),
    ];
    let mut parts = Parts::new();
    for (key, value) in lines() {
        let found = places.iter().find_map(|(start, place)| Some((key.strip_prefix(start)?, place)));
        if let (Some((name, place)), Some(value)) = (found, number(value)) {
            *place(parts.entry(name.to_owned()).or_default()) = value;
        }
    }
    Some((lines().find(|(key, _)| *key == "drm-client-id").and_then(|(_, value)| number(value))?, parts))
}

/// How busy the busiest part was between two looks, in percent.
fn share(now: &HashMap<u64, Parts>, before: &HashMap<u64, Parts>, took: Duration) -> f64 {
    let mut sums = Parts::new();
    for (client, parts) in now {
        // A program that is new here can have worked for hours before.
        let Some(old) = before.get(client) else { continue };
        for (name, work) in parts {
            let old = old.get(name).copied().unwrap_or(*work);
            let sum = sums.entry(name.clone()).or_default();
            sum.busy += work.busy.saturating_sub(old.busy);
            sum.all = sum.all.max(work.all.saturating_sub(old.all));
            sum.parts = work.parts.max(1);
        }
    }
    let shares = sums.values().map(|sum| {
        let all = if sum.all > 0 { sum.all as f64 } else { took.as_nanos().max(1) as f64 };
        sum.busy as f64 / all / sum.parts as f64 * 100.0
    });
    shares.fold(0.0, f64::max).min(100.0).round()
}

/// The programs of the user that draw with the card. Those of others are not told to us, but
/// nothing of the system itself draws.
struct Clients {
    proc: PathBuf,
    driver: String,
    /// The process, and where the kernel tells about it.
    files: Vec<(u32, PathBuf)>,
    looked: Option<Instant>,
    /// Processes that did not draw, and when they were first seen.
    others: HashMap<u32, Instant>,
    before: HashMap<u64, Parts>,
}

impl Clients {
    fn new(proc: PathBuf, driver: &str) -> Self {
        Clients { proc, driver: driver.to_owned(), files: Vec::new(), looked: None, others: HashMap::new(), before: HashMap::new() }
    }

    fn look(&mut self) {
        let entries = fs::read_dir(&self.proc).into_iter().flatten().flatten();
        let numbers: HashSet<u32> = entries.filter_map(|entry| entry.file_name().to_str()?.parse().ok()).collect();
        self.others.retain(|number, _| numbers.contains(number));
        self.files.clear();
        let mut clients = HashSet::new();
        for number in numbers {
            // Whoever draws begins with it soon after the start.
            if self.others.get(&number).is_some_and(|seen| seen.elapsed() > LOOK_EVERY * 3) {
                continue;
            }
            let folder = self.proc.join(number.to_string());
            let mut draws = false;
            for entry in fs::read_dir(folder.join("fd")).into_iter().flatten().flatten() {
                if !fs::read_link(entry.path()).is_ok_and(|place| place.starts_with("/dev/dri")) {
                    continue;
                }
                let file = folder.join("fdinfo").join(entry.file_name());
                if let Some((client, _)) = read_client(&text_of(&file), &self.driver) {
                    draws = true;
                    if clients.insert(client) {
                        self.files.push((number, file));
                    }
                }
            }
            if draws {
                self.others.remove(&number);
            } else {
                self.others.entry(number).or_insert_with(Instant::now);
            }
        }
    }

    fn read(&mut self, took: Duration) -> Option<f64> {
        let now = self.count().into_values().flatten().collect();
        let busy = share(&now, &self.before, took);
        self.before = now;
        Some(busy)
    }

    /// The same, and also how much of it each process has.
    fn look_at_each(&mut self, took: Duration) -> (f64, HashMap<u32, f64>) {
        let now = self.count();
        let shares = now.iter().map(|(number, parts)| (*number, share(parts, &self.before, took))).collect();
        let all = now.into_values().flatten().collect();
        let busy = share(&all, &self.before, took);
        self.before = all;
        (busy, shares)
    }

    /// What each process has used until now.
    fn count(&mut self) -> HashMap<u32, HashMap<u64, Parts>> {
        if self.looked.is_none_or(|looked| looked.elapsed() >= LOOK_EVERY) {
            self.looked = Some(Instant::now());
            self.look();
        }
        let mut now: HashMap<u32, HashMap<u64, Parts>> = HashMap::new();
        for (number, file) in &self.files {
            if let Some((client, parts)) = read_client(&text_of(file), &self.driver) {
                now.entry(*number).or_default().insert(client, parts);
            }
        }
        now
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// A small computer in a folder.
    struct Computer(PathBuf);

    impl Computer {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("uos-monitor-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Computer(root)
        }

        fn put(&self, path: &str, text: &str) -> &Self {
            let full = self.0.join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, text).unwrap();
            self
        }

        fn card(&self, driver: &str) -> &Self {
            self.put("sys/class/drm/card1/device/vendor", "").put("sys/class/drm/card1-HDMI-A-1/status", "connected");
            symlink(format!("../../../../bus/{driver}"), self.0.join("sys/class/drm/card1/device/driver")).unwrap();
            self
        }
    }

    impl Drop for Computer {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn numbers_are_compared_with_the_look_before() {
        let computer = Computer::new("all");
        computer.put("proc/stat", "cpu  100 0 100 800 0 0 0 0 0 0\n").put("proc/meminfo", "MemTotal: 1000 kB\nMemAvailable: 400 kB\n")
            .put("proc/net/dev", "Inter-|\n face |\n  eth0: 1000 1 0 0 0 0 0 0 500 1 0 0 0 0 0 0\n    lo: 9 1 0 0 0 0 0 0 9 1 0 0 0 0 0 0\n")
            .put("proc/diskstats", " 8 0 sda 1 0 10 0 1 0 20 0 0 0 0\n 8 1 sda1 1 0 10 0 1 0 20 0 0 0 0\n")
            .put("sys/class/net/eth0/device/vendor", "").put("sys/class/net/lo/mtu", "1").put("sys/block/sda/device/vendor", "")
            .put("sys/class/hwmon/hwmon0/name", "nvme\n").put("sys/class/hwmon/hwmon0/temp1_input", "70000\n")
            .put("sys/class/hwmon/hwmon1/name", "coretemp\n").put("sys/class/hwmon/hwmon1/temp2_label", "Core 0\n")
            .put("sys/class/hwmon/hwmon1/temp1_label", "Package id 0\n").put("sys/class/hwmon/hwmon1/temp1_input", "48600\n")
            .put("sys/class/power_supply/BAT0/type", "Battery\n").put("sys/class/power_supply/BAT0/status", "Discharging\n")
            .put("sys/class/power_supply/BAT0/current_now", "1500000\n").put("sys/class/power_supply/BAT0/voltage_now", "12000000\n");
        let mut reader = Reader::new(&computer.0, &KINDS);
        reader.read();
        computer.put("proc/stat", "cpu  150 0 100 850 0 0 0 0 0 0\n").put("proc/net/dev", "  eth0: 3000 1 0 0 0 0 0 0 500 1 0 0 0 0 0 0\n    lo: 99999 1 0 0 0 0 0 0 9 1 0 0 0 0 0 0\n");
        reader.at = Instant::now() - Duration::from_secs(2);
        let news = reader.read();
        assert_eq!(news["processor"], 50.0);
        assert_eq!(news["memory"], json!({ "used": 600 * 1024, "all": 1000 * 1024 }));
        let down = news["network"]["down"].as_u64().unwrap();
        assert!((990..=1000).contains(&down) && news["network"]["up"] == 0, "{news}");
        assert_eq!(news["disk"], json!({ "read": 0, "written": 0 }));
        assert_eq!(news["temperature"], 49.0);
        assert_eq!(news["battery"], json!({ "watts": 18.0, "charging": false }));
        assert!(news.get("graphics").is_none() && news["own"].as_f64().unwrap() < 1.0);
    }

    #[test]
    fn a_driver_that_tells_nothing_is_named() {
        let computer = Computer::new("nothing");
        assert!(Graphics::find(&computer.0).err().unwrap().contains("no driver"));
        computer.card("virtio_gpu");
        let sources = sources_of(&computer.0);
        assert_eq!((&sources["graphics"], &sources["battery"], &sources["temperature"]), (&false.into(), &false.into(), &false.into()));
        assert!(sources["graphicsProblem"].as_str().unwrap().contains("(virtio_gpu)"));
    }

    #[test]
    fn amd_tells_a_number_and_is_not_woken_for_it() {
        let computer = Computer::new("amd");
        computer.card("amdgpu").put("sys/class/drm/card1/device/gpu_busy_percent", "37\n").put("sys/class/drm/card1/device/power/runtime_status", "active\n");
        let mut graphics = Graphics::find(&computer.0).ok().unwrap();
        assert_eq!(graphics.read(SOON), Some(37.0));
        computer.put("sys/class/drm/card1/device/power/runtime_status", "suspended\n");
        assert_eq!(graphics.read(SOON), Some(0.0));
    }

    #[test]
    fn intel_tells_the_time_of_each_program() {
        let client = |id: u64, render: u64, video: u64| {
            format!("pos:\t0\ndrm-driver:\ti915\ndrm-client-id:\t{id}\ndrm-engine-render:\t{render} ns\ndrm-engine-video:\t{video} ns\ndrm-engine-capacity-video:\t2\n")
        };
        let computer = Computer::new("intel");
        computer.card("i915");
        for (process, id) in [(100, 1), (200, 2)] {
            // The same client can be open two times in one program.
            for file in [5, 6] {
                computer.put(&format!("proc/{process}/fdinfo/{file}"), &client(id, 1_000_000_000, 0)).put(&format!("proc/{process}/fd/x"), "");
                symlink("/dev/dri/renderD128", computer.0.join(format!("proc/{process}/fd/{file}"))).unwrap();
            }
        }
        computer.put("proc/300/fd/1", "");
        let mut graphics = Graphics::find(&computer.0).ok().unwrap();
        assert_eq!(graphics.read(SOON), Some(0.0), "what was before does not count");
        for (process, id, render) in [(100, 1, 1_250_000_000), (200, 2, 1_100_000_000)] {
            for file in [5, 6] {
                computer.put(&format!("proc/{process}/fdinfo/{file}"), &client(id, render, 1_000_000_000));
            }
        }
        // Rendering took 35 % of the second, each of the two video parts 100 %.
        assert_eq!(graphics.read(Duration::from_secs(1)), Some(100.0));
        let (id, parts) = read_client(&client(7, 5, 6), "i915").unwrap();
        assert_eq!((id, parts["video"], parts["render"].busy), (7, Work { busy: 6, all: 0, parts: 2 }, 5));
        assert!(read_client(&client(7, 5, 6), "xe").is_none());
    }

    #[test]
    fn each_process_has_its_share_where_the_driver_tells_it() {
        let client = |id: u64, gfx: u64| format!("drm-driver:\tamdgpu\ndrm-client-id:\t{id}\ndrm-engine-gfx:\t{gfx} ns\n");
        let computer = Computer::new("each");
        computer.card("amdgpu").put("sys/class/drm/card1/device/gpu_busy_percent", "60\n");
        for (process, id) in [(100, 1), (200, 2)] {
            computer.put(&format!("proc/{process}/fdinfo/5"), &client(id, 0)).put(&format!("proc/{process}/fd/x"), "");
            symlink("/dev/dri/renderD128", computer.0.join(format!("proc/{process}/fd/5"))).unwrap();
        }
        let mut drawing = Drawing::of(&computer.0);
        drawing.read();
        computer.put("proc/100/fdinfo/5", &client(1, 500_000_000)).put("proc/200/fdinfo/5", &client(2, 100_000_000));
        drawing.at = Instant::now() - Duration::from_secs(1);
        let (all, shares) = drawing.read();
        assert_eq!(all, json!({ "busy": 60.0, "each": true }));
        assert_eq!((shares[&100], shares[&200]), (50.0, 10.0));
        // Another driver only knows all of it, or nothing.
        let other = Computer::new("each-not");
        other.card("nouveau");
        let (all, shares) = Drawing::of(&other.0).read();
        assert!(all["problem"].as_str().unwrap().contains("(nouveau)") && all["each"] == false && shares.is_empty());
    }

    #[test]
    fn newer_intel_cards_count_cycles() {
        let look = |busy: u64, all: u64| {
            let text = format!("drm-driver: xe\ndrm-client-id: 3\ndrm-cycles-rcs: {busy}\ndrm-total-cycles-rcs: {all}\n");
            HashMap::from([read_client(&text, "xe").unwrap()])
        };
        assert_eq!(share(&look(300, 2000), &look(100, 1000), SOON), 20.0);
        assert_eq!(share(&look(300, 2000), &HashMap::new(), SOON), 0.0);
    }

    /// Printed, so that the log of the checks shows what the monitor costs.
    #[test]
    fn one_look_costs_almost_nothing() {
        let mut reader = Reader::new(Path::new("/"), &KINDS);
        reader.read();
        let start = own_time();
        for _ in 0..200 {
            reader.read();
        }
        let one = (own_time() - start) / 200;
        eprintln!("One look of the monitor takes {} µs of processor time", one.as_micros());
        assert!(one < Duration::from_millis(5));
    }

    #[test]
    fn only_known_wishes_are_heard() {
        assert!(set(&json!({ "every": 3, "kinds": [] })).is_err() && set(&Value::Null).is_err());
        assert!(set(&json!({ "every": 1, "kinds": ["../../etc"] })).is_ok());
        assert!(WANTED.lock().unwrap().kinds.is_empty());
    }
}
