//! Works out where each display goes, how large and how sharp it is. Plain data, so it is tested
//! without any display. displays.rs asks the compositor for it.

use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// In percent. In these steps the compositor and Chromium draw text sharply.
const SCALES: [u32; 5] = [100, 125, 150, 175, 200];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    /// In thousandths of a hertz, as the compositor counts.
    pub refresh: u32,
}

/// A display as the compositor describes it.
#[derive(Clone, Debug, Default)]
pub struct Head {
    /// The connector, such as "HDMI-A-1".
    pub name: String,
    pub make: String,
    pub model: String,
    pub serial: String,
    /// The width of the glass in millimetres.
    pub size: u32,
    /// The number that the compositor gave to each mode. A virtual display has no list.
    pub modes: Vec<(u32, Mode)>,
    pub preferred: Option<u32>,
    pub on: bool,
    pub mode: Mode,
    pub x: u32,
    pub y: u32,
    /// In parts of 256, as the protocol counts.
    pub scale: u32,
    pub turned: bool,
    /// Whether the display waits for each picture. None if the compositor does not say.
    pub vrr: Option<bool>,
}

impl Head {
    fn built_in(&self) -> bool {
        ["eDP", "LVDS", "DSI"].iter().any(|kind| self.name.starts_with(kind))
    }

    fn identity(&self) -> String {
        [&self.name[..], &self.make, &self.model, &self.serial].join("|")
    }

    fn title(&self) -> &str {
        match &self.model[..] {
            _ if self.built_in() => "Built-in display",
            "" => &self.name,
            model => model,
        }
    }

    /// What the display asks for itself.
    fn best_mode(&self) -> Mode {
        let preferred = self.modes.iter().find(|(id, _)| Some(*id) == self.preferred).or(self.modes.first());
        preferred.map_or(self.mode, |(_, mode)| *mode)
    }

    fn has_mode(&self, mode: Mode) -> bool {
        let sane = (320..=16384).contains(&mode.width) && (200..=16384).contains(&mode.height);
        if self.modes.is_empty() { sane } else { self.modes.iter().any(|(_, other)| *other == mode) }
    }

    /// The part of the desktop that fits on the display.
    fn room(&self, mode: Mode, scale: u32) -> (u32, u32) {
        let (width, height) = if self.turned { (mode.height, mode.width) } else { (mode.width, mode.height) };
        (width * 256 / scale, height * 256 / scale)
    }

