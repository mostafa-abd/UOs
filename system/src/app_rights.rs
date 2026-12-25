//! What each app may do, and taking it away again. Apps from Flathub keep it in a file of
//! overrides and in the list of the portals, web apps in their profile of Brave, and Windows
//! programs in their space.

use crate::apps::good_id;
use crate::files::home;
use crate::run::{run, Answer};
use crate::{android, engine, traces, web_apps, wine};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::PathBuf;

/* ---------- Apps from Flathub ---------- */

/// A file with groups in brackets, in the order in which it was written.
#[derive(Default)]
struct Groups(Vec<(String, Vec<(String, String)>)>);

impl Groups {
    fn read(text: &str) -> Self {
        let mut groups: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for line in text.lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
                groups.push((name.into(), Vec::new()));
            } else if let (Some((key, value)), Some(group)) = (line.split_once('='), groups.last_mut()) {
                group.1.push((key.trim().into(), value.trim().into()));
            }
        }
        Groups(groups)
    }

    fn get(&self, group: &str, key: &str) -> Option<&str> {
        self.0.iter().find(|(name, _)| name == group)?.1.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str())
    }

    fn list(&self, key: &str) -> Vec<String> {
        self.get("Context", key).unwrap_or_default().split(';').filter(|word| !word.is_empty()).map(str::to_owned).collect()
    }

    /// An empty value takes the key away.
    fn set(&mut self, group: &str, key: &str, value: String) {
        if !self.0.iter().any(|(name, _)| name == group) {
            self.0.push((group.into(), Vec::new()));
        }
        let own = &mut self.0.iter_mut().find(|(name, _)| name == group).unwrap().1;
        own.retain(|(name, _)| name != key);
        if !value.is_empty() {
            own.push((key.into(), value));
        }
    }

    fn write(&self) -> String {
        let groups = self.0.iter().filter(|(_, own)| !own.is_empty());
        groups.map(|(name, own)| format!("[{name}]\n{}\n", own.iter().map(|(key, value)| format!("{key}={value}\n")).collect::<String>())).collect()
    }
}

/// Where in the file each right is, and the word for it. Files have many words.
const CONTEXT: [(&str, &str, &str); 3] = [("network", "shared", "network"), ("sound", "sockets", "pulseaudio"), ("devices", "devices", "all")];
const OUTSIDE: (&str, &str) = ("Session Bus Policy", "org.freedesktop.Flatpak");
/// The lists of the portals, which ask when an app wants something for the first time.
const PORTALS: [(&str, &str, &str); 3] = [("camera", "devices", "camera"), ("background", "background", "background"), ("notifications", "notifications", "notification")];

/// "home:ro" and "~/Games:create" without what comes after the place.
fn place(word: &str) -> &str {
    word.split_once(':').map_or(word, |(place, _)| place)
}

/// Adds a denial to the list, or takes it out again.
fn deny(list: &mut Vec<String>, word: &str, denied: bool) {
    let no = format!("!{}", place(word));
    list.retain(|other| *other != no);
    if denied {
        list.push(no);
    }
}

fn joined(list: &[String]) -> String {
    list.iter().map(|word| format!("{word};")).collect()
}

/// What an app asks for by itself, as { right: true or false }. A right that it never wanted is
/// not in the list.
fn wanted(app: &Groups, own: &Groups) -> Map<String, Value> {
    let mut rights = Map::new();
    let is_denied = |key: &str, word: &str| own.list(key).contains(&format!("!{}", place(word)));
    for (right, key, word) in CONTEXT {
        if app.list(key).iter().any(|other| other == word) {
            rights.insert(right.into(), (!is_denied(key, word)).into());
        }
    }
    let places: Vec<String> = app.list("filesystems").into_iter().filter(|word| !word.starts_with('!') && !word.starts_with("xdg-run") && !word.starts_with("xdg-config")).collect();
    if !places.is_empty() {
        rights.insert("files".into(), (!places.iter().all(|word| is_denied("filesystems", word))).into());
        rights.insert("places".into(), places.into());
    }
    if app.get(OUTSIDE.0, OUTSIDE.1) == Some("talk") {
        rights.insert("outside".into(), (own.get(OUTSIDE.0, OUTSIDE.1) != Some("none")).into());
    }
    rights
}

