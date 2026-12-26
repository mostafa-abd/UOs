//! Where the next document of Office opens. The page of Office turns into the document, so the
//! window of the program comes to the same place and size, or fills the screen like the page did.
//! Only a rule of the compositor can do that, as no program on Wayland knows its own place. The
//! programs read the size and the look beside it, so that their first picture is right already.

use crate::run::Answer;
use serde_json::Value;

/// The file for the programs, in the folder of the session. office/window/one_window.rs reads it.
pub const FILE: &str = "office";
/// The names of the windows of the four programs.
const WINDOWS: [&str; 4] = ["universal-os-writer", "universal-os-tables", "universal-os-slides", "universal-os-pdf"];
/// The title bar and the frame that the compositor draws. See themerc.
const TITLE_BAR: i64 = 32;
const BORDER: i64 = 1;
const SMALLEST: i64 = 200;
const LARGEST: i64 = 16_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The whole window with its frame, on the main display: x, y, width and height.
    window: [i64; 4],
    /// The size of the screen, when the document fills it.
    screen: Option<[i64; 2]>,
}

/// Reads what the page asks for: nothing, a window, or a window and the screen that it fills.
pub fn read(args: &[Value]) -> Answer<Option<Place>> {
    let bad = || "This is not a place for a window".to_owned();
    let number = |arg: &Value| arg.as_f64().filter(|number| number.abs() <= LARGEST as f64).map(|number| number.round() as i64);
    let numbers = args.iter().map(number).collect::<Option<Vec<_>>>().ok_or_else(bad)?;
    let (window, screen) = match numbers[..] {
        [] => return Ok(None),
        [x, y, width, height] => ([x, y, width, height], None),
        [x, y, width, height, across, down] => ([x, y, width, height], Some([across, down])),
        _ => return Err(bad()),
    };
    if [window[2], window[3]].iter().chain(screen.iter().flatten()).any(|side| *side < SMALLEST) {
        return Err(bad());
    }
    Ok(Some(Place { window, screen }))
}

impl Place {
    /// What is left for the program inside the frame.
    fn inside(&self) -> [i64; 2] {
        [self.window[2] - 2 * BORDER, self.window[3] - TITLE_BAR - 2 * BORDER]
    }

    /// The rules for rc.xml. `left` is where the main display begins, when there are several.
    /// Dialogs have a place of their own.
    pub fn rules(&self, left: u32) -> String {
        let [x, y, ..] = self.window;
        let [width, height] = self.inside();
        let mut actions = format!(
            r#"<action name="MoveTo" x="{}" y="{y}" /><action name="ResizeTo" width="{width}" height="{height}" />"#,
            i64::from(left) + x,
        );
        if self.screen.is_some() {
            actions += r#"<action name="ToggleFullscreen" />"#;
        }
        WINDOWS.map(|window| format!("    <windowRule identifier=\"{window}\" type=\"normal\">{actions}</windowRule>\n")).concat()
    }
}

/// What the programs read: "dark" or "light", and the size of the next document.
pub fn note(dark: bool, place: Option<Place>) -> String {
    let look = if dark { "dark" } else { "light" };
    let size = place.map(|place| place.screen.unwrap_or(place.inside()));
    size.map_or(look.to_owned(), |[width, height]| format!("{look} {width} {height}")) + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn asked(args: Value) -> Answer<Option<Place>> {
        read(args.as_array().unwrap())
    }

    #[test]
    fn only_a_place_is_taken() {
        assert_eq!(asked(json!([])), Ok(None));
        assert_eq!(asked(json!([10.4, 28, 900, 620.6])), Ok(Some(Place { window: [10, 28, 900, 621], screen: None })));
        let full = Place { window: [0, 28, 900, 600], screen: Some([1280, 800]) };
        assert_eq!(asked(json!([0, 28, 900, 600, 1280, 800])), Ok(Some(full)));
        for bad in [
            json!(["left"]), json!([1, 2, 3]), json!([0, 0, 10, 900]), json!([0, 0, 900, "\" />"]), json!([0, 0, 1e9, 900]), json!([null]),
            json!([0, 28, 900, 600, 1280]), json!([0, 28, 900, 600, 0, 0]),
        ] {
            assert!(asked(bad.clone()).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_frame_belongs_to_the_place() {
        let place = asked(json!([-20, 60, 902, 634])).unwrap().unwrap();
        let rules = place.rules(1920);
        assert_eq!(rules.lines().count(), 4);
        let first = r#"    <windowRule identifier="universal-os-writer" type="normal"><action name="MoveTo" x="1900" y="60" /><action name="ResizeTo" width="900" height="600" /></windowRule>"#;
        assert_eq!(rules.lines().next(), Some(first));
        assert_eq!(note(true, Some(place)), "dark 900 600\n");

        let full = asked(json!([0, 60, 902, 634, 1280, 800])).unwrap().unwrap();
        // The size of the window is set first. It comes back when the document leaves the full screen.
        assert!(full.rules(0).lines().all(|rule| rule.contains(r#"height="600" /><action name="ToggleFullscreen" />"#)));
        assert_eq!(note(false, Some(full)), "light 1280 800\n");
        assert_eq!(note(false, None), "light\n");
    }
}
