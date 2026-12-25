//! What belongs to an app besides the app itself: its data, and the small notes that other parts
//! of the system keep about it. A removed app takes all of it along.

use crate::files::{home, why};
use crate::run::{run, words_of, Answer};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The room that a file or a folder takes on the disk. A file with several names counts once,
/// links are not followed, and other disks inside the folder are left out.
pub fn size(path: &Path) -> u64 {
    let Ok(about) = path.symlink_metadata() else { return 0 };
    let (disk, mut seen, mut all) = (about.dev(), HashSet::new(), about.blocks() * 512);
    let mut folders = if about.is_dir() { vec![path.to_owned()] } else { Vec::new() };
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else { continue };
            // Only a folder can be the door to another disk. In a system that runs without being
            // installed, the files in one folder come from more than one place.
            let is_counted = if about.is_dir() { about.dev() == disk } else { about.nlink() < 2 || seen.insert((about.dev(), about.ino())) };
            if !is_counted {
                continue;
            }
            all += about.blocks() * 512;
            if about.is_dir() {
                folders.push(entry.path());
            }
        }
    }
    all
}

pub fn flatpaks() -> PathBuf {
    home().join(".local/share/flatpak")
}

fn all_data() -> PathBuf {
    home().join(".var/app")
}

/// Everything that a Linux app saved for itself: documents without a place, settings, caches.
pub fn data(id: &str) -> PathBuf {
    all_data().join(id)
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter_map(|entry| entry.file_name().into_string().ok()).collect()
}

/* ---------- Parts that apps share ---------- */

/// "runtime=org.gnome.Platform/x86_64/49" in the description of an app.
fn runtime_in(metadata: &str) -> Option<String> {
    let main = metadata.split("\n[").next()?;
    let name = main.lines().find_map(|line| line.strip_prefix("runtime="))?.trim();
    let good = name.split('/').count() == 3 && !name.split('/').any(|part| part.is_empty() || part.starts_with('.'));
    good.then(|| name.to_owned())
}

/// Which runtime each app needs. An app can be there in more than one branch.
fn runtimes(flatpaks: &Path) -> HashMap<String, HashSet<String>> {
    let mut all: HashMap<String, HashSet<String>> = HashMap::new();
    for app in names(&flatpaks.join("app")) {
        let folder = flatpaks.join("app").join(&app);
        for arch in names(&folder) {
            for branch in names(&folder.join(&arch)) {
                let metadata = folder.join(&arch).join(branch).join("active/metadata");
                let runtime = fs::read_to_string(metadata).ok().and_then(|text| runtime_in(&text));
                all.entry(app.clone()).or_default().extend(runtime);
            }
        }
    }
    all
}

/// The folders of the runtimes that no other app needs, with their translations.
fn only_for(id: &str, flatpaks: &Path) -> Vec<PathBuf> {
    let mut all = runtimes(flatpaks);
    let own = all.remove(id).unwrap_or_default();
    let others: HashSet<String> = all.into_values().flatten().collect();
    let alone = own.into_iter().filter(|runtime| !others.contains(runtime));
    alone
        .flat_map(|runtime| {
            let (name, rest) = runtime.split_once('/').unwrap_or((&runtime, ""));
            [name.to_owned(), format!("{name}.Locale")].map(|name| flatpaks.join("runtime").join(name).join(rest))
        })
        .filter(|folder| folder.is_dir())
        .collect()
}

/// Bytes of the parts that leave together with an app.
pub fn parts(id: &str) -> u64 {
    only_for(id, &flatpaks()).iter().map(|folder| size(folder)).sum()
}

/// The folders in Flatpak's list of what it would remove: " 1.\t   \torg.gnome.Platform\t49\tr".
fn listed(list: &str, flatpaks: &Path) -> Vec<PathBuf> {
    let rows = list.lines().filter_map(|line| {
        let cells: Vec<&str> = line.split('\t').map(str::trim).collect();
        let is_row = cells.first()?.strip_suffix('.')?.bytes().all(|letter| letter.is_ascii_digit());
        let (name, branch) = (*cells.get(2)?, *cells.get(3)?);
        let is_name = |text: &str| !text.is_empty() && !text.starts_with('.') && !text.contains('/');
        (is_row && is_name(name) && is_name(branch)).then(|| (flatpaks.join("runtime").join(name), branch.to_owned()))
    });
    rows.flat_map(|(folder, branch)| names(&folder).into_iter().map(move |arch| folder.join(arch).join(&branch)))
        .filter(|folder| folder.is_dir())
        .collect()
}

