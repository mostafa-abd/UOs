//! The keyboard on the screen: where its keys are, what stands on them, and which of them are held.
//! It is here for the locked screen (main.rs) and for the desktop (keyboard.rs), so a password can
//! be typed in the same way as everything else.

use crate::keymap::{Sign, CONTROL, LOCK};
use crate::letters::{shape, Fonts, Style};
use crate::paint::{white, Canvas, Color, Mask};
use serde_json::Value;
use std::collections::HashMap;

/// Keys with the numbers of the kernel.
pub const BACKSPACE: u32 = 14;
const ESCAPE: u32 = 1;
const TAB: u32 = 15;
const ENTER: u32 = 28;
const CAPS: u32 = 58;
const SPACE: u32 = 57;
const LEFT: u32 = 105;
const UP: u32 = 103;
const DOWN: u32 = 108;
const RIGHT: u32 = 106;
/// No real key: the next layout.
pub const LAYOUT: u32 = 1 << 16;

const SHIFT: u32 = 1;
const SUPER: u32 = 1 << 6;
const ALT_GR: u32 = 1 << 7;
/// Keys that hold for the next one, the bit that each makes, and its word for a Mac and for Windows.
const HELPERS: [(u32, u32, [&str; 2]); 6] = [
    (42, SHIFT, ["shift", "Shift"]), (54, SHIFT, ["shift", "Shift"]), (29, CONTROL, ["control", "Ctrl"]),
    (56, 1 << 3, ["option", "Alt"]), (125, SUPER, ["command", "Win"]), (100, ALT_GR, ["option", "AltGr"]),
];
const WORDS: [(u32, [&str; 2]); 5] = [
    (ESCAPE, ["esc", "Esc"]), (TAB, ["tab", "Tab"]), (CAPS, ["caps lock", "Caps"]), (ENTER, ["return", "Enter"]),
    (BACKSPACE, ["delete", "Backspace"]),
];

/// The rows from above, each with its keys and how wide they are. Every row has 15 parts.
type Row = &'static [(u32, f32)];
const LETTERS: [Row; 4] = [
    &[(41, 1.0), (2, 1.0), (3, 1.0), (4, 1.0), (5, 1.0), (6, 1.0), (7, 1.0), (8, 1.0), (9, 1.0), (10, 1.0), (11, 1.0), (12, 1.0),
        (13, 1.0), (BACKSPACE, 2.0)],
    &[(TAB, 1.5), (16, 1.0), (17, 1.0), (18, 1.0), (19, 1.0), (20, 1.0), (21, 1.0), (22, 1.0), (23, 1.0), (24, 1.0), (25, 1.0),
        (26, 1.0), (27, 1.0), (43, 1.5)],
    &[(CAPS, 1.8), (30, 1.0), (31, 1.0), (32, 1.0), (33, 1.0), (34, 1.0), (35, 1.0), (36, 1.0), (37, 1.0), (38, 1.0), (39, 1.0),
        (40, 1.0), (ENTER, 2.2)],
    &[(42, 1.4), (86, 1.0), (44, 1.0), (45, 1.0), (46, 1.0), (47, 1.0), (48, 1.0), (49, 1.0), (50, 1.0), (51, 1.0), (52, 1.0),
        (53, 1.0), (54, 2.6)],
];
const PARTS: f32 = 15.0;
const LAST: Row = &[
    (ESCAPE, 1.1), (29, 1.3), (56, 1.2), (125, 1.6), (LAYOUT, 1.0), (SPACE, 4.2), (100, 1.2), (LEFT, 0.85), (UP, 0.85), (DOWN, 0.85),
    (RIGHT, 0.85),
];
/// A password needs no shortcuts.
const LAST_OF_LOCK: Row = &[(0, 4.0), (SPACE, 7.0), (0, 4.0)];
/// What stands on an English keyboard. The number is the first key of each row.
const ENGLISH: [(u32, &str, &str); 5] = [
    (2, "1234567890-=", "!@#$%^&*()_+"), (16, "qwertyuiop[]", "QWERTYUIOP{}"), (30, "asdfghjkl;'`", "ASDFGHJKL:\"~"),
    (43, "\\zxcvbnm,./", "|ZXCVBNM<>?"), (86, "<", ">"),
];

