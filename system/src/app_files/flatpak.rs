//! Files of apps from Flathub. What an app wants is in its metadata, and what the person changed in
//! the overrides. A word there is a place, and with "!" in front the app does not get it.

use super::places::{is_plain, Reach, DISKS, DISK_FOLDERS, KNOWN};
use crate::app_rights::{deny, joined, place, Groups, OUTSIDE};

const KEY: &str = "filesystems";

enum Kind {
    All,
    Place(String),
    /// Parts of the system, or the settings of other apps.
    Other,
}

fn kind(word: &str) -> Kind {
    let path = place(word);
    if ["home", "~", "host"].contains(&path) {
        return Kind::All;
    }
    if DISK_FOLDERS.contains(&path) {
        return Kind::Place(DISKS.into());
    }
    let (start, inside) = path.split_once('/').unwrap_or((path, ""));
    if let Some((own, _, _, name)) = KNOWN.iter().find(|(_, _, xdg, _)| *xdg == start) {
        return match inside {
            "" => Kind::Place((*own).into()),
            _ if is_plain(inside) => Kind::Place(format!("~/{name}/{inside}")),
            _ => Kind::Other,
        };
    }
    match path.strip_prefix("~/") {
        Some(inside) if is_plain(inside) => Kind::Place(path.into()),
        _ if DISK_FOLDERS.iter().any(|disk| path.starts_with(&format!("{disk}/"))) => Kind::Place(path.into()),
        _ => Kind::Other,
    }
}

/// These are no files of a person, and an app without them does not start.
fn is_needed(word: &str) -> bool {
    word.starts_with("xdg-run") || word.starts_with("xdg-config")
}

/// The words that the app asks for by itself.
fn asked(app: &Groups) -> Vec<String> {
    app.list(KEY).into_iter().filter(|word| !word.starts_with('!') && !is_needed(word)).collect()
}

pub fn reach(app: &Groups, own: &Groups) -> Reach {
    let changed = own.list(KEY);
    let is_denied = |word: &String| changed.contains(&format!("!{}", place(word)));
    let words = asked(app).into_iter().filter(|word| !is_denied(word)).chain(changed.iter().filter(|word| !word.starts_with('!')).cloned());
    let mut places = Vec::new();
    for word in words {
        match kind(&word) {
            Kind::All => return Reach::All,
            Kind::Place(place) => places.push(place),
            Kind::Other => {}
        }
    }
    Reach::of(places)
}

/// The word that Flatpak knows for one of ours.
fn words(place: &str) -> Vec<String> {
    match KNOWN.iter().find(|(own, ..)| *own == place) {
        Some((_, _, xdg, _)) => vec![(*xdg).into()],
        None if place == DISKS => DISK_FOLDERS.map(str::to_owned).to_vec(),
        None => vec![place.into()],
    }
}

pub fn set(app: &Groups, own: &mut Groups, reach: &Reach) {
    let asked = asked(app);
    let is_wanted = |word: &str| match (reach, kind(word)) {
        (Reach::All, _) => true,
        (Reach::Some(places), Kind::Place(place)) => places.contains(&place),
        (Reach::Some(_), Kind::Other) => true,
        _ => false,
    };
    // What somebody wrote there for a part of the system stays.
    let mut list: Vec<String> = own.list(KEY).into_iter().filter(|word| matches!(kind(word.trim_start_matches('!')), Kind::Other)).collect();
    for word in &asked {
        deny(&mut list, word, !is_wanted(word));
    }
    match reach {
        Reach::All if !asked.iter().any(|word| matches!(kind(word), Kind::All)) => list.push("home".into()),
        Reach::Some(places) => {
            let missing = places.iter().flat_map(|place| words(place)).filter(|word| !asked.iter().any(|other| self::place(other) == *word));
            list.extend(missing);
        }
        _ => {}
    }
    own.set("Context", KEY, joined(&list));
}

/// Such an app can start programs outside of its space, and those reach everything.
pub fn gets_out(app: &Groups, own: &Groups) -> bool {
    let talks = app.get(OUTSIDE.0, OUTSIDE.1).is_some_and(|word| ["talk", "own"].contains(&word)) && own.get(OUTSIDE.0, OUTSIDE.1) != Some("none");
    let has_bus = app.list("sockets").iter().any(|word| word == "session-bus") && !own.list("sockets").iter().any(|word| word == "!session-bus");
    talks || has_bus
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wants(list: &str) -> Groups {
        Groups::read(&format!("[Context]\nfilesystems={list}\n"))
    }

    fn some(places: &[&str]) -> Reach {
        Reach::Some(places.iter().map(|place| (*place).to_owned()).collect())
    }

    #[test]
    fn what_an_app_wants_is_understood() {
        let none = Groups::default();
        for (list, expected) in [
            ("host;", Reach::All), ("xdg-pictures:ro;home:ro;", Reach::All), ("xdg-config/gtk-3.0;xdg-run/pipewire-0;/tmp;", Reach::None), ("", Reach::None),
            ("xdg-download;/media;/run/media;~/Games:create;xdg-pictures/Shots;", some(&["downloads", "disks", "~/Games", "~/Pictures/Shots"])),
            ("~/.steam;host-etc;", Reach::None),
        ] {
            assert_eq!(reach(&wants(list), &none), expected, "{list}");
        }
    }

    #[test]
    fn a_limit_holds_and_goes_away_again() {
        let app = wants("host;xdg-music:ro;xdg-run/pipewire-0;");
        let mut own = Groups::read("[Context]\nsockets=!x11;\n\n[Environment]\nA=1\n");
        let limit = some(&["pictures", "music"]);
        set(&app, &mut own, &limit);
        assert_eq!(own.list(KEY), ["!host", "xdg-pictures"]);
        assert_eq!(reach(&app, &own), limit);
        set(&app, &mut own, &Reach::None);
        assert_eq!((own.list(KEY), reach(&app, &own)), (vec!["!host".to_owned(), "!xdg-music".into()], Reach::None));
        set(&app, &mut own, &Reach::All);
        assert_eq!(own.write(), "[Context]\nsockets=!x11;\n\n[Environment]\nA=1\n\n");
    }

    #[test]
    fn an_app_can_get_more_than_it_asked_for() {
        let (app, mut own) = (wants("xdg-download;/tmp;"), Groups::read("[Context]\nfilesystems=xdg-config/other;\n"));
        for more in [some(&["disks", "~/Work"]), Reach::All, some(&["downloads"])] {
            set(&app, &mut own, &more);
            assert_eq!(reach(&app, &own), more);
        }
        assert_eq!(own.list(KEY), ["xdg-config/other"]);
    }

    #[test]
    fn a_way_around_the_limit_is_seen() {
        let app = Groups::read("[Session Bus Policy]\norg.freedesktop.Flatpak=talk\n");
        assert!(gets_out(&app, &Groups::default()));
        assert!(!gets_out(&app, &Groups::read("[Session Bus Policy]\norg.freedesktop.Flatpak=none\n")));
        assert!(gets_out(&Groups::read("[Context]\nsockets=session-bus;\n"), &Groups::default()) && !gets_out(&wants("home;"), &Groups::default()));
    }
}