/// Bytes of the parts that no app needs, such as those of an install that stopped halfway.
/// Without a terminal, Flatpak only shows what it would remove, answers "no" itself, and fails.
pub fn unused() -> u64 {
    let list = words_of("flatpak", &["uninstall", "--user", "--unused"], 60);
    listed(&list, &flatpaks()).iter().map(|folder| size(folder)).sum()
}

/* ---------- Notes about an app ---------- */

/// Takes entries such as "vlc.desktop" out of a list of default apps.
fn without(text: &str, entries: &[String]) -> String {
    let line = |line: &str| {
        let Some((kind, apps)) = line.split_once('=').filter(|_| !line.starts_with(['[', '#'])) else {
            return Some(line.to_owned());
        };
        if !apps.split(';').any(|app| entries.iter().any(|entry| entry == app.trim())) {
            return Some(line.to_owned());
        }
        let left: Vec<&str> = apps.split(';').filter(|app| !app.is_empty() && !entries.iter().any(|entry| entry == app.trim())).collect();
        (!left.is_empty()).then(|| format!("{kind}={};", left.join(";")))
    };
    let mut text: String = text.lines().filter_map(line).collect::<Vec<_>>().join("\n");
    text.push('\n');
    text
}

/// Replaces a file at once, so a crash leaves the old one or the new one.
pub fn replace(file: &Path, text: &str) -> std::io::Result<()> {
    let new = file.with_extension("universal-os-new");
    fs::write(&new, text)?;
    fs::File::open(&new)?.sync_all()?;
    if let Ok(about) = file.metadata() {
        fs::set_permissions(&new, about.permissions())?;
    }
    fs::rename(new, file)
}

/// Whether a start entry belongs to an app.
fn starts(text: &str, id: &str) -> bool {
    text.lines().any(|line| line.trim() == format!("X-Flatpak={id}"))
}

/// Forgets what was decided for an app: its rights, that it opens certain files, and that it
/// starts by itself. `entries` are the names of its menu entries.
pub fn forget(id: &str, entries: &[String]) {
    let _ = fs::remove_file(flatpaks().join("overrides").join(id));
    let _ = run("flatpak", &["permission-reset", id], 20);
    for file in [".config/mimeapps.list", ".local/share/applications/mimeapps.list"].map(|file| home().join(file)) {
        let Ok(text) = fs::read_to_string(&file) else { continue };
        let left = without(&text, entries);
        if left.trim() != text.trim() {
            let _ = replace(&file, &left);
        }
    }
    let folder = home().join(".config/autostart");
    for name in names(&folder) {
        let file = folder.join(&name);
        let known = entries.contains(&name) || name == format!("{id}.desktop");
        if known || fs::read_to_string(&file).is_ok_and(|text| starts(&text, id)) {
            let _ = fs::remove_file(file);
        }
    }
}

/// Deletes a folder that may be missing.
pub fn erase(folder: &Path) -> Answer<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(why(error)),
        _ => Ok(()),
    }
}

/* ---------- Data without an app ---------- */

fn is_there(id: &str) -> bool {
    [flatpaks(), PathBuf::from("/var/lib/flatpak")].iter().any(|place| place.join("app").join(id).exists())
}