const EDGE: f32 = 8.0;
const GAP: f32 = 6.0;
/// Above the keys, to hold it while it is moved.
const BAR: f32 = 24.0;
const CLOSE: f32 = 12.0;

#[derive(Clone, Copy, Default, PartialEq)]
enum Hold {
    #[default]
    Off,
    /// Until the next key.
    Once,
    Stay,
}

#[derive(Debug, PartialEq)]
pub enum Place {
    Key(u32),
    Close,
    /// Between the keys. The keyboard can be moved there.
    Ground,
}

#[derive(Default)]
pub struct Board {
    /// The number of a key, and its left side, its width and its row, in parts.
    keys: Vec<(u32, [f32; 2], usize)>,
    /// What each key writes: alone, with Shift, with AltGr, and with both.
    signs: HashMap<u32, [String; 4]>,
    held: [Hold; HELPERS.len()],
    caps: bool,
    pressed: Option<u32>,
    is_of_lock: bool,
    is_dark: bool,
    is_mac: bool,
    /// Two letters for the layout. Empty when there is only one.
    layout: String,
}

struct Colors {
    ground: Color,
    key: Color,
    helper: Color,
    text: Color,
    soft: Color,
}

const LIGHT: Colors = Colors {
    ground: [0.87, 0.875, 0.89, 0.97], key: white(1.0), helper: [0.77, 0.78, 0.81, 1.0], text: [0.11, 0.11, 0.12, 1.0],
    soft: [0.11, 0.11, 0.12, 0.55],
};
const DARK: Colors =
    Colors { ground: [0.12, 0.12, 0.13, 0.97], key: [0.31, 0.31, 0.33, 1.0], helper: [0.21, 0.21, 0.23, 1.0], text: white(0.96), soft: white(0.55) };
const GLASS: Colors =
    Colors { ground: [0.0, 0.0, 0.0, 0.3], key: white(0.24), helper: white(0.13), text: white(1.0), soft: white(0.65) };
const BLUE: Color = [0.04, 0.48, 1.0, 1.0];

fn english() -> HashMap<u32, [String; 4]> {
    let keys = ENGLISH.iter().flat_map(|(first, small, large)| {
        (*first..).zip(small.chars().zip(large.chars())).map(|(code, (small, large))| (code, [small.into(), large.into(), String::new(), String::new()]))
    });
    keys.collect()
}

impl Board {
    fn with(last: Row) -> Self {
        let mut keys = Vec::new();
        for (row, line) in LETTERS.iter().chain([&last]).enumerate() {
            let mut left = 0.0;
            for (code, width) in *line {
                if *code != 0 {
                    keys.push((*code, [left, *width], row));
                }
                left += width;
            }
        }
        Board { keys, signs: english(), ..Board::default() }
    }

    /// Always English, because a password has only the signs of ASCII.
    pub fn of_lock() -> Self {
        Board { is_of_lock: true, ..Board::with(LAST_OF_LOCK) }
    }

    pub fn of_desktop() -> Self {
        Board::with(LAST)
    }

    /// What the bridge says: {"dark": true, "mac": false, "layout": "EN", "keys": {"16": ["q", "Q", "", ""]}}
    pub fn read(&mut self, news: &Value, fonts: &mut Fonts) {
        self.is_dark = news["dark"] == true;
        self.is_mac = news["mac"] == true;
        news["layout"].as_str().unwrap_or_default().clone_into(&mut self.layout);
        let Some(keys) = news["keys"].as_object() else { return };
        // A sign that is in no font is asked for only once.
        let mut sign = |value: &Value| {
            let text = value.as_str().unwrap_or_default();
            if fonts.line(text, Style::Regular, 10.0, 0.0).is_some() { text.to_owned() } else { String::new() }
        };
        self.signs = keys.iter().filter_map(|(code, signs)| Some((code.parse().ok()?, [0, 1, 2, 3].map(|at| sign(&signs[at]))))).collect();
    }

