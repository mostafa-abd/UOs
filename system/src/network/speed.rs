//! Measures how fast the internet is, with data that is thrown away. The other end is a server of
//! Cloudflare close to the user, which offers this to everybody. The page says so before.

use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PLACE: &str = "https://speed.cloudflare.com";
/// One connection alone is often slower than the line.
const LANES: usize = 6;
const TIME: Duration = Duration::from_secs(9);
/// The first moments of a connection are slow, and say little. A fast line is through them sooner.
const START: Duration = Duration::from_secs(2);
const SHORT_START: Duration = Duration::from_millis(750);
const START_BYTES: u64 = 20_000_000;
/// Many people pay for each gigabyte. A fast line has shown what it can after this much.
const MOST_BYTES: u64 = 80_000_000;

static STOPPED: AtomicBool = AtomicBool::new(false);
static RUNS: AtomicBool = AtomicBool::new(false);

pub fn stop() {
    STOPPED.store(true, Ordering::Relaxed);
}

/// Milliseconds there and back. The middle one of several, because single ones can be slow.
fn delay() -> Answer<f64> {
    let url = format!("{PLACE}/__down?bytes=0&n=[1-8]");
    let text = run("curl", &["--silent", "--show-error", "--max-time", "10", "--output", "/dev/null", "--write-out", "%{time_pretransfer} %{time_starttransfer}\n", &url], 15)
        .map_err(|_| "The server for the test does not respond. Is there an internet connection?")?;
    middle(&text).ok_or_else(|| "The server for the test does not respond".into())
}

fn middle(text: &str) -> Option<f64> {
    let times = text.lines().filter_map(|line| line.split_once(' ')).filter_map(|(from, to)| Some((to.parse::<f64>().ok()? - from.parse::<f64>().ok()?) * 1000.0));
    let mut times: Vec<f64> = times.filter(|time| *time > 0.0).collect();
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied()
}

fn curl(is_up: bool) -> std::io::Result<Child> {
    let limit = (TIME.as_secs() + 1).to_string();
    let mut command = Command::new("curl");
    command.args(["--silent", "--max-time", &limit, "--connect-timeout", "5"]);
    if is_up {
        command.args(["--request", "POST", "--upload-file", "-", "--output", "/dev/null", &format!("{PLACE}/__up")]);
        command.stdin(Stdio::piped()).stdout(Stdio::null());
    } else {
        command.arg(format!("{PLACE}/__down?bytes=25000000&n=[1-200]")).stdin(Stdio::null()).stdout(Stdio::piped());
    }
    command.stderr(Stdio::null()).spawn()
}

fn has_begun(time: Duration, bytes: u64) -> bool {
    time >= START || (time >= SHORT_START && bytes >= START_BYTES)
}

/// `measured` is the time since the start was over.
fn is_enough(time: Duration, measured: Duration, bytes: u64) -> bool {
    time >= TIME || (measured >= Duration::from_secs(1) && bytes >= MOST_BYTES)
}

/// Moves data in one direction and tells the speed while it runs. Returns megabits per second and
/// the bytes that were used.
fn measure(is_up: bool, tell: &impl Fn(Value)) -> Answer<(f64, u64)> {
    let moved = Arc::new(AtomicU64::new(0));
    let mut lanes: Vec<Child> = Vec::new();
    for _ in 0..LANES {
        let mut lane = curl(is_up).map_err(|error| error.to_string())?;
        let moved = Arc::clone(&moved);
        let (output, input) = (lane.stdout.take(), lane.stdin.take());
        std::thread::spawn(move || {
            let mut part = vec![0x55; 64 * 1024];
            let count = |size: usize| moved.fetch_add(size as u64, Ordering::Relaxed);
            if let Some(mut output) = output {
                while let Ok(size @ 1..) = output.read(&mut part) {
                    count(size);
                }
            } else if let Some(mut input) = input {
                while let Ok(size @ 1..) = input.write(&part) {
                    count(size);
                }
            }
        });
        lanes.push(lane);
    }
    let begin = Instant::now();
    let (mut first, mut speed) = (None, 0.0);
    while !STOPPED.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(250));
        let (time, bytes) = (begin.elapsed(), moved.load(Ordering::Relaxed));
        if first.is_none() && !has_begun(time, bytes) {
            continue;
        }
        let (from, already) = *first.get_or_insert((time, bytes));
        let passed = time - from;
        if passed > Duration::from_millis(200) {
            speed = (bytes - already) as f64 * 8.0 / passed.as_secs_f64() / 1e6;
            let part = (time.as_secs_f64() / TIME.as_secs_f64()).max(bytes as f64 / MOST_BYTES as f64).min(1.0);
            tell(json!({ "way": if is_up { "up" } else { "down" }, "speed": speed, "part": part }));
        }
        if is_enough(time, passed, bytes) {
            break;
        }
    }
    for mut lane in lanes {
        let _ = lane.kill();
        let _ = lane.wait();
    }
    let bytes = moved.load(Ordering::Relaxed);
    if STOPPED.load(Ordering::Relaxed) {
        Err("Stopped".into())
    } else if bytes < 50_000 {
        Err("The server for the test does not respond. Is there an internet connection?".into())
    } else {
        Ok((speed, bytes))
    }
}

pub fn test(tell: impl Fn(Value)) -> Answer<Value> {
    if RUNS.swap(true, Ordering::Relaxed) {
        return Err("The test is already running".into());
    }
    STOPPED.store(false, Ordering::Relaxed);
    let result = (|| {
        let delay = delay()?;
        tell(json!({ "way": "delay", "delay": delay }));
        let (down, first) = measure(false, &tell)?;
        let (up, second) = measure(true, &tell)?;
        Ok(json!({ "delay": delay, "down": down, "up": up, "bytes": first + second }))
    })();
    RUNS.store(false, Ordering::Relaxed);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_line_does_not_use_up_gigabytes() {
        // What a line of so many megabits uses in one direction, looked at four times in a second.
        let used = |speed: u64| {
            let mut first = None;
            (1..).map(|step| (Duration::from_millis(step * 250), speed * 1_000_000 / 8 * step / 4)).find(|(time, bytes)| {
                if first.is_none() && has_begun(*time, *bytes) {
                    first = Some(*time);
                }
                first.is_some_and(|first| is_enough(*time, *time - first, *bytes))
            })
        };
        assert_eq!(used(8), Some((TIME, 9_000_000)));
        assert!(used(100).unwrap().1 <= 90_000_000);
        assert!(used(1000).unwrap().1 <= 250_000_000);
        assert!(used(1000).unwrap().0 >= Duration::from_millis(1750));
    }

    #[test]
    fn the_middle_time_counts() {
        let time = middle("0.100 0.120\n0.000 0.500\n0.000 0.021\nx\n").unwrap();
        assert!((time - 21.0).abs() < 0.01, "{time}");
        assert_eq!(middle(""), None);
    }
}
