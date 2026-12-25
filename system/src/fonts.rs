//! Fonts: what is there, how one looks before it is added, adding it, and taking it away again.
//! Only the fonts of the user are changed. They lie in ~/.local/share/fonts, where all apps look.

use crate::files::{base64, existing, good_name, home, names, throw_away, why};
use crate::run::{run, Answer};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const STORE: &str = ".local/share/fonts";
/// The largest fonts, with all letters of China, Japan and Korea, have about 20 MB.
const LARGEST: u64 = 40_000_000;
const PARTS: &str = "%{family[0]}\t%{style[0]}\t%{weight}\t%{slant}\t%{spacing}\t%{file}\n";

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let text = args.first().and_then(Value::as_str).unwrap_or_default();
    match name {
        "fonts.list" => Ok(families(&run("fc-list", &["--format", PARTS], 20)?, &store())),
        "fonts.look" => look(&existing(text)?),
        "fonts.read" => read(&existing(text)?).map(|bytes| base64(&bytes).into()),
        "fonts.own" => read(&own(text)?).map(|bytes| base64(&bytes).into()),
        "fonts.add" => add(&existing(text)?, &store()),
        "fonts.remove" => {
            own(text)?;
            let gone = throw_away(&format!("{STORE}/{text}"))?;
            refresh();
            Ok(gone)
        }
        _ => Err(format!("Unknown request: {name}")),
    }
}

fn store() -> PathBuf {
    home().join(STORE)
}

/// A font that the user added, by its place in the folder of fonts.
fn own(name: &str) -> Answer<PathBuf> {
    let path = Path::new(name);
    if name.is_empty() || path.components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err("This is not a font of yours".into());
    }
    let folder = store().canonicalize().map_err(why)?;
    let full = folder.join(path).canonicalize().map_err(why)?;
    if full.starts_with(&folder) && full.is_file() { Ok(full) } else { Err("This is not a font of yours".into()) }
}

/// The fonts by family: { family, mono, styles: [{ name, weight, slant, own }] }. `own` is only
/// there for a font that the user added.
fn families(list: &str, store: &Path) -> Value {
    let mut all: BTreeMap<(String, String), (bool, Vec<Value>)> = BTreeMap::new();
    for line in list.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        let [family, style, weight, slant, spacing, file] = parts[..] else { continue };
        // Names with a dot are parts of the system that nobody chooses.
        if family.is_empty() || family.starts_with('.') {
            continue;
        }
        let number = |text: &str| text.parse::<f64>().unwrap_or(0.0);
        let own = Path::new(file).strip_prefix(store).ok().and_then(Path::to_str);
        let entry = all.entry((family.to_lowercase(), family.to_owned())).or_default();
        entry.0 |= number(spacing) >= 100.0;
        let name = if style.is_empty() { "Regular" } else { style };
        if entry.1.iter().any(|other| other["name"] == name && other["own"].as_str() == own) {
            continue;
        }
        let mut found = json!({ "name": name, "weight": number(weight), "slant": number(slant) });
        if let Some(own) = own {
            found["own"] = own.into();
        }
        entry.1.push(found);
    }
    let families = all.into_iter().map(|((_, family), (mono, mut styles))| {
        styles.sort_by(|a, b| {
            let of = |style: &Value| (style["slant"].as_f64().unwrap_or(0.0) > 0.0, style["weight"].as_f64().unwrap_or(0.0));
            of(a).partial_cmp(&of(b)).unwrap_or(std::cmp::Ordering::Equal)
        });
        json!({ "family": family, "mono": mono, "styles": styles })
    });
    families.collect()
}

/// Whether a file says of itself that it is a font of the kinds that all apps can use.
fn is_font(start: &[u8]) -> bool {
    [b"\0\x01\0\0", b"OTTO", b"true", b"ttcf"].iter().any(|sign| start.starts_with(*sign))
}