fn change(app: &Groups, own: &mut Groups, right: &str, on: bool) -> Answer<()> {
    if let Some((_, key, word)) = CONTEXT.iter().find(|(name, _, _)| *name == right) {
        let mut list = own.list(key);
        deny(&mut list, word, !on);
        // Drawing needs the graphics card, which is one of all devices.
        if *key == "devices" {
            list.retain(|word| word != "dri");
            if !on {
                list.push("dri".into());
            }
        }
        own.set("Context", key, joined(&list));
        return Ok(());
    }
    match right {
        "files" => {
            let mut list = own.list("filesystems");
            for word in app.list("filesystems").iter().filter(|word| !word.starts_with('!') && !word.starts_with("xdg-run") && !word.starts_with("xdg-config")) {
                deny(&mut list, word, !on);
            }
            own.set("Context", "filesystems", joined(&list));
        }
        "outside" => own.set(OUTSIDE.0, OUTSIDE.1, if on { String::new() } else { "none".into() }),
        _ => return Err("Unknown request".into()),
    }
    Ok(())
}

fn overrides(id: &str) -> PathBuf {
    home().join(".local/share/flatpak/overrides").join(id)
}

fn read_app(id: &str) -> Answer<(Groups, Groups)> {
    let app = run("flatpak", &["info", "--show-metadata", good_id(id)?], 20).map_err(|_| "This app is not installed".to_owned())?;
    Ok((Groups::read(&app), Groups::read(&fs::read_to_string(overrides(id)).unwrap_or_default())))
}

const STORE: [&str; 3] = ["org.freedesktop.impl.portal.PermissionStore", "/org/freedesktop/impl/portal/PermissionStore", "org.freedesktop.impl.portal.PermissionStore"];

fn portal(method: &str, args: &[&str]) -> Answer<Value> {
    let mut all = vec!["--user", "--json=short", "call"];
    all.extend(STORE);
    all.push(method);
    all.extend(args);
    let text = run("busctl", &all, 10)?;
    Ok(serde_json::from_str(text.trim()).unwrap_or_default())
}

/// "yes", "no", or "ask" when the app was never asked about.
fn answer(table: &str, id: &str, app: &str) -> &'static str {
    let answers = portal("Lookup", &["ss", table, id]).unwrap_or_default();
    match answers["data"][0][app][0].as_str() {
        Some("yes") => "yes",
        Some("no") => "no",
        _ => "ask",
    }
}

fn of_flatpak(id: &str) -> Answer<Value> {
    let (app, own) = read_app(id)?;
    let mut rights = wanted(&app, &own);
    for (right, table, entry) in PORTALS {
        rights.insert(right.into(), answer(table, entry, id).into());
    }
    Ok(rights.into())
}

fn set_flatpak(id: &str, right: &str, value: &Value) -> Answer<()> {
    if let Some((_, table, entry)) = PORTALS.iter().find(|(name, _, _)| *name == right) {
        return match value.as_str() {
            Some(answer @ ("yes" | "no")) => portal("SetPermission", &["sbssas", table, "true", entry, good_id(id)?, "1", answer]),
            Some("ask") => portal("DeletePermission", &["sss", table, entry, good_id(id)?]).or(Ok(Value::Null)),
            _ => Err("Unknown request".into()),
        }
        .map(drop);
    }
    let (app, mut own) = read_app(id)?;
    change(&app, &mut own, right, value.as_bool().ok_or("Unknown request")?)?;
    let file = overrides(id);
    let text = own.write();
    if text.is_empty() {
        let _ = fs::remove_file(&file);
        return Ok(());
    }
    fs::create_dir_all(file.parent().unwrap()).map_err(crate::files::why)?;
    traces::replace(&file, &text).map_err(crate::files::why)
}

/* ---------- Web apps ---------- */

/// The names that Chromium gives them. 1 allows, 2 refuses, and without a number it asks.
const WEB: [(&str, &str); 4] =
    [("camera", "media_stream_camera"), ("microphone", "media_stream_mic"), ("location", "geolocation"), ("notifications", "notifications")];

fn read_profile(id: &str) -> Answer<(PathBuf, Value)> {
    let file = engine::data().join(web_apps::profile(id)?).join("Preferences");
    let all = fs::read_to_string(&file).map_err(|_| "Open this app once first".to_owned())?;
    Ok((file, serde_json::from_str(&all).map_err(|_| "The settings of this app cannot be read".to_owned())?))
}

/// What the page itself was allowed counts before what is set for all pages.
fn web_answer(all: &Value, name: &str) -> &'static str {
    let settings = &all["profile"]["content_settings"]["exceptions"][name];
    let own = settings.as_object().into_iter().flatten().find_map(|(_, page)| page["setting"].as_u64());
    match own.or_else(|| all["profile"]["default_content_setting_values"][name].as_u64()) {
        Some(1) => "yes",
        Some(2) => "no",
        _ => "ask",
    }
}

fn of_web(id: &str) -> Answer<Value> {
    let (_, all) = read_profile(id)?;
    Ok(WEB.iter().map(|(right, name)| ((*right).to_owned(), Value::from(web_answer(&all, name)))).collect::<Map<_, _>>().into())
}

