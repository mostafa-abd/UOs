//! The clipboard of this computer. A phone fills it, and it goes to a phone only after a click.

use crate::run::{run, Answer};
use std::io::Write;
use std::process::{Command, Stdio};

const MOST: usize = 1 << 20;

/// wl-copy stays in the background until something else is copied, so nothing waits for its end.
pub fn put(text: &str) -> Answer<()> {
    let failed = |error: std::io::Error| format!("The text was not copied: {error}");
    let mut command = Command::new("wl-copy");
    command.args(["--type", "text/plain;charset=utf-8"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = command.spawn().map_err(failed)?;
    if let Some(mut pipe) = child.stdin.take() {
        pipe.write_all(text.as_bytes()).map_err(failed)?;
    }
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn get() -> Answer<String> {
    let text = run("wl-paste", &["--no-newline", "--type", "text"], 5).unwrap_or_default();
    match text.len() {
        0 => Err("There is no text on the clipboard".into()),
        MOST.. => Err("The text on the clipboard is too long".into()),
        _ => Ok(text),
    }
}
