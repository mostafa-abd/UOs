//! The code editors of the uos Store, RSCode and our changed build of it: their first settings, the
//! files they open, and the way to the tools for programmers. See docs/code-editor.md.

use crate::files::home;
use crate::run::run;
use crate::traces::{flatpaks, replace};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// The apps, and where each keeps settings and extensions: not where Flatpak has the data of apps.
/// Our build has our settings inside.
const EDITORS: [(&str, &str); 2] = [(RSCODE, ".rscode"), (UCODE, ".ucode")];
const RSCODE: &str = "io.github.rokartur.rscode";
const UCODE: &str = "io.github.mostafa_abd.ucode";
/// Our build had another name at first.
const FIRST_NAME: (&str, &str) = ("io.github.mostafa_abd.UniversalCode", ".universal-code");
const SETTINGS: &str = include_str!("../../apps/code/settings.json");
/// Flathub has compilers as parts with this name. An app sees them, but does not look there.
const TOOLS: &str = "org.freedesktop.Sdk.Extension.";
const OWN_PATH: &str = "/app/bin:/usr/bin";
/// They only say themselves that they open folders.
const KINDS: [&str; 23] = [
    "text/plain", "text/markdown", "text/html", "text/css", "text/javascript", "text/x-python", "text/x-python3",
    "text/x-csrc", "text/x-chdr", "text/x-c++src", "text/x-c++hdr", "text/rust", "text/x-go", "text/x-java",
    "application/json", "application/xml", "application/yaml", "application/toml", "application/sql",
    "application/x-shellscript", "application/x-php", "application/x-ruby", "application/typescript",
];

pub fn own_data(id: &str) -> Option<PathBuf> {
    EDITORS.iter().find(|(app, _)| *app == id).map(|(_, folder)| home().join(folder))
}

/// Writes a file of ours when there is none. Later it belongs to the user.
fn place(file: &Path, text: &str) -> io::Result<()> {
    if file.symlink_metadata().is_ok() {
        return Ok(());
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    replace(file, text)
}

/// Adds the editor to "Open With", behind all other apps. Nothing changes when the list knows it
/// already, also when the user took it out.
fn with_kinds(list: &str, app: &str) -> Option<String> {
    let entry = format!("{app}.desktop");
    if list.contains(&entry) {
        return None;
    }
    let mut missing = KINDS.to_vec();
    let (mut lines, mut is_added, mut end) = (Vec::new(), false, None);
    for line in list.lines() {
        if line.starts_with('[') {
            is_added = line.trim() == "[Added Associations]";
        }
        let kind = line.split_once('=').map(|(kind, _)| kind.trim()).filter(|_| is_added);
        match kind.and_then(|kind| missing.iter().position(|one| *one == kind)) {
            Some(at) => {
                missing.remove(at);
                let line = line.trim_end();
                lines.push(format!("{line}{}{entry};", if line.ends_with([';', '=']) { "" } else { ";" }));
            }
            None => lines.push(line.to_owned()),
        }
        if is_added && !line.trim().is_empty() {
            end = Some(lines.len());
        }
    }
    let end = end.unwrap_or_else(|| {
        if lines.last().is_some_and(|line| !line.is_empty()) {
            lines.push(String::new());
        }
        lines.push("[Added Associations]".into());
        lines.len()
    });
    lines.splice(end..end, missing.iter().map(|kind| format!("{kind}={entry};")));
    Some(lines.join("\n") + "\n")
}

fn open_with(file: &Path, app: &str) -> io::Result<()> {
    let old = fs::read_to_string(file).or_else(|error| match error.kind() {
        io::ErrorKind::NotFound => Ok(String::new()),
        _ => Err(error),
    })?;
    match with_kinds(&old, app) {
        Some(new) => {
            file.parent().map_or(Ok(()), fs::create_dir_all)?;
            replace(file, &new)
        }
        None => Ok(()),
    }
}

/// Where the app finds programs, with the tools that are installed: "rust-stable", "node24".
fn path_with(runtimes: &Path) -> String {
    let entries = fs::read_dir(runtimes).into_iter().flatten().flatten();
    let mut tools: Vec<String> = entries
        .filter_map(|entry| entry.file_name().to_str()?.strip_prefix(TOOLS).map(str::to_owned))
        .filter(|name| name.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"-_".contains(&letter)))
        .collect();
    tools.sort();
    let tools = tools.iter().map(|name| format!(":/usr/lib/sdk/{name}/bin"));
    std::iter::once(OWN_PATH.to_owned()).chain(tools).collect()
}

/// Whether the rights of the app need this path. One that the user wrote stays.
fn needs(rights: &str, path: &str) -> bool {
    let Some(old) = rights.lines().find_map(|line| line.strip_prefix("PATH=")) else { return path != OWN_PATH };
    let is_ours = |tools: &str| tools.split(':').all(|one| one.is_empty() || one.starts_with("/usr/lib/sdk/"));
    old != path && old.strip_prefix(OWN_PATH).is_some_and(is_ours)
}

/// Settings and extensions of our build from when it had another name. What is in the new place stays.
fn move_along(home: &Path) -> io::Result<()> {
    let data = home.join(".var/app");
    for (old, new) in [(home.join(FIRST_NAME.1), home.join(".ucode")), (data.join(FIRST_NAME.0), data.join(UCODE))] {
        if old.symlink_metadata().is_ok_and(|about| about.is_dir()) && new.symlink_metadata().is_err() {
            fs::rename(old, new)?;
        }
    }
    Ok(())
}