fn put_web(all: &mut Value, name: &str, answer: &str) -> Answer<()> {
    let profile = all.as_object_mut().ok_or("The settings of this app cannot be read")?.entry("profile").or_insert_with(|| json!({}));
    if let Some(pages) = profile.pointer_mut(&format!("/content_settings/exceptions/{name}")).and_then(Value::as_object_mut) {
        pages.clear();
    }
    let values = profile.as_object_mut().ok_or("The settings of this app cannot be read")?.entry("default_content_setting_values").or_insert_with(|| json!({}));
    let values = values.as_object_mut().ok_or("The settings of this app cannot be read")?;
    match answer {
        "yes" => drop(values.insert(name.into(), 1.into())),
        "no" => drop(values.insert(name.into(), 2.into())),
        "ask" => drop(values.remove(name)),
        _ => return Err("Unknown request".into()),
    }
    Ok(())
}

fn set_web(id: &str, right: &str, value: &Value) -> Answer<()> {
    let (_, name) = WEB.iter().find(|(name, _)| *name == right).ok_or("Unknown request")?;
    // It writes its settings when it ends, and would undo this.
    if engine::runs() {
        return Err("Quit Brave and all web apps first, then change this".into());
    }
    let (file, mut all) = read_profile(id)?;
    put_web(&mut all, name, value.as_str().unwrap_or_default())?;
    traces::replace(&file, &all.to_string()).map_err(crate::files::why)
}

/* ---------- For the page ---------- */

pub fn of(kind: &str, id: &str) -> Answer<Value> {
    match kind {
        "linux" => of_flatpak(id),
        "web" => of_web(id),
        "windows" => wine::rights(id),
        // Android asks and remembers by itself. This opens its own page about the app.
        "android" => android::show_rights(id),
        _ => Err("Unknown request".into()),
    }
}

pub fn set(kind: &str, id: &str, right: &str, value: &Value) -> Answer<Value> {
    match kind {
        "linux" => set_flatpak(id, right, value),
        "web" => set_web(id, right, value),
        "windows" => wine::set_right(id, right, value.as_bool().ok_or("Unknown request")?),
        _ => Err("Unknown request".into()),
    }?;
    of(kind, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "[Application]\nname=org.x\n\n[Context]\nshared=network;ipc;\nsockets=x11;wayland;pulseaudio;\ndevices=all;\nfilesystems=home:ro;xdg-run/pipewire-0;/media;\n\n[Session Bus Policy]\norg.freedesktop.Flatpak=talk\n";

    #[test]
    fn a_right_can_be_taken_and_given_back() {
        let app = Groups::read(APP);
        let mut own = Groups::read("[Context]\nsockets=!wayland;\n\n[Environment]\nA=1\n");
        let rights = wanted(&app, &own);
        for right in ["network", "sound", "devices", "files", "outside"] {
            assert_eq!(rights[right], true, "{right}");
            change(&app, &mut own, right, false).unwrap();
        }
        assert_eq!(rights["places"], json!(["home:ro", "/media"]));
        let text = own.write();
        assert_eq!(text, "[Context]\nsockets=!wayland;!pulseaudio;\nshared=!network;\ndevices=!all;dri;\nfilesystems=!home;!/media;\n\n[Environment]\nA=1\n\n[Session Bus Policy]\norg.freedesktop.Flatpak=none\n\n");
        let mut own = Groups::read(&text);
        assert!(["network", "sound", "devices", "files", "outside"].iter().all(|right| wanted(&app, &own)[*right] == false));
        for right in ["network", "sound", "devices", "files", "outside"] {
            change(&app, &mut own, right, true).unwrap();
        }
        assert_eq!(own.write(), "[Context]\nsockets=!wayland;\n\n[Environment]\nA=1\n\n");
        assert!(change(&app, &mut own, "all", true).is_err());
    }

    #[test]
    fn an_app_that_wants_nothing_has_no_switches() {
        assert!(wanted(&Groups::read("[Context]\nshared=ipc;\nfilesystems=xdg-config/gtk-3.0;\n"), &Groups::default()).is_empty());
    }

    #[test]
    fn a_web_app_asks_until_it_is_told() {
        let mut all = json!({ "profile": { "content_settings": { "exceptions": { "media_stream_camera": { "https://x.example:443,*": { "setting": 1 } } } } }, "other": 1 });
        assert_eq!((web_answer(&all, "media_stream_camera"), web_answer(&all, "geolocation")), ("yes", "ask"));
        put_web(&mut all, "media_stream_camera", "no").unwrap();
        assert_eq!(web_answer(&all, "media_stream_camera"), "no");
        put_web(&mut all, "media_stream_camera", "ask").unwrap();
        assert_eq!((web_answer(&all, "media_stream_camera"), &all["other"]), ("ask", &json!(1)));
        assert!(put_web(&mut all, "geolocation", "maybe").is_err());
    }
}