fn read(path: &Path) -> Answer<Vec<u8>> {
    let about = path.metadata().map_err(why)?;
    if !about.is_file() || about.len() > LARGEST {
        return Err("This is not a font, or it is too large".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path).and_then(|file| file.take(LARGEST).read_to_end(&mut bytes)).map_err(why)?;
    if is_font(&bytes) { Ok(bytes) } else { Err("Only TrueType and OpenType fonts can be added".into()) }
}

/// What a file has in it: the same as in the list, before it is added.
fn look(path: &Path) -> Answer<Value> {
    read(path)?;
    let file = path.to_str().ok_or("This name cannot be used")?;
    let found = families(&run("fc-scan", &["--format", PARTS, file], 20)?, Path::new("/nowhere"));
    if found.as_array().is_none_or(Vec::is_empty) { Err("There is no font in this file that apps can use".into()) } else { Ok(found) }
}

/// Copies a font to the others. The same one is not kept twice.
fn add(path: &Path, folder: &Path) -> Answer<Value> {
    let bytes = read(path)?;
    let name = good_name(path.file_name().and_then(|name| name.to_str()).unwrap_or_default())?;
    fs::create_dir_all(folder).map_err(why)?;
    for name in names(name) {
        let target = folder.join(&name);
        if let Ok(old) = fs::read(&target) {
            if old == bytes {
                return Ok(name.into());
            }
            continue;
        }
        let part = folder.join(format!(".{name}.part"));
        fs::write(&part, &bytes).and_then(|()| fs::rename(&part, &target)).inspect_err(|_| drop(fs::remove_file(&part))).map_err(why)?;
        refresh();
        return Ok(name.into());
    }
    unreachable!("there is always another number")
}

/// Apps read a list of all fonts, which is made new here. Without it they would look themselves.
fn refresh() {
    let _ = run("fc-cache", &[&store().to_string_lossy()], 30);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_sorted_into_families() {
        let list = "Noto Sans\tBold\t200\t0\t\t/usr/share/fonts/b.ttf\n\
                    Noto Sans\tRegular\t80\t0\t\t/usr/share/fonts/a.ttf\n\
                    Noto Sans\tItalic\t80\t100\t\t/usr/share/fonts/c.ttf\n\
                    Noto Sans\tRegular\t80\t0\t\t/usr/share/fonts/again.ttf\n\
                    amiri\tRegular\t80\t0\t\t/home/me/.local/share/fonts/more/Amiri.ttf\n\
                    Mono\t\t80\t0\t100\t/usr/share/fonts/m.ttf\n.Hidden\tRegular\t80\t0\t\t/x.ttf\nbroken line\n";
        let found = families(list, Path::new("/home/me/.local/share/fonts"));
        let names: Vec<&str> = found.as_array().unwrap().iter().map(|one| one["family"].as_str().unwrap()).collect();
        assert_eq!(names, ["amiri", "Mono", "Noto Sans"]);
        assert_eq!(found[0]["styles"][0]["own"], "more/Amiri.ttf");
        assert_eq!((found[1]["mono"].clone(), found[1]["styles"][0]["name"].clone()), (true.into(), "Regular".into()));
        let styles: Vec<&str> = found[2]["styles"].as_array().unwrap().iter().map(|one| one["name"].as_str().unwrap()).collect();
        assert_eq!(styles, ["Regular", "Bold", "Italic"]);
    }

    #[test]
    fn a_font_is_added_once_and_other_files_are_refused() {
        let folder = std::env::temp_dir().join(format!("fonts-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let (font, text, target) = (folder.join("A.ttf"), folder.join("B.ttf"), folder.join("store"));
        fs::write(&font, b"\0\x01\0\0first").unwrap();
        fs::write(&text, b"only words").unwrap();
        assert_eq!(add(&font, &target).unwrap(), "A.ttf");
        assert_eq!(add(&font, &target).unwrap(), "A.ttf");
        assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
        fs::write(&font, b"OTTOsecond").unwrap();
        assert_ne!(add(&font, &target).unwrap(), "A.ttf");
        assert_eq!(fs::read_dir(&target).unwrap().count(), 2);
        assert!(add(&text, &target).is_err());
        assert!(add(&folder, &target).is_err());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn only_fonts_of_the_user_can_be_named() {
        for name in ["", "..", "../x.ttf", "/etc/passwd", "a/../../b.ttf", "./a.ttf"] {
            assert!(own(name).is_err(), "{name}");
        }
    }
}
