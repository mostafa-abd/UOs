//! Copies the icons of apps out of the data of Android to where the desktop can read them. They
//! come from apps, so only small PNG files with the name of a package are taken.

use crate::android_facts::{good_package, ICONS};
use crate::folder::Folder;
use crate::run::Answer;
use crate::session::DATA;
use std::collections::HashSet;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::sync::Mutex;

const LARGEST: u64 = 2_000_000;
const MOST: usize = 2000;

fn read(folder: &Folder, name: &str) -> Option<Vec<u8>> {
    let mut icon = Vec::new();
    folder.file(name)?.take(LARGEST + 1).read_to_end(&mut icon).ok()?;
    (icon.len() as u64 <= LARGEST && icon.starts_with(b"\x89PNG\r\n\x1a\n")).then_some(icon)
}

/// Makes the second folder like the first one.
fn copy_to(data: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    let folder = Folder::open(data, "icons");
    let names = folder.iter().filter_map(|folder| fs::read_dir(folder.path("")).ok()).flatten().flatten();
    let names = names.filter_map(|entry| entry.file_name().into_string().ok());
    let mut kept = HashSet::new();
    for name in names.filter(|name| name.strip_suffix(".png").is_some_and(good_package)).take(MOST) {
        let Some(icon) = folder.as_ref().and_then(|folder| read(folder, &name)) else { continue };
        if fs::read(to.join(&name)).ok().as_ref() != Some(&icon) {
            let new = to.join("new");
            fs::write(&new, icon)?;
            fs::rename(new, to.join(&name))?;
        }
        kept.insert(name);
    }
    for entry in fs::read_dir(to)?.flatten() {
        if !entry.file_name().to_str().is_some_and(|name| kept.contains(name)) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

pub fn copy() -> Answer<()> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();
    copy_to(Path::new(DATA), Path::new(ICONS)).map_err(|error| format!("The icons of the apps were not copied: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn only_icons_leave_the_data_of_android() {
        const ICON: &[u8] = b"\x89PNG\r\n\x1a\n and more";
        let base = std::env::temp_dir().join(format!("universal-os-icons-{}", std::process::id()));
        let (data, to) = (base.join("data"), base.join("to"));
        let names = || {
            let mut names: Vec<_> = fs::read_dir(&to).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        };
        fs::create_dir_all(data.join("icons")).unwrap();
        for name in ["org.a.png", "org.b.png", "odd name.png", "org.c.txt"] {
            fs::write(data.join("icons").join(name), ICON).unwrap();
        }
        fs::write(data.join("icons/org.text.png"), "no picture").unwrap();
        fs::write(data.join("icons/org.large.png"), [ICON, &[0; LARGEST as usize]].concat()).unwrap();
        fs::write(base.join("secret"), ICON).unwrap();
        symlink(base.join("secret"), data.join("icons/org.link.png")).unwrap();
        fs::create_dir(data.join("icons/org.folder.png")).unwrap();
        copy_to(&data, &to).unwrap();
        assert_eq!(names(), ["org.a.png", "org.b.png"]);

        fs::remove_file(data.join("icons/org.a.png")).unwrap();
        fs::write(data.join("icons/org.b.png"), [ICON, b"!"].concat()).unwrap();
        copy_to(&data, &to).unwrap();
        assert_eq!(names(), ["org.b.png"]);
        assert!(fs::read(to.join("org.b.png")).unwrap().ends_with(b"!"));

        // A link in the place of the whole folder leads nowhere either.
        fs::rename(data.join("icons"), base.join("away")).unwrap();
        symlink(base.join("away"), data.join("icons")).unwrap();
        copy_to(&data, &to).unwrap();
        assert!(names().is_empty());
        fs::remove_dir_all(base).unwrap();
    }
}