    /// Text on a dense display would be too small to read at first.
    fn first_scale(&self) -> u32 {
        let dots = self.best_mode().width * 254 / (self.size.max(1) * 10);
        match dots {
            _ if self.size < 100 => 100,
            190.. => 200,
            160.. => 150,
            _ => 100,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arrangement {
    /// The other displays are to the right of the main one.
    Right,
    Left,
    Mirror,
    /// Only the main one is on.
    One,
}

const ARRANGEMENTS: [(&str, Arrangement); 4] =
    [("right", Arrangement::Right), ("left", Arrangement::Left), ("mirror", Arrangement::Mirror), ("one", Arrangement::One)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub mode: Mode,
    /// In percent.
    pub scale: u32,
    /// Variable refresh rate.
    pub vrr: bool,
}

/// What the user chose for the displays that are connected.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub arrangement: Arrangement,
    pub main: String,
    pub looks: BTreeMap<String, Look>,
}

impl Choice {
    pub fn read(value: &Value) -> Option<Self> {
        let number = |look: &Value, key: &str| look[key].as_u64().and_then(|number| u32::try_from(number).ok());
        let looks = value["looks"].as_object()?.iter().map(|(name, look)| {
            let mode = Mode { width: number(look, "width")?, height: number(look, "height")?, refresh: number(look, "refresh")? };
            Some((name.clone(), Look { mode, scale: number(look, "scale").filter(|scale| SCALES.contains(scale))?, vrr: look["vrr"] == true }))
        });
        let arrangement = ARRANGEMENTS.iter().find(|(name, _)| value["arrangement"] == *name)?.1;
        Some(Choice { arrangement, main: value["main"].as_str()?.to_owned(), looks: looks.collect::<Option<_>>()? })
    }

    pub fn write(&self) -> Value {
        let looks: Map<String, Value> = self.looks.iter().map(|(name, Look { mode, scale, vrr })| {
            (name.clone(), json!({ "width": mode.width, "height": mode.height, "refresh": mode.refresh, "scale": scale, "vrr": vrr }))
        }).collect();
        let arrangement = ARRANGEMENTS.iter().find(|(_, arrangement)| *arrangement == self.arrangement).map(|(name, _)| *name);
        json!({ "arrangement": arrangement, "main": self.main, "looks": looks })
    }

    /// Before the user chose anything: all displays side by side, each as it asks to be.
    pub fn first(heads: &[Head]) -> Option<Self> {
        let main = heads.iter().find(|head| head.built_in()).or(heads.first())?.name.clone();
        let look = |head: &Head| Look { mode: head.best_mode(), scale: head.first_scale(), vrr: false };
        let looks = heads.iter().map(|head| (head.name.clone(), look(head))).collect();
        Some(Choice { arrangement: Arrangement::Right, main, looks })
    }
}

/// The same displays at the same places have the same key, whatever order they were found in.
pub fn key(heads: &[Head]) -> String {
    heads.iter().map(Head::identity).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join("\n")
}

/// Where a display goes. `mode` is None when it is off.
#[derive(Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub mode: Option<Mode>,
    pub x: u32,
    pub scale: u32,
    pub vrr: bool,
}

pub fn plan(heads: &[Head], choice: &Choice) -> Result<Vec<Place>, String> {
    let look = |head: &Head| {
        let look = *choice.looks.get(&head.name).ok_or("A display was connected or removed. Try again")?;
        if head.has_mode(look.mode) { Ok(look) } else { Err("This display does not have this resolution".to_owned()) }
    };
    let main = heads.iter().find(|head| head.name == choice.main).ok_or("This display is not connected any more")?;
    let main_look = look(main)?;
    let main_room = main.room(main_look.mode, main_look.scale * 256 / 100);

    let mut others = Vec::new();
    for head in heads.iter().filter(|head| head.name != main.name) {
        let Look { mode, scale, vrr } = look(head)?;
        let (mode, scale) = match choice.arrangement {
            Arrangement::Mirror => mirrored(head, mode, main_look.mode, main_room),
            _ => (mode, scale * 256 / 100),
        };
        let mode = Some(mode).filter(|_| choice.arrangement != Arrangement::One);
        others.push((Place { name: head.name.clone(), mode, x: 0, scale, vrr }, head.room(mode.unwrap_or(head.mode), scale).0));
    }

    let mut x = 0;
    let mut place_others = |from: u32| {
        x = from;
        for (place, width) in &mut others {
            place.x = x;
            x += *width;
        }
        x
    };
    let main_x = match choice.arrangement {
        Arrangement::Left => place_others(0),
        Arrangement::Right => {
            place_others(main_room.0);
            0
        }
        Arrangement::Mirror | Arrangement::One => 0,
    };
    let mut places = vec![Place { name: main.name.clone(), mode: Some(main_look.mode), x: main_x, scale: main_look.scale * 256 / 100, vrr: main_look.vrr }];
    places.extend(others.into_iter().map(|(place, _)| place));
    Ok(places)
}

/// The compositor shows the same part of the desktop on two displays that lie on each other.
/// The second one is scaled until all of the main one fits.
fn mirrored(head: &Head, own: Mode, main: Mode, room: (u32, u32)) -> (Mode, u32) {
    let same = head.modes.iter().map(|(_, mode)| *mode).filter(|mode| (mode.width, mode.height) == (main.width, main.height));
    let mode = same.max_by_key(|mode| mode.refresh).unwrap_or(own);
    let (width, height) = head.room(mode, 256);
    let scale = (width * 256 / room.0.max(1)).min(height * 256 / room.1.max(1));
    (mode, scale.max(32))
}

/// True when the compositor shows it like this already.
pub fn is_in_place(heads: &[Head], places: &[Place]) -> bool {
    places.iter().all(|place| {
        let head = heads.iter().find(|head| head.name == place.name);
        head.is_some_and(|head| match place.mode {
            None => !head.on,
            Some(mode) => {
                head.on
                    && (head.mode, head.x, head.y, head.scale) == (mode, place.x, 0, place.scale)
                    && head.vrr.is_none_or(|now| now == place.vrr)
            }
        })
    })
}

/// What Settings shows.
pub fn view(heads: &[Head], choice: &Choice) -> Value {
    let displays: Vec<Value> = heads.iter().map(|head| {
        let mut sizes: Vec<(u32, u32, Vec<u32>)> = Vec::new();
        for (_, Mode { width, height, refresh }) in &head.modes {
            match sizes.iter_mut().find(|(w, h, _)| (w, h) == (width, height)) {
                Some((_, _, rates)) if rates.contains(refresh) => {}
                Some((_, _, rates)) => rates.push(*refresh),
                None => sizes.push((*width, *height, vec![*refresh])),
            }
        }
        let best = head.best_mode();
        json!({ "name": head.name, "title": head.title(), "sizes": sizes, "best": [best.width, best.height], "vrr": head.vrr })
    }).collect();
    json!({ "displays": displays, "choice": choice.write() })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: Mode = Mode { width: 1920, height: 1080, refresh: 60000 };
    const HD: Mode = Mode { width: 1280, height: 720, refresh: 60000 };
    const LAPTOP: Mode = Mode { width: 1366, height: 768, refresh: 60000 };

    fn head(name: &str, size: u32, modes: &[Mode]) -> Head {
        let modes: Vec<_> = modes.iter().enumerate().map(|(at, mode)| (at as u32 + 10, *mode)).collect();
        Head { name: name.into(), size, preferred: Some(10), mode: modes[0].1, modes, scale: 256, on: true, ..Head::default() }
    }

    fn two() -> Vec<Head> {
        vec![head("HDMI-A-1", 510, &[FULL_HD, HD]), head("eDP-1", 310, &[LAPTOP])]
    }

    fn places(choice: &Choice) -> Vec<(String, bool, u32, u32)> {
        plan(&two(), choice).unwrap().into_iter().map(|place| (place.name, place.mode.is_some(), place.x, place.scale)).collect()
    }

    #[test]
    fn displays_stand_next_to_the_main_one() {
        let mut choice = Choice::first(&two()).unwrap();
        assert_eq!(choice.main, "eDP-1");
        assert_eq!(places(&choice), [("eDP-1".into(), true, 0, 256), ("HDMI-A-1".into(), true, 1366, 256)]);
        choice.arrangement = Arrangement::Left;
        choice.looks.get_mut("HDMI-A-1").unwrap().scale = 150;
        assert_eq!(places(&choice), [("eDP-1".into(), true, 1280, 256), ("HDMI-A-1".into(), true, 0, 384)]);
        choice.arrangement = Arrangement::One;
        assert!(!places(&choice)[1].1);
    }

    #[test]
    fn a_mirror_shows_all_of_the_main_display() {
        let mut choice = Choice::first(&two()).unwrap();
        choice.arrangement = Arrangement::Mirror;
        let plan = plan(&two(), &choice).unwrap();
        let (width, height) = two()[0].room(plan[1].mode.unwrap(), plan[1].scale);
        assert!(plan[1].x == 0 && width >= 1366 && height >= 768, "{width} × {height}");
    }

    #[test]
    fn a_choice_that_does_not_fit_is_refused() {
        let mut choice = Choice::first(&two()).unwrap();
        choice.looks.get_mut("eDP-1").unwrap().mode = FULL_HD;
        assert!(plan(&two(), &choice).is_err());
        choice = Choice::first(&two()).unwrap();
        choice.main = "DP-9".into();
        assert!(plan(&two(), &choice).is_err());
        assert!(plan(&two(), &Choice::first(&two()[..1]).unwrap()).is_err());
        let written = Choice::first(&two()).unwrap().write();
        for (key, value) in [("arrangement", json!("up")), ("main", json!(1)), ("looks", json!({ "eDP-1": { "scale": 100 } }))] {
            let mut wrong = written.clone();
            wrong[key] = value;
            assert_eq!(Choice::read(&wrong), None, "{key}");
        }
        let mut wrong = written.clone();
        wrong["looks"]["eDP-1"]["scale"] = 130.into();
        assert_eq!(Choice::read(&wrong), None);
        assert_eq!(Choice::read(&written), Choice::first(&two()));
    }

    #[test]
    fn a_dense_display_starts_larger() {
        let dense = head("eDP-1", 290, &[Mode { width: 2560, height: 1600, refresh: 60000 }]);
        assert_eq!(Choice::first(&[dense]).unwrap().looks["eDP-1"].scale, 200);
        assert_eq!(Choice::first(&[head("eDP-1", 0, &[FULL_HD])]).unwrap().looks["eDP-1"].scale, 100);
        assert_eq!(Choice::first(&[]), None);
    }

    #[test]
    fn the_key_does_not_depend_on_the_order() {
        let mut heads = two();
        let before = key(&heads);
        heads.reverse();
        assert_eq!(key(&heads), before);
        heads[0].serial = "2".into();
        assert_ne!(key(&heads), before);
    }

    #[test]
    fn nothing_is_asked_twice() {
        let heads = two();
        let mut choice = Choice::first(&heads).unwrap();
        choice.main = "HDMI-A-1".into();
        let places = plan(&heads, &choice).unwrap();
        assert!(!is_in_place(&heads, &places));
        let mut moved = heads.clone();
        moved[1].x = 1920;
        assert!(is_in_place(&moved, &places));
        moved[0].vrr = Some(true);
        assert!(!is_in_place(&moved, &places), "it was not asked to wait for pictures");
    }
}
