//! Shows the page of the shell in Brave and talks to it through two pipes that only this
//! program holds. There is no port, so no other program and no web page can reach it.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

/// Black, so the screen does not flash between the start-up screen and the desktop.
const FIRST_PAGE: &str = "data:text/html,<title>Universal OS</title><body style=background:black>";
/// Where the links of a letter lead (see mail-page.js). Its frame may not open anything, so this
/// is how the shell hears of a click.
const LINK: &str = "about:srcdoc#uos-";
const HOST: &str = include_str!("host.js");

pub struct Browser {
    pipe: Mutex<File>,
    last: AtomicU64,
    session: Mutex<String>,
    page: String,
    /// The last command that has to be done before the page may open.
    prepared: AtomicU64,
    /// Who waits for the answer to a command.
    waiting: Mutex<HashMap<u64, Sender<Value>>>,
}

fn pipe() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut ends = [0; 2];
    if unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) })
}

/// What was saved comes last, because it can hold any text.
fn host_for(address: &str, saved: &Value) -> String {
    let saved = format!("JSON.parse({})", json!(saved.to_string()));
    HOST.replacen("PAGE", &json!(address).to_string(), 1).replacen("SAVED", &saved, 1)
}

impl Browser {
    pub fn start(page: String, program: OsString, args: Vec<OsString>) -> std::io::Result<(Self, Child, BufReader<File>)> {
        let (commands_out, commands_in) = pipe()?;
        let (answers_out, answers_in) = pipe()?;
        let (read, write) = (commands_out.as_raw_fd(), answers_in.as_raw_fd());
        let mut command = Command::new(program);
        command.args(args).arg("--remote-debugging-pipe").arg(format!("--app={FIRST_PAGE}"));
        // Brave expects its commands on 3 and writes its answers to 4.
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
        let browser = Browser {
            pipe: Mutex::new(File::from(commands_in)),
            last: AtomicU64::new(0),
            session: Mutex::new(String::new()),
            page,
            prepared: AtomicU64::new(0),
            waiting: Mutex::default(),
        };
        browser.send("Target.setDiscoverTargets", json!({ "discover": true }));
        Ok((browser, child, BufReader::new(File::from(answers_out))))
    }

    fn send(&self, method: &str, params: Value) -> u64 {
        let session = self.session.lock().unwrap().clone();
        self.send_to(&session, method, params)
    }

    fn send_to(&self, session: &str, method: &str, params: Value) -> u64 {
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let mut message = json!({ "id": id, "method": method, "params": params });
        if !session.is_empty() {
            message["sessionId"] = session.into();
        }
        let mut bytes = message.to_string().into_bytes();
        bytes.push(0);
        // A closed pipe means that the browser ended, and the main loop notices that by itself.
        let _ = self.pipe.lock().unwrap().write_all(&bytes);
        id
    }

    /// Asks the browser for something and waits for the answer. Not for the thread that listens.
    fn ask(&self, method: &str, params: Value) -> Result<Value, String> {
        let (tell, heard) = channel();
        let id = {
            // Held until the number is known, because the answer can be faster.
            let mut waiting = self.waiting.lock().unwrap();
            let id = self.send(method, params);
            waiting.insert(id, tell);
            id
        };
        let answer = heard.recv_timeout(Duration::from_secs(5));
        self.waiting.lock().unwrap().remove(&id);
        match answer {
            Ok(mut answer) if answer["error"].is_null() => Ok(answer["result"].take()),
            Ok(answer) => Err(answer["error"]["message"].as_str().unwrap_or("The page did not answer").to_owned()),
            Err(_) => Err("The page did not answer".into()),
        }
    }

    /// How the browser calls a thing of the page.
    fn object(&self, expression: &str) -> Result<Value, String> {
        let mut found = self.ask("Runtime.evaluate", json!({ "expression": expression, "silent": true, "objectGroup": "files" }))?;
        let object = found["result"]["objectId"].take();
        if object.is_string() { Ok(object) } else { Err("The page does not have this".into()) }
    }

    /// Puts files into a field of the page, as if the user had chosen them there.
    pub fn choose(&self, field: &str, files: &[String]) -> Result<(), String> {
        let object = self.object(&format!("document.getElementById({})", json!(field)))?;
        self.ask("DOM.setFileInputFiles", json!({ "files": files, "objectId": object }))?;
        self.send("Runtime.releaseObjectGroup", json!({ "objectGroup": "files" }));
        Ok(())
    }

    /// Where a file is that the page got, or nothing when it is not on a disk.
    pub fn path_of(&self, expression: &str) -> Option<String> {
        let object = self.object(expression).ok()?;
        let found = self.ask("DOM.getFileInfo", json!({ "objectId": object })).ok()?;
        found["path"].as_str().filter(|path| path.starts_with('/')).map(str::to_owned)
    }

    fn receive(&self, kind: &str, key: Value, value: &Value) {
        if self.session.lock().unwrap().is_empty() {
            return; // There is no page yet that could listen.
        }
        let code = format!("uosReceive({},{key},{value})", json!(kind));
        self.send("Runtime.evaluate", json!({ "expression": code, "silent": true }));
    }

    pub fn answer(&self, id: u64, result: Result<Value, String>) {
        match result {
            Ok(value) => self.receive("answer", id.into(), &value),
            Err(reason) => self.receive("error", id.into(), &reason.into()),
        }
    }

    pub fn event(&self, name: &str, value: &Value) {
        self.receive("event", name.into(), value);
    }

