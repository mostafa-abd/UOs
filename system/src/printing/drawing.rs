//! A page becomes a PDF in a browser without a window. The browser is asked over two pipes that
//! nobody else has. Its own switch for this, `--print-to-pdf`, never comes to an end in Brave.

use crate::run::Answer;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(90);

struct Browser {
    child: Child,
    pipe: ChildStdin,
    heard: Receiver<Value>,
    count: u64,
    /// The pages that are there with everything in them.
    loaded: Vec<String>,
    end: Instant,
}

impl Browser {
    fn new(program: &str, data: &Path, more: &[&str]) -> Answer<Self> {
        let mut command = Command::new(program);
        command
            .args(["--headless=new", "--remote-debugging-pipe", "--no-first-run", "--no-default-browser-check", "--disable-gpu", "--disable-breakpad"])
            .args(["--disable-extensions", "--disable-sync", "--disable-background-networking", "--disable-component-update", "--host-resolver-rules=MAP * ~NOTFOUND"])
            .arg(format!("--user-data-dir={}", data.display()))
            .args(more)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // It listens at 3 and answers at 4. What it writes by itself must not get in between.
        unsafe {
            command.pre_exec(|| {
                for (from, to) in [(0, 3), (1, 4), (2, 1)] {
                    if libc::dup2(from, to) < 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(|error| format!("The browser did not start: {error}"))?;
        let (pipe, answers) = (child.stdin.take().ok_or("The browser has no pipe")?, child.stdout.take().ok_or("The browser has no pipe")?);
        let (tell, heard) = channel();
        std::thread::spawn(move || {
            let (mut answers, mut word) = (BufReader::new(answers), Vec::new());
            while answers.read_until(0, &mut word).is_ok_and(|length| length > 0) {
                let value = serde_json::from_slice(word.strip_suffix(&[0]).unwrap_or(&word)).unwrap_or_default();
                word.clear();
                if tell.send(value).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, pipe, heard, count: 0, loaded: Vec::new(), end: Instant::now() + LONGEST })
    }

    fn hear(&mut self) -> Answer<Value> {
        let word = self.heard.recv_timeout(self.end.saturating_duration_since(Instant::now())).map_err(|_| "The browser does not answer")?;
        if word["method"] == "Page.lifecycleEvent" && word["params"]["name"] == "load" {
            self.loaded.push(word["params"]["loaderId"].as_str().unwrap_or_default().to_owned());
        }
        Ok(word)
    }

    fn say(&mut self, session: &str, method: &str, params: Value) -> Answer<()> {
        self.count += 1;
        let mut word = json!({ "id": self.count, "method": method, "params": params });
        if !session.is_empty() {
            word["sessionId"] = session.into();
        }
        let mut bytes = word.to_string().into_bytes();
        bytes.push(0);
        self.pipe.write_all(&bytes).map_err(|_| "The browser ended".into())
    }

    fn ask(&mut self, session: &str, method: &str, params: Value) -> Answer<Value> {
        self.say(session, method, params)?;
        let id = self.count;
        loop {
            let mut word = self.hear()?;
            if word["id"] == id {
                return match word["error"]["message"].as_str() {
                    Some(reason) => Err(reason.to_owned()),
                    None => Ok(word["result"].take()),
                };
            }
        }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.say("", "Browser.close", json!({}));
        let end = Instant::now() + Duration::from_secs(3);
        while Instant::now() < end {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The PDF of the page at `address`. Scripts in it do not run. `data` is a folder only for this.
pub fn draw(program: &str, address: &str, data: &Path, more: &[&str]) -> Answer<Vec<u8>> {
    let mut browser = Browser::new(program, data, more)?;
    let word = |value: &Value| value.as_str().map(str::to_owned).ok_or_else(|| "The browser gave a strange answer".to_owned());
    let target = word(&browser.ask("", "Target.createTarget", json!({ "url": "about:blank" }))?["targetId"])?;
    let session = word(&browser.ask("", "Target.attachToTarget", json!({ "targetId": target, "flatten": true }))?["sessionId"])?;
    browser.ask(&session, "Emulation.setScriptExecutionDisabled", json!({ "value": true }))?;
    browser.ask(&session, "Page.enable", json!({}))?;
    browser.ask(&session, "Page.setLifecycleEventsEnabled", json!({ "enabled": true }))?;
    let page = browser.ask(&session, "Page.navigate", json!({ "url": address }))?;
    if let Some(reason) = page["errorText"].as_str().filter(|reason| !reason.is_empty()) {
        return Err(reason.to_owned());
    }
    let page = word(&page["loaderId"])?;
    while !browser.loaded.contains(&page) {
        browser.hear()?;
    }
    let made = browser.ask(&session, "Page.printToPDF", json!({ "preferCSSPageSize": true, "printBackground": true }))?;
    from_base64(made["data"].as_str().unwrap_or_default()).filter(|bytes| bytes.starts_with(b"%PDF-")).ok_or_else(|| "The browser gave no PDF".into())
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0_u32, 0);
    for letter in text.trim_end_matches('=').bytes() {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_written_as_letters_comes_back() {
        for bytes in [&b""[..], b"a", b"ab", b"abc", &[0, 255, 254, 253, 7]] {
            assert_eq!(from_base64(&crate::files::base64(bytes)).as_deref(), Some(bytes));
        }
        assert_eq!(from_base64("ab c"), None);
    }

    #[test]
    fn a_browser_that_is_not_there_or_ends_at_once_is_an_error() {
        let data = std::env::temp_dir();
        assert!(draw("/nowhere/brave", "about:blank", &data, &[]).is_err());
        assert!(draw("/bin/true", "about:blank", &data, &[]).is_err());
    }

    /// Only where a browser of this family is installed, as on the computers that test this.
    #[test]
    fn a_real_browser_draws_a_page() {
        let Some(program) = ["/opt/brave.com/brave/brave", "/usr/bin/google-chrome", "/usr/bin/chromium"].into_iter().find(|path| Path::new(path).exists()) else {
            return eprintln!("There is no browser here");
        };
        let place = std::env::temp_dir().join(format!("uos-drawing-{}", std::process::id()));
        std::fs::create_dir_all(&place).unwrap();
        let page = place.join("page.html");
        std::fs::write(&page, "<title>Milk</title><style>@page{size:A5}</style><h1>Bread</h1><script>document.title='No'</script>").unwrap();
        let is_root = unsafe { libc::geteuid() } == 0;
        let made = draw(program, &format!("file://{}", page.display()), &place.join("data"), if is_root { &["--no-sandbox"] } else { &[] });
        let _ = std::fs::remove_dir_all(&place);
        let text = String::from_utf8_lossy(&made.unwrap()).into_owned();
        assert!(text.contains("(Milk)") && !text.contains("(No)"));
        assert!(text.contains("/MediaBox [0 0 419") || text.contains("/MediaBox [0 0 420"), "It has the paper of the page");
    }
}
