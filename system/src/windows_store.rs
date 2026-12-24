//! Windows programs from the lists of winget and of the Microsoft Store. A helper written in Python
//! (libexec/universal-os/windows-catalogue) reads the lists and loads an installer. It hands one
//! over only when its checksum is the one in the list, and then it runs in a space of its own.

use crate::apps::Work;
use crate::files::home;
use crate::run::{run, Answer};
use crate::wine::{self, Loaded};
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const HELPER: &str = "/usr/libexec/universal-os/windows-catalogue";

/// "Notepad++.Notepad++" in the list of winget, or "XPDM1ZW6815MQM" in the Microsoft Store.
fn good_id(id: &str) -> Answer<&str> {
    let good = |part: &str| !part.is_empty() && part.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"+-_".contains(&letter));
    let is_store = (12..=16).contains(&id.len()) && id.starts_with("XP") && id.bytes().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit());
    let is_listed = id.contains('.') && id.len() <= 128 && id.split('.').all(good) && id.as_bytes()[0].is_ascii_alphanumeric();
    if is_store || is_listed { Ok(id) } else { Err("This is not the name of a program".into()) }
}

fn ask(args: &[&str], seconds: u64) -> Answer<Value> {
    let text = run(HELPER, args, seconds)?;
    serde_json::from_str(&text).map_err(|_| "The list of programs could not be read".into())
}

/// Programs with this name: [{ id, name, version }].
pub fn search(words: &str) -> Answer<Value> {
    // Never an option, because the helper has none, but it must not be endless.
    ask(&["search", &words.chars().take(80).collect::<String>()], 90)
}

/// Everything about one program, and which installer would be used.
pub fn show(id: &str) -> Answer<Value> {
    ask(&["show", good_id(id)?], 90)
}

/// The newest version of each of these programs.
pub fn versions(ids: &Value) -> Answer<Value> {
    let ids = ids.as_array().into_iter().flatten().filter_map(Value::as_str).filter(|id| good_id(id).is_ok()).take(200);
    let args: Vec<&str> = std::iter::once("versions").chain(ids).collect();
    if args.len() == 1 { Ok(json!({})) } else { ask(&args, 90) }
}

/// Runs the helper, passes on how far it is, and answers with its last line.
fn load(id: &str, folder: &Path, mut on_progress: impl FnMut(&Value)) -> Answer<Value> {
    let mut child = Command::new(HELPER)
        .args(["get", id])
        .arg(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("The list of programs did not start: {error}"))?;
    let mut last = Value::Null;
    if let Some(output) = child.stdout.take() {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            last = serde_json::from_str(&line).unwrap_or_default();
            on_progress(&last["percent"]);
        }
    }
    let mut reason = String::new();
    let _ = child.stderr.take().map(|errors| errors.take(4000).read_to_string(&mut reason));
    if child.wait().is_ok_and(|status| status.success()) && last["file"].is_string() {
        return Ok(last);
    }
    let reason = reason.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("The program could not be loaded");
    Err(reason.trim().into())
}

fn read(loaded: &Value, folder: &Path) -> Option<Loaded> {
    let text = |key: &str| loaded[key].as_str().map(str::to_owned);
    let file = PathBuf::from(text("file")?).canonicalize().ok()?;
    if !file.is_file() || !file.starts_with(folder.canonicalize().ok()?) {
        return None;
    }
    Some(Loaded {
        file,
        name: text("name")?,
        args: text("args")?,
        is_portable: loaded["type"] == "portable",
        whole: loaded["whole"] == true,
        from: json!({ "id": loaded["id"], "version": loaded["version"] }),
    })
}

/// Loads a program and installs it without questions. With `into`, the id of an installed
/// program, it takes the place of the older version in that space.
pub fn get(id: &str, into: &str, mut tell: impl FnMut(Value)) -> Answer<Value> {
    let id = good_id(id)?;
    let _work = Work::begin(&format!("get-{id}"))?;
    let folder = home().join(".cache/universal-os/windows").join(id);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let done = load(id, &folder, |percent| {
        if percent.is_number() {
            tell(json!({ "id": id, "percent": percent }));
        }
    });
    let done = done.and_then(|loaded| {
        let program = read(&loaded, &folder).ok_or("The program could not be loaded")?;
        wine::install_loaded(&program, into)
    });
    let _ = fs::remove_dir_all(&folder);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The next two are for scripts/test-apps, which runs them on a test computer with a network,
    /// Flatpak and a display. UOS_PROGRAM is "wine", the id in a list, or the installed program.
    fn program() -> String {
        std::env::var("UOS_PROGRAM").expect("UOS_PROGRAM names the program")
    }

    #[test]
    #[ignore = "installs a program"]
    fn really_gets() {
        let id = program();
        let answer = if id == "wine" { wine::setup(|_| {}) } else { get(&id, "", |_| {}) };
        let answer = answer.map_or_else(|error| json!({ "error": error }), |answer| json!({ "answer": answer }));
        println!("\nANSWER {answer}");
    }

    #[test]
    #[ignore = "starts a program"]
    fn really_starts() {
        println!("\nANSWER {:?}", wine::launch(&program()));
    }

    #[test]
    fn ids_are_checked() {
        for id in ["Notepad++.Notepad++", "7zip.7zip", "XPDM1ZW6815MQM", "Microsoft.VCRedist.2015+.x64"] {
            assert!(good_id(id).is_ok(), "{id}");
        }
        for id in ["", "--help", "-a.b", "vlc", "a..b", "../a.b", "a.b/c", "a.b c", "9NKSQGP7F2NH", ".a.b"] {
            assert!(good_id(id).is_err(), "{id}");
        }
    }

    #[test]
    fn only_files_in_the_folder_are_run() {
        let folder = std::env::temp_dir().join(format!("uos-get-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.exe"), "MZ").unwrap();
        let answer = |file: &str| json!({ "id": "a.b", "version": "1", "name": "A", "args": "/S", "type": "nullsoft", "whole": false, "file": file });
        let good = read(&answer(folder.join("a.exe").to_str().unwrap()), &folder).unwrap();
        assert!(!good.is_portable && good.args == "/S" && good.from == json!({ "id": "a.b", "version": "1" }));
        assert!(read(&answer("/etc/passwd"), &folder).is_none());
        assert!(read(&answer(folder.join("b.exe").to_str().unwrap()), &folder).is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
