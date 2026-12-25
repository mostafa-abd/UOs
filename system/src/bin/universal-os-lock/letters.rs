//! Writes text. The letters of the shell are inside of the program (Inter, SIL Open Font License,
//! see fonts/OFL.txt). Only a name in another script takes a font of the system.

use crate::paint::Mask;
use ab_glyph_rasterizer::{point, Point, Rasterizer};
use std::fs;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

const REGULAR: &[u8] = include_bytes!("fonts/inter-400.ttf");
const BOLD: &[u8] = include_bytes!("fonts/inter-600.ttf");
/// Only the numbers, in the shape for large sizes.
const DIGITS: &[u8] = include_bytes!("fonts/inter-digits.ttf");
const NOTO: &str = "/usr/share/fonts/truetype/noto";
const FIRST: [&str; 3] = [
    "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansArabic-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
];

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Regular = 0,
    Bold = 1,
    Digits = 2,
}

struct Glyph {
    face: usize,
    id: GlyphId,
    x: f32,
}

/// A line of text in one size, ready to be drawn.
pub struct Line {
    glyphs: Vec<Glyph>,
    size: f32,
    pub width: f32,
}

/// The three own ones, and those of the system that were needed.
pub struct Fonts(Vec<(Style, Face<'static>)>);

impl Fonts {
    pub fn new() -> Self {
        let own = [(Style::Regular, REGULAR), (Style::Bold, BOLD), (Style::Digits, DIGITS)];
        Fonts(own.map(|(style, bytes)| (style, Face::parse(bytes, 0).expect("the tests read these fonts"))).into())
    }

    /// Looks for a font that has this letter, and keeps it.
    fn find(&mut self, letter: char, style: Style) -> Option<(usize, GlyphId)> {
        let order = std::iter::once(style as usize).chain((3..self.0.len()).filter(|at| self.0[*at].0 == style));
        for face in order {
            if let Some(id) = self.0[face].1.glyph_index(letter) {
                return Some((face, id));
            }
        }
        if letter.is_ascii() || letter.is_control() {
            return None;
        }
        let others = fs::read_dir(NOTO).into_iter().flatten().flatten().map(|entry| entry.path().to_string_lossy().into_owned());
        let others = others.filter(|path| path.contains("/NotoSans") && path.ends_with("-Bold.ttf"));
        let bold: Vec<String> = FIRST.iter().map(|path| (*path).to_owned()).chain(others).collect();
        // Better a bold letter than none.
        let light = bold.iter().filter(|_| style == Style::Regular).map(|path| path.replace("-Bold", "-Regular"));
        for path in light.chain(bold.iter().cloned()) {
            let Ok(bytes) = fs::read(path) else { continue };
            let has_letter = Face::parse(&bytes, 0).is_ok_and(|face| face.glyph_index(letter).is_some());
            if !has_letter {
                continue;
            }
            // Kept until the program ends, and there is hardly ever more than one.
            let face = Face::parse(bytes.leak(), 0).ok()?;
            let id = face.glyph_index(letter)?;
            self.0.push((style, face));
            return Some((self.0.len() - 1, id));
        }
        None
    }

    /// Nothing when a letter is in no font. `spacing` is a part of the size.
    pub fn line(&mut self, text: &str, style: Style, size: f32, spacing: f32) -> Option<Line> {
        let mut line = Line { glyphs: Vec::new(), size, width: 0.0 };
        for letter in text.chars() {
            let (face, id) = self.find(letter, style)?;
            line.glyphs.push(Glyph { face, id, x: line.width });
            let font = &self.0[face].1;
            let advance = f32::from(font.glyph_hor_advance(id).unwrap_or(0)) / f32::from(font.units_per_em());
            line.width += (advance + spacing) * size;
        }
        Some(line)
    }

    pub fn draw(&self, line: &Line, mask: &mut Mask, x: f32, baseline: f32) {
        for glyph in &line.glyphs {
            let face = &self.0[glyph.face].1;
            let scale = line.size / f32::from(face.units_per_em());
            let Some(bounds) = face.glyph_bounding_box(glyph.id) else { continue };
            let left = (x + glyph.x + f32::from(bounds.x_min) * scale).floor() - 1.0;
            let top = (baseline - f32::from(bounds.y_max) * scale).floor() - 1.0;
            let width = (f32::from(bounds.width()) * scale).ceil() as usize + 3;
            let height = (f32::from(bounds.height()) * scale).ceil() as usize + 3;
            let mut pen = Pen {
                raster: Rasterizer::new(width, height),
                scale,
                x: x + glyph.x - left,
                y: baseline - top,
                start: point(0.0, 0.0),
                last: point(0.0, 0.0),
            };
            face.outline_glyph(glyph.id, &mut pen);
            pen.raster.for_each_pixel_2d(|column, row, cover| mask.add(left as i32 + column as i32, top as i32 + row as i32, cover));
        }
    }
}

struct Pen {
    raster: Rasterizer,
    scale: f32,
    x: f32,
    y: f32,
    start: Point,
    last: Point,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Point {
        point(self.x + x * self.scale, self.y - y * self.scale)
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = self.at(x, y);
        self.last = self.start;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.at(x, y);
        self.raster.draw_line(self.last, to);
        self.last = to;
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let to = self.at(x, y);
        self.raster.draw_quad(self.last, self.at(x1, y1), to);
        self.last = to;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let to = self.at(x, y);
        self.raster.draw_cubic(self.last, self.at(x1, y1), self.at(x2, y2), to);
        self.last = to;
    }
    fn close(&mut self) {
        self.raster.draw_line(self.last, self.start);
        self.last = self.start;
    }
}

/// Fills a shape with straight sides, such as an arrow.
pub fn shape(mask: &mut Mask, corners: &[[f32; 2]]) {
    let least = |at: usize| corners.iter().map(|corner| corner[at]).fold(f32::MAX, f32::min).floor() - 1.0;
    let most = |at: usize| corners.iter().map(|corner| corner[at]).fold(f32::MIN, f32::max).ceil() + 1.0;
    let (left, top) = (least(0), least(1));
    let mut raster = Rasterizer::new((most(0) - left) as usize, (most(1) - top) as usize);
    let at = |[x, y]: [f32; 2]| point(x - left, y - top);
    for (from, to) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        raster.draw_line(at(*from), at(*to));
    }
    raster.for_each_pixel_2d(|column, row, cover| mask.add(left as i32 + column as i32, top as i32 + row as i32, cover));
}

/* ---------- Arabic and Hebrew ---------- */

/// How many shapes each letter has, from U+0621 and from U+0641. The shapes follow each other in
/// Unicode: alone, at the end, at the beginning, in the middle.
const SHAPES: [(u32, &[u8]); 2] =
    [(0x621, b"12222424244444222244444444"), (0x641, b"4444444224")];
/// Letters of Persian and Urdu: the letter, its first shape, how many there are.
const MORE_SHAPES: [(u32, u32, u8); 6] =
    [(0x67e, 0xfb56, 4), (0x686, 0xfb7a, 4), (0x698, 0xfb8a, 2), (0x6a9, 0xfb8e, 4), (0x6af, 0xfb92, 4), (0x6cc, 0xfbfc, 4)];
const LAM: char = '\u{644}';

/// The first shape of an Arabic letter, and how many it has.
fn shapes(letter: char) -> Option<(u32, u8)> {
    let code = letter as u32;
    let mut first = 0xfe80;
    for (start, counts) in SHAPES {
        for (at, count) in counts.iter().enumerate() {
            let count = count - b'0';
            if code == start + at as u32 {
                return Some((first, count));
            }
            first += u32::from(count);
        }
    }
    MORE_SHAPES.iter().find(|(other, ..)| *other == code).map(|(_, first, count)| (*first, *count))
}

/// An "alef" after a "lam" becomes one letter with it.
fn with_lam(letter: char) -> Option<u32> {
    Some(match letter {
        '\u{622}' => 0xfef5,
        '\u{623}' => 0xfef7,
        '\u{625}' => 0xfef9,
        '\u{627}' => 0xfefb,
        _ => return None,
    })
}

/// Joins the letters of Arabic words. The marks for short vowels are left out.
fn join(text: &str) -> Vec<char> {
    let is_mark = |letter: &char| ('\u{64b}'..='\u{65f}').contains(letter) || *letter == '\u{670}';
    let letters: Vec<char> = text.chars().filter(|letter| !is_mark(letter)).collect();
    // Only letters with four shapes hold on to the next one. The long line holds both.
    let joins_next = |letter: char| letter == '\u{640}' || shapes(letter).is_some_and(|(_, count)| count == 4);
    let joins_last = |letter: char| letter == '\u{640}' || shapes(letter).is_some_and(|(_, count)| count > 1);
    let mut joined = Vec::new();
    let mut at = 0;
    while at < letters.len() {
        let letter = letters[at];
        let next = letters.get(at + 1).copied();
        let after_joined = at > 0 && joins_next(letters[at - 1]);
        if let (LAM, Some(first)) = (letter, next.and_then(with_lam)) {
            joined.extend(char::from_u32(first + u32::from(after_joined)));
            at += 2;
            continue;
        }
        let shape = match shapes(letter) {
            None => letter as u32,
            Some((first, count)) => {
                let before_joined = count == 4 && next.is_some_and(joins_last);
                first + u32::from(after_joined && count > 1) + 2 * u32::from(before_joined)
            }
        };
        joined.extend(char::from_u32(shape));
        at += 1;
    }
    joined
}

fn is_from_right(letter: char) -> bool {
    matches!(letter as u32, 0x590..=0x6ff | 0xfb1d..=0xfdff | 0xfe70..=0xfefc)
}

/// The letters of a name in the order in which they stand from left to right. Nothing for a
/// script whose letters change in ways that this does not know.
pub fn arrange(text: &str) -> Option<String> {
    let is_known = |letter: char| {
        matches!(letter as u32, 0x20..=0x2ff | 0x370..=0x66f | 0x670..=0x6ff | 0x10a0..=0x10ff | 0x1e00..=0x206f
            | 0x2e80..=0x9fff | 0xac00..=0xd7a3)
    };
    if !text.chars().all(is_known) {
        return None;
    }
    let letters = join(text);
    // Signs and spaces go with the letters before and after them, if those agree.
    let strong = |letter: &char| (is_from_right(*letter) || letter.is_alphanumeric()).then(|| is_from_right(*letter));
    // A number at the beginning does not say where the line begins.
    let base = letters.iter().filter(|letter| !letter.is_numeric()).find_map(strong).unwrap_or(false);
    let mut runs: Vec<(bool, Vec<char>)> = Vec::new();
    for (at, letter) in letters.iter().enumerate() {
        let side = strong(letter).unwrap_or_else(|| {
            let before = letters[..at].iter().rev().find_map(strong).unwrap_or(base);
            let after = letters[at..].iter().find_map(strong).unwrap_or(base);
            if before == after { before } else { base }
        });
        match runs.last_mut() {
            Some((last, run)) if *last == side => run.push(*letter),
            _ => runs.push((side, vec![*letter])),
        }
    }
    for (from_right, run) in &mut runs {
        if *from_right {
            run.reverse();
            for letter in run {
                *letter = match *letter {
                    '(' => ')',
                    ')' => '(',
                    other => other,
                };
            }
        }
    }
    if base {
        runs.reverse();
    }
    Some(runs.into_iter().flat_map(|(_, run)| run).collect())
}

/// Two letters for the picture of the user, as in the shell.
pub fn initials(name: &str) -> String {
    let first = name.split_whitespace().filter_map(|word| word.chars().next()).take(2);
    let initials: String = first.flat_map(char::to_uppercase).collect();
    if initials.is_empty() { "U".into() } else { initials }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_own_fonts_have_what_the_screen_says() {
        let mut fonts = Fonts::new();
        for style in [Style::Regular, Style::Bold] {
            let text: String = (' '..='~').chain("éüßñçİ·…’".chars().filter(|letter| *letter != 'İ')).collect();
            let line = fonts.line(&text, style, 20.0, 0.0).unwrap();
            assert!(line.width > 700.0 && line.glyphs.iter().all(|glyph| glyph.face == style as usize));
        }
        assert!(fonts.line("0123456789:", Style::Digits, 100.0, -0.035).is_some());
        let line = fonts.line("I", Style::Bold, 100.0, 0.0).unwrap();
        let mut mask = Mask::new(100, 100);
        fonts.draw(&line, &mut mask, 10.0, 90.0);
        // The letter is a bar in the middle of its place, and stands on the line.
        let middle = 10 + (line.width / 2.0) as usize;
        assert!(mask.at(middle, 60) == 255 && mask.at(middle, 95) == 0 && mask.at(5, 60) == 0);
    }

    #[test]
    fn arabic_letters_hold_each_other() {
        // Mona: at the beginning, in the middle, at the end.
        assert_eq!(join("منى"), ['\u{fee3}', '\u{fee8}', '\u{fef0}']);
        // Adel: "alef" and "dal" do not hold the next letter.
        assert_eq!(join("عادل"), ['\u{fecb}', '\u{fe8e}', '\u{fea9}', '\u{fedd}']);
        assert_eq!(join("لا"), ['\u{fefb}']);
        assert_eq!(join("علاء"), ['\u{fecb}', '\u{fefc}', '\u{fe80}']);
        assert_eq!(join("مُنى"), join("منى"));
        assert_eq!(join("Mona"), ['M', 'o', 'n', 'a']);
        assert_eq!((shapes('ي'), shapes('غ'), shapes('ف')), (Some((0xfef1, 4)), Some((0xfecd, 4)), Some((0xfed1, 4))));
    }

    #[test]
    fn names_are_put_in_the_order_of_the_screen() {
        assert_eq!(arrange("Mona Adel").unwrap(), "Mona Adel");
        assert_eq!(arrange("אבג דה").unwrap(), "הד גבא");
        assert_eq!(arrange("אב Ann Lee").unwrap(), "Ann Lee בא");
        assert_eq!(arrange("Ann אב גד").unwrap(), "Ann דג בא");
        assert_eq!(arrange("12 אב").unwrap(), "בא 12");
        assert_eq!(arrange("אב (גד)").unwrap(), "(דג) בא");
        assert_eq!(arrange("אב 25 גד").unwrap(), "דג 25 בא");
        assert_eq!(arrange("मोना"), None);
        assert_eq!(arrange("").unwrap(), "");
    }

    #[test]
    fn initials_are_those_of_the_shell() {
        assert_eq!(initials("Mona Adel Samir"), "MA");
        assert_eq!(initials(" zoë "), "Z");
        assert_eq!(initials("  "), "U");
    }
}