    /* ---------- Sizes ---------- */

    fn above(&self) -> f32 {
        if self.is_of_lock { EDGE } else { BAR }
    }

    /// Its width and height on a screen of this size.
    pub fn size(&self, [width, height]: [i32; 2]) -> [i32; 2] {
        let part = ((width as f32 - 32.0) / PARTS).clamp(24.0, 56.0);
        let row = (part * 0.88).min(height as f32 * 0.062).max(24.0);
        [(part * PARTS + 2.0 * EDGE) as i32, (row * 5.0 + self.above() + EDGE) as i32]
    }

    /// Left, top, width and height of a key on a board of this size.
    fn place(&self, [left, width]: [f32; 2], row: usize, size: [f32; 2]) -> [f32; 4] {
        let part = (size[0] - 2.0 * EDGE) / PARTS;
        let height = (size[1] - self.above() - EDGE) / 5.0;
        [EDGE + left * part + GAP / 2.0, self.above() + row as f32 * height + GAP / 2.0, width * part - GAP, height - GAP]
    }

    /// What is at this point. The gaps belong to the keys next to them, so no finger misses.
    pub fn at(&self, [x, y]: [f32; 2], size: [f32; 2]) -> Place {
        if !self.is_of_lock && y < BAR {
            return if (x - EDGE - 4.0 - CLOSE / 2.0).abs() < 14.0 { Place::Close } else { Place::Ground };
        }
        let half = GAP / 2.0;
        let is_here = |[left, top, width, height]: [f32; 4]| {
            (left - half..left + width + half).contains(&x) && (top - half..top + height + half).contains(&y)
        };
        self.keys.iter().find(|(_, across, row)| is_here(self.place(*across, *row, size))).map_or(Place::Ground, |(code, ..)| Place::Key(*code))
    }

    /* ---------- Pressing ---------- */

    /// All helpers that are held now, as bits. With the keys of a Mac, ⌘ is Ctrl for the apps, see
    /// keys.rs of the bridge.
    pub fn mods(&self) -> u32 {
        let real = |bit: u32| match bit {
            CONTROL if self.is_mac => SUPER,
            SUPER if self.is_mac => CONTROL,
            _ => bit,
        };
        HELPERS.iter().zip(self.held).filter(|(_, hold)| *hold != Hold::Off).fold(0, |bits, ((_, bit, _), _)| bits | real(*bit))
    }

    /// Caps Lock, as a bit.
    pub fn locks(&self) -> u32 {
        if self.caps { LOCK } else { 0 }
    }

    /// True for a key that writes or does something. The others only change what comes next.
    pub fn press(&mut self, code: u32) -> bool {
        if code == CAPS {
            self.caps = !self.caps;
            return false;
        }
        if let Some((_, bit, _)) = HELPERS.iter().find(|(helper, ..)| *helper == code) {
            // Both Shift keys are one.
            let same = HELPERS.iter().zip(&mut self.held).filter(|((_, other, _), _)| other == bit);
            for (_, hold) in same {
                *hold = match hold {
                    Hold::Off => Hold::Once,
                    Hold::Once => Hold::Stay,
                    Hold::Stay => Hold::Off,
                };
            }
            return false;
        }
        self.pressed = Some(code);
        code != LAYOUT
    }

    /// The finger is gone. Helpers that hold for one key are done.
    pub fn release(&mut self) {
        let was_key = self.pressed.take().is_some_and(|code| code != LAYOUT);
        if was_key {
            self.held.iter_mut().filter(|hold| **hold == Hold::Once).for_each(|hold| *hold = Hold::Off);
        }
    }