/// Does little when all is there.
fn prepare_one(app: &str, folder: &str) {
    let (home, flatpaks) = (home(), flatpaks());
    if app == RSCODE {
        if let Err(error) = place(&home.join(folder).join("User/settings.json"), SETTINGS) {
            eprintln!("The code editor has no first settings: {error}");
        }
    }
    if app == UCODE {
        if let Err(error) = move_along(&home) {
            eprintln!("The settings of the code editor are still in their old folder: {error}");
        }
    }
    if let Err(error) = open_with(&home.join(".config/mimeapps.list"), app) {
        eprintln!("The code editor is not in \"Open With\": {error}");
    }
    let path = path_with(&flatpaks.join("runtime"));
    let rights = fs::read_to_string(flatpaks.join("overrides").join(app)).unwrap_or_default();
    if needs(&rights, &path) {
        if let Err(reason) = run("flatpak", &["override", "--user", &format!("--env=PATH={path}"), app], 30) {
            eprintln!("The code editor does not see all tools: {reason}");
        }
    }
}

/// Does nothing for apps that are not installed or not code editors.
pub fn prepare(id: &str) {
    if let Some((app, folder)) = EDITORS.iter().find(|(app, _)| *app == id) {
        if flatpaks().join("app").join(app).exists() {
            prepare_one(app, folder);
        }
    }
}

pub fn prepare_all() {
    EDITORS.iter().for_each(|(app, _)| prepare(app));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("uos-code-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn settings_of_the_user_stay() {
        let folder = folder("settings");
        let file = folder.join("User/settings.json");
        let read = || fs::read_to_string(&file).unwrap();
        place(&file, SETTINGS).unwrap();
        assert_eq!(read(), SETTINGS);
        fs::write(&file, "{}").unwrap();
        place(&file, SETTINGS).unwrap();
        assert_eq!(read(), "{}");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn settings_move_to_the_new_name() {
        let home = folder("name");
        let (old, new) = (home.join(".universal-code"), home.join(".ucode"));
        fs::create_dir_all(old.join("User")).unwrap();
        fs::write(old.join("User/settings.json"), "{}").unwrap();
        move_along(&home).unwrap();
        assert!(!old.exists() && new.join("User/settings.json").exists());
        // Later there can be both, and nobody's settings are written over.
        fs::create_dir_all(&old).unwrap();
        move_along(&home).unwrap();
        assert!(old.exists() && new.join("User/settings.json").exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn our_settings_can_be_read() {
        let settings: serde_json::Value = serde_json::from_str(SETTINGS).unwrap();
        // Without this one the window has other buttons than all others.
        assert_eq!(settings["window.titleBarStyle"], "native");
        assert_eq!(settings["telemetry.telemetryLevel"], "off");
    }

    #[test]
    fn comes_last_in_open_with() {
        let entry = format!("{RSCODE}.desktop;");
        let new = with_kinds("", RSCODE).unwrap();
        assert!(new.starts_with(&format!("[Added Associations]\ntext/plain={entry}\n")));
        assert_eq!(new.lines().count(), KINDS.len() + 1);
        assert_eq!(with_kinds(&new, RSCODE), None);
        let both = with_kinds(&new, EDITORS[1].0).unwrap();
        assert!(both.contains(&format!("\ntext/css={entry}{}.desktop;\n", EDITORS[1].0)));

        let old = "[Default Applications]\ntext/plain=a.desktop\n\n[Added Associations]\ntext/plain=a.desktop;b.desktop;\ntext/css=c.desktop\nimage/png=d.desktop;\n\n[Other]\ntext/html=e.desktop\n";
        let new = with_kinds(old, RSCODE).unwrap();
        let start = format!("[Default Applications]\ntext/plain=a.desktop\n\n[Added Associations]\ntext/plain=a.desktop;b.desktop;{entry}\ntext/css=c.desktop;{entry}\nimage/png=d.desktop;\ntext/markdown={entry}\n");
        assert!(new.starts_with(&start), "{new}");
        assert!(new.ends_with("\n\n[Other]\ntext/html=e.desktop\n"), "{new}");

        let gone = format!("[Removed Associations]\ntext/plain={entry}\n");
        assert_eq!(with_kinds(&gone, RSCODE), None);
    }

    #[test]
    fn finds_the_tools_that_are_installed() {
        let folder = folder("tools");
        assert_eq!(path_with(&folder), OWN_PATH);
        for name in ["rust-stable", "node24", "node24.Locale"] {
            fs::create_dir_all(folder.join(format!("{TOOLS}{name}"))).unwrap();
        }
        fs::create_dir_all(folder.join("org.gnome.Sdk")).unwrap();
        assert_eq!(path_with(&folder), "/app/bin:/usr/bin:/usr/lib/sdk/node24/bin:/usr/lib/sdk/rust-stable/bin");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_path_of_the_user_stays() {
        let (none, some) = (OWN_PATH, "/app/bin:/usr/bin:/usr/lib/sdk/node24/bin");
        let set = |path: &str| format!("[Context]\nfilesystems=home\n\n[Environment]\nPATH={path}\n");
        assert!(!needs("", none));
        assert!(needs("", some));
        assert!(!needs(&set(some), some));
        assert!(needs(&set(some), none));
        assert!(!needs(&set("/app/bin:/usr/bin:/home/one/bin"), some));
        assert!(!needs(&set("/opt/bin"), some));
    }
}
