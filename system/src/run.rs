//! Starts other programs. Arguments are always passed one by one, never through a shell.

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub type Answer<T> = Result<T, String>;

/// Runs a program to its end and returns what it wrote. It is stopped when it takes too long.
pub fn run(program: &str, args: &[&str], seconds: u64) -> Answer<String> {
    run_with(program, args, None, seconds)
}

pub fn run_with(program: &str, args: &[&str], input: Option<&str>, seconds: u64) -> Answer<String> {
    let (is_good, output, errors) = finish(program, args, input, seconds)?;
    if is_good {
        return Ok(output);
    }
    let reason = errors.lines().rev().find(|line| !line.trim().is_empty());
    let reason = reason.or_else(|| output.lines().rev().find(|line| !line.trim().is_empty()));
    Err(reason.unwrap_or("It failed without a reason").trim().to_owned())
}

/// What a program wrote, also when it says that it did not do its work.
pub fn words_of(program: &str, args: &[&str], seconds: u64) -> String {
    finish(program, args, None, seconds).map_or_else(|_| String::new(), |(_, output, _)| output)
}

/// Whether the program succeeded, what it wrote, and its errors.
fn finish(program: &str, args: &[&str], input: Option<&str>, seconds: u64) -> Answer<(bool, String, String)> {
    let mut child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("{program} did not start: {error}"))?;

    if let (Some(text), Some(mut pipe)) = (input, child.stdin.take()) {
        let text = text.to_owned();
        std::thread::spawn(move || pipe.write_all(text.as_bytes()));
    }
    let output = reader(child.stdout.take());
    let errors = reader(child.stderr.take());

    let end = Instant::now() + Duration::from_secs(seconds);
    let status = loop {
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(status) => break status,
            None if Instant::now() > end => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program} took too long"));
            }
            None => std::thread::sleep(Duration::from_millis(15)),
        }
    };
    Ok((status.success(), output.join().unwrap_or_default(), if status.success() { String::new() } else { errors.join().unwrap_or_default() }))
}

fn reader(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// The language and the formats of apps, as region.rs has made them.
static WORDS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

pub fn set_words(words: Vec<(String, String)>) {
    *WORDS.lock().unwrap() = words;
}

/// Starts an app that goes on by itself. An app that fails at once is reported.
pub fn start(program: &str, args: &[&str]) -> Answer<()> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.envs(WORDS.lock().unwrap().iter().cloned());
    // A session of its own, so the app does not end together with the shell.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = command.spawn().map_err(|error| format!("{program} did not start: {error}"))?;
    let end = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < end {
        if let Ok(Some(status)) = child.try_wait() {
            return if status.success() { Ok(()) } else { Err("The app closed right after it started".into()) };
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::spawn(move || child.wait());
    Ok(())
}
