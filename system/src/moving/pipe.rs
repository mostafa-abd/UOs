//! A browser that this program starts and speaks to through two pipes that only it holds, as
//! browser.rs does with the page of the desktop. It is started for a short time without a window,
//! never beside one that is open, and ends when this value is dropped.

use crate::run::Answer;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub struct Pipe {
    child: Child,
    commands: std::fs::File,
    answers: std::fs::File,
    heard: Vec<u8>,
    last: u64,
}

pub const SILENT: &str = "The browser did not respond";

fn pipe() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    if unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

/// Sign-ins go through these. Nothing of them stays in the memory that is given back.
pub fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

impl Pipe {
    pub fn start(program: &str, args: &[&str]) -> Answer<Self> {
        let open = || -> std::io::Result<Self> {
            let (commands_out, commands_in) = pipe()?;
            let (answers_out, answers_in) = pipe()?;
            let (read, write) = (commands_out.as_raw_fd(), answers_in.as_raw_fd());
            let mut command = Command::new(program);
            command.args(args).arg("--remote-debugging-pipe").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            // It expects its commands on 3 and writes its answers to 4.
            unsafe {
                command.pre_exec(move || {
                    let read = libc::fcntl(read, libc::F_DUPFD, 10);
                    let write = libc::fcntl(write, libc::F_DUPFD, 10);
                    if read < 0 || write < 0 || libc::dup2(read, 3) < 0 || libc::dup2(write, 4) < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    libc::close(read);
                    libc::close(write);
                    Ok(())
                });
            }
            let child = command.spawn()?;
            Ok(Pipe { child, commands: commands_in.into(), answers: answers_out.into(), heard: Vec::new(), last: 0 })
        };
        let mut pipe = open().map_err(|error| format!("The browser did not start: {error}"))?;
        pipe.ask_in("", "Browser.getVersion", json!({}), 40)?;
        Ok(pipe)
    }

    pub fn ask(&mut self, method: &str, params: Value) -> Answer<Value> {
        self.ask_in("", method, params, 30)
    }

    pub fn ask_in(&mut self, session: &str, method: &str, params: Value, seconds: u64) -> Answer<Value> {
        self.last += 1;
        let mut message = json!({ "id": self.last, "method": method, "params": params });
        if !session.is_empty() {
            message["sessionId"] = session.into();
        }
        let mut bytes = message.to_string().into_bytes();
        bytes.push(0);
        let sent = self.commands.write_all(&bytes);
        wipe(&mut bytes);
        forget(message);
        sent.map_err(|_| SILENT)?;
        let end = Instant::now() + Duration::from_secs(seconds);
        loop {
            let mut one = self.next(end)?;
            let message = serde_json::from_slice::<Value>(&one);
            wipe(&mut one);
            let Ok(mut message) = message else { continue };
            if message["id"].as_u64() != Some(self.last) {
                forget(message);
                continue;
            }
            // The words of an error can hold what was sent, so only its number is passed on.
            return match message["error"]["code"].as_i64() {
                Some(code) => Err(format!("The browser refused this request ({code})")),
                None => Ok(message["result"].take()),
            };
        }
    }

    /// The next message, which ends with a zero.
    fn next(&mut self, end: Instant) -> Answer<Vec<u8>> {
        let mut looked = 0;
        loop {
            if let Some(at) = self.heard[looked..].iter().position(|byte| *byte == 0) {
                let rest = self.heard.split_off(looked + at + 1);
                let mut one = std::mem::replace(&mut self.heard, rest);
                one.pop();
                return Ok(one);
            }
            looked = self.heard.len();
            let left = end.saturating_duration_since(Instant::now()).as_millis().min(60_000) as i32;
            let mut wait = libc::pollfd { fd: self.answers.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            if left == 0 || unsafe { libc::poll(&mut wait, 1, left) } < 1 {
                return Err(SILENT.into());
            }
            let mut room = vec![0; 1 << 16];
            let size = self.answers.read(&mut room).unwrap_or(0);
            if size == 0 {
                return Err(SILENT.into());
            }
            self.heard.extend_from_slice(&room[..size]);
            wipe(&mut room[..size]);
        }
    }

    /// Runs code in one part of the browser and waits for what it gives.
    pub fn run_in(&mut self, target: &str, code: &str, seconds: u64) -> Answer<Value> {
        let session = self.ask("Target.attachToTarget", json!({ "targetId": target, "flatten": true }))?;
        let session = session["sessionId"].as_str().unwrap_or_default().to_owned();
        let request = json!({ "expression": code, "awaitPromise": true, "returnByValue": true });
        let mut answer = self.ask_in(&session, "Runtime.evaluate", request, seconds)?;
        self.ask("Target.detachFromTarget", json!({ "sessionId": session }))?;
        if answer["exceptionDetails"].is_null() { Ok(answer["result"]["value"].take()) } else { Err("The browser could not complete this request".into()) }
    }

    /// Ends the browser and waits until it has written everything to the disk.
    pub fn end(mut self) -> Answer<()> {
        let _ = self.ask_in("", "Browser.close", json!({}), 10);
        if self.wait(20) { Ok(()) } else { Err("The browser did not close".into()) }
    }

    fn wait(&mut self, seconds: u64) -> bool {
        let end = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < end {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        wipe(&mut self.heard);
        if matches!(self.child.try_wait(), Ok(None)) {
            // It is asked first, so that it can write its files to the end.
            unsafe { libc::kill(self.child.id() as i32, libc::SIGTERM) };
            if !self.wait(10) {
                let _ = self.child.kill();
            }
        }
        let _ = self.child.wait();
    }
}

/// Clears every text in a value before its memory is given back.
pub fn forget(value: Value) {
    match value {
        Value::String(text) => wipe(&mut text.into_bytes()),
        Value::Array(all) => all.into_iter().for_each(forget),
        Value::Object(all) => all.into_iter().for_each(|(_, value)| forget(value)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Speaks as a browser does: a message that nobody asked for, then the answers.
    const BROWSER: &str = r#"
        printf '{"method":"Target.targetCreated"}\0' >&4
        n=0
        while IFS= read -r -d '' line <&3; do
          n=$((n+1))
          case "$line" in
            *Browser.close*) printf '{"id":%s,"result":{}}\0' $n >&4; exit 0 ;;
            *refuse*) printf '{"id":%s,"error":{"code":-32602,"message":"secret-value"}}\0' $n >&4 ;;
            *silent*) exit 1 ;;
            *) printf '{"id":%s,"result":{"n":%s}}\0' $n $n >&4 ;;
          esac
        done"#;

    #[test]
    fn a_browser_answers_through_the_pipe() {
        let mut pipe = Pipe::start("bash", &["-c", BROWSER]).unwrap();
        assert_eq!(pipe.ask("x", json!({})).unwrap()["n"], 2);
        let reason = pipe.ask("refuse", json!({})).unwrap_err();
        assert!(reason.contains("-32602") && !reason.contains("secret"));
        assert_eq!(pipe.ask("x", json!({})).unwrap()["n"], 4);
        pipe.end().unwrap();
    }

    #[test]
    fn a_browser_that_does_not_speak_is_noticed() {
        assert_eq!(Pipe::start("true", &[]).err().unwrap(), SILENT);
        let mut pipe = Pipe::start("bash", &["-c", BROWSER]).unwrap();
        assert_eq!(pipe.ask("silent", json!({})).unwrap_err(), SILENT);
        let mut bytes = b"abc".to_vec();
        wipe(&mut bytes);
        assert_eq!(bytes, [0, 0, 0]);
    }
}