    /// What a key writes now.
    fn text(&self, code: u32) -> &str {
        let Some(signs) = self.signs.get(&code) else { return "" };
        let mods = self.mods();
        let is_letter = signs[0] != signs[1] && signs[0].to_uppercase() == signs[1];
        let shift = (mods & SHIFT != 0) != (self.caps && is_letter);
        &signs[usize::from(shift) + if mods & ALT_GR != 0 { 2 } else { 0 }]
    }

    /// The same for the password.
    pub fn sign(&self, code: u32) -> Sign {
        match code {
            BACKSPACE => Sign::Backspace,
            ENTER => Sign::Enter,
            SPACE => Sign::Letter(b' '),
            _ => self.text(code).bytes().next().map_or(Sign::Nothing, Sign::Letter),
        }
    }

    /* ---------- Drawing ---------- */

    fn colors(&self) -> &'static Colors {
        match (self.is_of_lock, self.is_dark) {
            (true, _) => &GLASS,
            (_, true) => &DARK,
            _ => &LIGHT,
        }
    }

    /// Blue as long as it is pressed or held. On the locked screen nobody may read the password from it.
    fn is_blue(&self, code: u32) -> bool {
        let is_held = HELPERS.iter().zip(self.held).any(|((helper, ..), hold)| *helper == code && hold != Hold::Off);
        is_held || (code == CAPS && self.caps) || (self.pressed == Some(code) && !self.is_of_lock)
    }

    pub fn draw(&self, canvas: &mut Canvas, fonts: &mut Fonts, scale: f32) {
        let colors = self.colors();
        let size = [canvas.width as f32 / scale, canvas.height as f32 / scale];
        let scaled = |place: [f32; 4]| place.map(|side| side * scale);
        let whole = [0.0, 0.0, canvas.width as f32, canvas.height as f32];
        canvas.round(whole, 14.0 * scale, None, |_| colors.ground);
        canvas.round(whole, 14.0 * scale, Some(scale.max(1.0) / 2.0), |_| [colors.soft[0], colors.soft[1], colors.soft[2], 0.25]);
        if !self.is_of_lock {
            canvas.round(scaled([EDGE + 4.0, (BAR - CLOSE) / 2.0 + 1.0, CLOSE, CLOSE]), CLOSE / 2.0 * scale, None, |_| [1.0, 0.37, 0.34, 1.0]);
            canvas.round(scaled([size[0] / 2.0 - 22.0, BAR / 2.0 - 1.0, 44.0, 4.0]), 2.0 * scale, None, |_| [colors.soft[0], colors.soft[1], colors.soft[2], 0.3]);
        }
        let empty = || Mask::new(canvas.width, canvas.height);
        let (mut bright, mut plain, mut soft) = (empty(), empty(), empty());
        for (code, across, row) in &self.keys {
            let place @ [left, top, width, height] = scaled(self.place(*across, *row, size));
            let is_blue = self.is_blue(*code);
            let writes = self.signs.contains_key(code) || *code == SPACE;
            let color = if is_blue { BLUE } else if writes { colors.key } else { colors.helper };
            canvas.round(place, 7.0 * scale, None, |_| color);
            let middle = [left + width / 2.0, top + height / 2.0];
            let mask = if is_blue { &mut bright } else { &mut plain };
            if let Some(turn) = [RIGHT, DOWN, LEFT, UP].iter().position(|arrow| arrow == code) {
                arrow(mask, middle, 5.0 * scale, turn);
                continue;
            }
            let word = self.word(*code);
            let (text, style, letter) = if word.is_empty() { (self.text(*code), Style::Regular, 17.0) } else { (word, Style::Regular, 12.0) };
            // A word that is too long gets smaller.
            let Some(line) = fonts.line(text, style, letter * scale, 0.0) else { continue };
            let most = width - 6.0 * scale;
            let part = if line.width > most { most / line.width } else { 1.0 };
            let Some(line) = fonts.line(text, style, letter * scale * part, 0.0) else { continue };
            // What Shift gives, when it is not just the capital letter.
            let other = self.signs.get(code).filter(|[small, large, ..]| small.to_uppercase() != *large && self.mods() == 0);
            let down = if other.is_some() { 5.0 } else { 0.0 };
            fonts.draw(&line, mask, middle[0] - line.width / 2.0, middle[1] + (letter * 0.35 * part + down) * scale);
            if let Some(line) = other.and_then(|[_, large, ..]| fonts.line(large, style, 11.0 * scale, 0.0)) {
                fonts.draw(&line, &mut soft, middle[0] - line.width / 2.0, top + 13.0 * scale);
            }
            // A line below the word of a helper that stays.
            if HELPERS.iter().zip(self.held).any(|((helper, ..), hold)| helper == code && hold == Hold::Stay) {
                canvas.round([middle[0] - 8.0 * scale, top + height - 6.0 * scale, 16.0 * scale, 2.0 * scale], scale, None, |_| white(1.0));
            }
        }
        canvas.fill(&bright, |_| white(1.0));
        canvas.fill(&plain, |_| colors.text);
        canvas.fill(&soft, |_| colors.soft);
    }

    fn word(&self, code: u32) -> &str {
        let of = |words: &[&'static str; 2]| words[usize::from(!self.is_mac)];
        if code == LAYOUT {
            return if self.layout.is_empty() { "EN" } else { &self.layout };
        }
        let helper = HELPERS.iter().find(|(helper, ..)| *helper == code).map(|(.., words)| of(words));
        helper.or_else(|| WORDS.iter().find(|(other, _)| *other == code).map(|(_, words)| of(words))).unwrap_or_default()
    }
}

