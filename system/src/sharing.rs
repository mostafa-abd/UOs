//! Asks the user before an app may film the screen.
//!
//! Apps ask the portal, the portal asks xdg-desktop-portal-wlr, and that starts
//! "bridge --share-screen" and films only the display whose name it prints. Nothing printed means
//! no. The question is shown by the shell, and the answer comes from the page.

use crate::run::{run, Answer};
use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::Duration;

/// Without an answer after this time it is a no.
const PATIENCE: Duration = Duration::from_secs(60);
const PORTAL: &str = "xdg-desktop-portal-wlr.service";

/// Where the answer of the page goes, while there is a question.
static QUESTION: Mutex<Option<Sender<Option<String>>>> = Mutex::new(None);

fn socket() -> PathBuf {
    crate::session::folder().join("share")
}

/// The program that the portal starts. Prints the name of the display, or nothing.
pub fn ask() -> std::io::Result<()> {
    let mut stream = UnixStream::connect(socket())?;
    stream.set_read_timeout(Some(PATIENCE + Duration::from_secs(10)))?;
    let mut name = String::new();
    stream.read_to_string(&mut name)?;
    if !name.is_empty() {
        println!("{name}");
    }
    Ok(())
}

/// Only a display that is there can be chosen.
fn wait_for_answer(answers: &Receiver<Option<String>>, displays: &[String]) -> Option<String> {
    answers.recv_timeout(PATIENCE).ok().flatten().filter(|name| displays.contains(name))
}

/// Answers one question after the other. `displays` gives a list of { name, title }, which is empty
/// while the screen is locked. `show` draws the question, and takes it away again for an empty list.
pub fn listen(displays: impl Fn() -> Vec<Value>, show: impl Fn(Vec<Value>)) -> std::io::Result<()> {
    let _ = std::fs::remove_file(socket());
    for stream in UnixListener::bind(socket())?.incoming() {
        let list = displays();
        let names: Vec<String> = list.iter().filter_map(|display| display["name"].as_str().map(str::to_owned)).collect();
        if names.is_empty() {
            continue;
        }
        let (sender, answers) = channel();
        *QUESTION.lock().unwrap() = Some(sender);
        show(list);
        let name = wait_for_answer(&answers, &names);
        *QUESTION.lock().unwrap() = None;
        show(Vec::new());
        if let (Some(name), Ok(mut stream)) = (name, stream) {
            let _ = stream.write_all(name.as_bytes());
        }
    }
    Ok(())
}

/// The answer of the user: the name of a display, or anything else for no.
pub fn answer(name: &Value) -> Answer<Value> {
    let question = QUESTION.lock().unwrap().take().ok_or("The app does not wait any more")?;
    question.send(name.as_str().map(str::to_owned)).map_err(|_| "The app does not wait any more")?;
    Ok(Value::Null)
}

/// Ends all filming at once. The portal starts again when an app asks.
pub fn stop() -> Answer<Value> {
    run("systemctl", &["--user", "stop", PORTAL], 20).map(|_| Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_yes_for_a_display_that_is_there_counts() {
        let displays = ["eDP-1".to_owned(), "HDMI-A-1".to_owned()];
        for (said, heard) in [(Some("eDP-1"), Some("eDP-1")), (Some("DP-9"), None), (Some(""), None), (None, None)] {
            let (sender, answers) = channel();
            sender.send(said.map(str::to_owned)).unwrap();
            assert_eq!(wait_for_answer(&answers, &displays).as_deref(), heard);
        }
        // The page went away without an answer.
        let (sender, answers) = channel();
        drop(sender);
        assert_eq!(wait_for_answer(&answers, &displays), None);
        assert!(answer(&"eDP-1".into()).is_err());
    }
}