/// Data of apps that are not installed any more, because the user kept it.
pub fn left_behind() -> Vec<(String, PathBuf)> {
    let is_folder = |path: &Path| path.symlink_metadata().is_ok_and(|about| about.is_dir());
    let all = names(&all_data()).into_iter().filter(|id| !is_there(id)).map(|id| (id.clone(), data(&id)));
    let mut all: Vec<_> = all.filter(|(_, folder)| is_folder(folder)).collect();
    all.sort();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("uos-traces-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn parts_without_an_app_are_read_from_the_list() {
        let flatpaks = std::env::temp_dir().join(format!("uos-unused-{}", std::process::id()));
        for part in ["org.a.Platform/x86_64/26.08", "org.a.Platform/x86_64/25.08", "org.a.Platform.GL.default/x86_64/26.08-extra"] {
            fs::create_dir_all(flatpaks.join("runtime").join(part)).unwrap();
        }
        let list = "\n\n 1.\t   \torg.a.Platform.GL.default\t26.08-extra\tr\n 2.\t   \torg.a.Platform\t26.08\tr\n 3.\t   \torg.a.Gone\t1\tr\n 4.\t   \t..\t26.08\tr\n\nProceed with these changes to the user installation? [Y/n]: n\n";
        let found: Vec<String> = listed(list, &flatpaks).iter().map(|folder| folder.strip_prefix(flatpaks.join("runtime")).unwrap().display().to_string()).collect();
        assert_eq!(found, ["org.a.Platform.GL.default/x86_64/26.08-extra", "org.a.Platform/x86_64/26.08"]);
        assert!(listed("Nothing unused to uninstall\n", &flatpaks).is_empty());
        fs::remove_dir_all(flatpaks).unwrap();
    }

    #[test]
    fn a_file_with_two_names_counts_once() {
        let folder = place("size");
        fs::write(folder.join("a"), vec![1; 100_000]).unwrap();
        let one = size(&folder);
        assert!(one >= 100_000, "{one}");
        fs::hard_link(folder.join("a"), folder.join("b")).unwrap();
        std::os::unix::fs::symlink("/usr", folder.join("usr")).unwrap();
        assert!(size(&folder) < one + 50_000);
        assert_eq!(size(&folder.join("missing")), 0);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_parts_that_no_other_app_needs_leave() {
        let folder = place("parts");
        let app = |id: &str, runtime: &str| {
            let active = folder.join("app").join(id).join("x86_64/stable/active");
            fs::create_dir_all(&active).unwrap();
            fs::write(active.join("metadata"), format!("[Application]\nname={id}\nruntime={runtime}\n\n[Context]\nruntime=no/no/no\n")).unwrap();
        };
        app("org.a.One", "org.gnome.Platform/x86_64/49");
        app("org.a.Two", "org.kde.Platform/x86_64/6.9");
        app("org.a.Three", "org.kde.Platform/x86_64/6.9");
        for runtime in ["org.gnome.Platform/x86_64/49", "org.gnome.Platform.Locale/x86_64/49", "org.kde.Platform/x86_64/6.9"] {
            fs::create_dir_all(folder.join("runtime").join(runtime)).unwrap();
        }
        let gnome = |name: &str| folder.join("runtime").join(name).join("x86_64/49");
        assert_eq!(only_for("org.a.One", &folder), [gnome("org.gnome.Platform"), gnome("org.gnome.Platform.Locale")]);
        assert!(only_for("org.a.Two", &folder).is_empty());
        assert!(only_for("org.a.Missing", &folder).is_empty());
        assert_eq!(runtime_in("[Application]\nruntime=../x/y"), None);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn default_apps_forget_a_removed_one_and_nothing_else() {
        let text = "[Default Applications]\nvideo/mp4=org.videolan.VLC.desktop\naudio/mp3=a.desktop;org.videolan.VLC.desktop;\nimage/png=org.videolan.VLC.Extra.desktop\n# note=org.videolan.VLC.desktop\n";
        let left = without(text, &["org.videolan.VLC.desktop".into()]);
        assert_eq!(
            left,
            "[Default Applications]\naudio/mp3=a.desktop;\nimage/png=org.videolan.VLC.Extra.desktop\n# note=org.videolan.VLC.desktop\n"
        );
        assert_eq!(without(text, &[]), text);
        assert!(starts("[Desktop Entry]\nX-Flatpak=org.a.B\n", "org.a.B"));
        assert!(!starts("[Desktop Entry]\nX-Flatpak=org.a.B.C\n", "org.a.B"));
    }
}