/// `turn` counts quarters from an arrow to the right.
fn arrow(mask: &mut Mask, [x, y]: [f32; 2], size: f32, turn: usize) {
    let corners = [[0.8, 0.0], [-0.6, 1.0], [-0.6, -1.0]].map(|[across, down]: [f32; 2]| {
        let [across, down] = [[across, down], [-down, across], [-across, -down], [down, -across]][turn % 4];
        [x + across * size, y + down * size]
    });
    shape(mask, &corners);
}

/* ---------- The button that shows it on the locked screen ---------- */

pub const BUTTON: [i32; 2] = [52, 44];

pub fn draw_button(canvas: &mut Canvas, scale: f32, is_on: bool) {
    let scaled = |place: [f32; 4]| place.map(|side| side * scale);
    let (ground, line) = if is_on { (0.85, [0.1, 0.1, 0.12, 0.9]) } else { (0.2, white(0.95)) };
    canvas.round(scaled([4.0, 4.0, 44.0, 36.0]), 18.0 * scale, None, |_| white(ground));
    canvas.round(scaled([14.0, 14.0, 24.0, 16.0]), 3.5 * scale, Some(1.5 * scale), |_| line);
    for row in 0..2 {
        for column in 0..4 {
            canvas.round(scaled([17.5 + column as f32 * 4.8, 17.4 + row as f32 * 3.6, 2.4, 2.0]), 0.6 * scale, None, |_| line);
        }
    }
    canvas.round(scaled([20.5, 25.0, 11.0, 2.0]), scale, None, |_| line);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_row_is_as_wide_as_the_others() {
        for row in LETTERS.iter().chain([&LAST, &LAST_OF_LOCK]) {
            let width: f32 = row.iter().map(|(_, width)| width).sum();
            assert!((width - PARTS).abs() < 0.001, "{row:?}");
        }
    }

    #[test]
    fn every_password_can_be_typed() {
        let mut board = Board::of_lock();
        let codes: Vec<u32> = board.keys.iter().map(|(code, ..)| *code).collect();
        let mut typed = std::collections::BTreeSet::new();
        for shift in [false, true] {
            for code in &codes {
                if let Sign::Letter(letter) = board.sign(*code) {
                    typed.insert(letter);
                }
            }
            if !shift {
                assert!(!board.press(42));
            }
        }
        assert_eq!(typed.into_iter().collect::<Vec<_>>(), (b' '..=b'~').collect::<Vec<_>>());
        assert_eq!((board.sign(ENTER), board.sign(BACKSPACE), board.sign(42)), (Sign::Enter, Sign::Backspace, Sign::Nothing));
    }

    #[test]
    fn helpers_hold_for_one_key_or_stay() {
        let mut board = Board::of_desktop();
        assert!(!board.press(42) && board.mods() == SHIFT && board.text(16) == "Q");
        assert!(board.press(16));
        board.release();
        assert_eq!((board.mods(), board.text(16)), (0, "q"));
        // Pressed twice, also on the other side, it stays until the third time.
        board.press(42);
        board.press(54);
        board.press(16);
        board.release();
        assert_eq!(board.mods(), SHIFT);
        board.press(42);
        board.press(29);
        board.press(125);
        assert_eq!(board.mods(), CONTROL | SUPER);
        // Another layout does not use them up.
        assert!(!board.press(LAYOUT));
        board.release();
        assert_ne!(board.mods(), 0);
        // On a Mac, ⌘ and ⌃ change places for the apps.
        let mut board = Board { is_mac: true, ..Board::of_desktop() };
        board.press(125);
        assert_eq!((board.mods(), board.word(125)), (CONTROL, "command"));
    }

    #[test]
    fn caps_lock_changes_only_letters() {
        let mut board = Board::of_lock();
        board.press(CAPS);
        assert_eq!((board.text(16), board.text(2), board.locks()), ("Q", "1", LOCK));
        board.press(42);
        assert_eq!((board.text(16), board.text(2)), ("q", "!"));
    }

    #[test]
    fn a_finger_finds_the_key_below_it() {
        let board = Board::of_desktop();
        let size = board.size([1280, 800]).map(|side| side as f32);
        for (code, across, row) in &board.keys {
            let [left, top, width, height] = board.place(*across, *row, size);
            assert_eq!(board.at([left + width / 2.0, top + height / 2.0], size), Place::Key(*code));
            assert_eq!(board.at([left - 1.0, top + 1.0], size), Place::Key(*code));
        }
        assert_eq!(board.at([18.0, 12.0], size), Place::Close);
        assert_eq!(board.at([size[0] / 2.0, 12.0], size), Place::Ground);
        assert_eq!(board.at([2.0, 100.0], size), Place::Ground);
        for (width, height) in [(1024, 600), (1280, 720), (1366, 768), (3840, 2160)] {
            let [wide, high] = board.size([width, height]);
            assert!(wide < width && high < height * 2 / 5, "{wide} {high}");
        }
    }

    #[test]
    fn it_is_drawn_in_every_look() {
        let mut fonts = Fonts::new();
        let mut boards = [Board::of_lock(), Board::of_desktop(), Board::of_desktop()];
        let news = json!({ "dark": true, "mac": true, "layout": "DE", "keys": { "16": ["q", "Q", "@", "\u{e000}"], "26": ["ü", "Ü", "", ""], "x": 1 } });
        boards[2].read(&news, &mut fonts);
        assert_eq!((boards[2].text(26), boards[2].signs[&16][3].as_str(), boards[2].signs.len()), ("ü", "", 2));
        for board in &mut boards {
            board.press(42);
            board.press(42);
            for scale in [1.0, 1.5] {
                let [width, height] = board.size([1280, 800]).map(|side| (side as f32 * scale) as usize);
                let mut pixels = vec![0; width * height];
                board.draw(&mut Canvas { width, height, pixels: &mut pixels }, &mut fonts, scale);
                assert!(pixels[0] == 0 && pixels[width * height / 2] >> 24 > 60);
            }
        }
        let mut pixels = vec![0; (BUTTON[0] * BUTTON[1]) as usize];
        draw_button(&mut Canvas { width: BUTTON[0] as usize, height: BUTTON[1] as usize, pixels: &mut pixels }, 1.0, true);
        assert!(pixels.iter().any(|dot| *dot != 0));
    }
}