    /// Pastes into the text field that has the focus, as if the user had pressed a key for it. It is
    /// no key of a shortcut. With one, the page would ask to paste again and again.
    pub fn paste(&self) {
        let key = |kind| json!({ "type": kind, "commands": ["Paste"], "key": "Paste", "code": "Paste" });
        self.send("Input.dispatchKeyEvent", key("rawKeyDown"));
        self.send("Input.dispatchKeyEvent", key("keyUp"));
    }

    /// Lets the page use the camera and the microphone. An app of the shell asks for them when it
    /// opens and gives them back when it closes. In between, the page cannot use them at all.
    pub fn allow(&self, camera: bool, microphone: bool) {
        let wanted: Vec<&str> = [(camera, "videoCapture"), (microphone, "audioCapture")].into_iter().filter(|(wanted, _)| *wanted).map(|(_, name)| name).collect();
        if wanted.is_empty() {
            self.send_to("", "Browser.resetPermissions", json!({}));
        } else {
            self.send_to("", "Browser.grantPermissions", json!({ "permissions": wanted }));
        }
    }

    /// Reads messages until the browser ends. Calls of the page go to `on_call`.
    pub fn listen(&self, mut answers: BufReader<File>, mut on_call: impl FnMut(u64, String, Vec<Value>)) {
        let mut bytes = Vec::new();
        loop {
            bytes.clear();
            match answers.read_until(0, &mut bytes) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            bytes.pop();
            let Ok(message) = serde_json::from_slice::<Value>(&bytes) else { continue };
            if let Some(asker) = message["id"].as_u64().and_then(|id| self.waiting.lock().unwrap().remove(&id)) {
                let _ = asker.send(message);
                continue;
            }
            let params = &message["params"];
            // Frames have sessions of their own. They can report a click and nothing else.
            let ours = message["sessionId"].as_str().is_none_or(|session| session == *self.session.lock().unwrap());
            match message["method"].as_str() {
                Some("Page.navigatedWithinDocument") => {
                    let link = params["url"].as_str().and_then(|url| url.strip_prefix(LINK)?.parse::<u32>().ok());
                    if let Some(link) = link {
                        self.event("link", &link.into());
                    }
                }
                Some("Page.frameNavigated" | "Runtime.bindingCalled") if !ours => {}
                Some("Target.targetCreated" | "Target.targetInfoChanged") => self.found(&params["targetInfo"]),
                Some("Target.attachedToTarget") if params["targetInfo"]["type"] == "iframe" => {
                    self.send_to(params["sessionId"].as_str().unwrap_or_default(), "Page.enable", json!({}));
                }
                Some("Target.attachedToTarget") => self.attached(params),
                Some("Runtime.bindingCalled") => {
                    let payload = params["payload"].as_str().unwrap_or_default();
                    if let Ok((id, name, args)) = serde_json::from_str(payload) {
                        on_call(id, name, args);
                    }
                }
                // The page never leaves for another one. If it does, the desktop starts again.
                Some("Page.frameNavigated") if params["frame"]["parentId"].is_null() => {
                    let url = params["frame"]["url"].as_str().unwrap_or_default();
                    if !url.starts_with(&self.page) && !url.starts_with("data:") {
                        eprintln!("The page of the shell tried to open another page.");
                        return;
                    }
                }
                // The page itself opens only now. Brave does not keep the order: on a slow
                // computer the page would be there before its host, and show samples.
                None if message["id"].as_u64() == Some(self.prepared.load(Ordering::Relaxed)) => {
                    if !message["error"].is_null() {
                        eprintln!("The page cannot be connected: {}", message["error"]);
                        return;
                    }
                    self.send("Page.navigate", json!({ "url": self.page }));
                }
                None if !message["error"].is_null() => eprintln!("Brave: {}", message["error"]),
                _ => {}
            }
        }
    }

    fn found(&self, target: &Value) {
        let ours = target["type"] == "page" && target["url"].as_str().is_some_and(|url| url.starts_with("data:"));
        if ours && target["attached"] == false && self.session.lock().unwrap().is_empty() {
            self.send("Target.attachToTarget", json!({ "targetId": target["targetId"], "flatten": true }));
        }
    }

    fn attached(&self, params: &Value) {
        {
            let mut session = self.session.lock().unwrap();
            if !session.is_empty() {
                return;
            }
            *session = params["sessionId"].as_str().unwrap_or_default().to_owned();
        }
        let address = self.page.split('?').next().unwrap_or_default();
        self.send("Page.enable", json!({}));
        self.send("Target.setAutoAttach", json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true }));
        // Without this, the page gets the binding too late and its calls are not reported.
        self.send("Runtime.enable", json!({}));
        self.send("Runtime.addBinding", json!({ "name": "uosSend" }));
        // No white while the page loads.
        let black = json!({ "color": { "r": 0, "g": 0, "b": 0, "a": 1 } });
        self.send("Emulation.setDefaultBackgroundColorOverride", black);
        let last = self.send(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": host_for(address, &crate::saved::read()) }),
        );
        self.prepared.store(last, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_gets_what_was_saved_as_it_is() {
        let saved = json!({ "notes": { "number": 1, "data": { "notes": ["PAGE SAVED \"</script>\" ملف"] } } });
        let script = host_for("file:///a.html", &saved);
        assert!(script.contains("startsWith(\"file:///a.html\")") && script.contains(&format!("let saved = JSON.parse({});", json!(saved.to_string()))));
    }
}
