//! The people who can sign in: a row with a circle for each, above the form. The one who is chosen
//! is the one the form asks for the password.

use crate::letters::{Fonts, Style};
use crate::look::read_picture;
use crate::paint::{white, Canvas, Mask};
use crate::people::{face_file, FIRST, GUEST};
use serde_json::Value;

/// Width and height of the whole row. The keeper allows eight accounts and the guest.
pub const ROW: [i32; 2] = [792, 112];
const STEP: f32 = 88.0;
const CIRCLE: f32 = 52.0;
const ABOVE: f32 = 10.0;
const FACE_SIDE: usize = 96;

/// Where the row stands on a screen of this size.
pub fn place(width: i32, height: i32) -> [i32; 2] {
    [(width - ROW[0]) / 2, (height as f32 * 0.52) as i32]
}

#[derive(Default)]
pub struct Face {
    pub user: String,
    pub name: String,
    initials: String,
    uid: u32,
    /// Whether a PIN opens the desktop too.
    pub has_pin: bool,
    picture: Option<Vec<u32>>,
}

/// The same colours as in System Settings, see art/icons.js. The hue goes from 0 to 360.
fn color(hue: f32, light: f32) -> [f32; 4] {
    let strength = 0.42 * light.min(1.0 - light);
    let part = |shift: f32| {
        let k = (shift + hue / 30.0) % 12.0;
        light - strength * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    [part(0.0), part(8.0), part(4.0), 1.0]
}

/// Everybody has another colour. The same rule is in shell/src/shell/account.js.
pub fn hue(uid: u32) -> f32 {
    ((140 + uid.saturating_sub(FIRST) * 67) % 360) as f32
}

impl Face {
    pub fn new(user: &str, name: String, initials: String, uid: u32) -> Self {
        let picture = std::fs::read(face_file(user)).ok().and_then(|bytes| read_picture(&bytes));
        let picture = picture.filter(|(width, height, _)| (*width, *height) == (FACE_SIDE, FACE_SIDE)).map(|(_, _, dots)| dots);
        Face { user: user.to_owned(), name, initials, uid, has_pin: false, picture }
    }

    pub fn is_guest(&self) -> bool {
        self.uid == GUEST
    }

    /// Draws the circle: from the left, from the top, and how wide.
    pub fn draw(&self, canvas: &mut Canvas, fonts: &mut Fonts, [x, y, size]: [f32; 3]) {
        if let Some(picture) = &self.picture {
            return canvas.picture([x, y, size], picture, FACE_SIDE);
        }
        let (top, bottom) = (color(hue(self.uid), 0.62), color(hue(self.uid), 0.42));
        canvas.round([x, y, size, size], size / 2.0, None, |part| {
            [0, 1, 2, 3].map(|at: usize| top[at] + (bottom[at] - top[at]) * part)
        });
        if let Some(line) = fonts.line(&self.initials, Style::Bold, size * 0.346, 0.0) {
            let mut letters = Mask::new(canvas.width, canvas.height);
            fonts.draw(&line, &mut letters, x + (size - line.width) / 2.0, y + size * 0.625);
            canvas.fill(&letters, |_| white(1.0));
        }
    }
}

pub struct Crowd {
    /// Never empty. The first is the person whose desktop this is.
    faces: Vec<Face>,
    chosen: usize,
}

impl Default for Crowd {
    fn default() -> Self {
        Crowd { faces: vec![Face::default()], chosen: 0 }
    }
}

impl Crowd {
    /// Reads the answer of the keeper. `face` makes one from what is known about a person.
    pub fn read(state: &Value, mut face: impl FnMut(&Value) -> Face) -> Self {
        let mut faces = vec![face(state)];
        for person in state["people"].as_array().into_iter().flatten().filter(|person| person["user"] != state["user"]) {
            faces.push(face(person));
        }
        faces.truncate((ROW[0] as f32 / STEP) as usize);
        Crowd { faces, chosen: 0 }
    }

    pub fn is_several(&self) -> bool {
        self.faces.len() > 1
    }

    pub fn chosen(&self) -> &Face {
        &self.faces[self.chosen]
    }

    pub fn choose(&mut self, at: usize) {
        self.chosen = at.min(self.faces.len() - 1);
    }

    pub fn next(&self, back: bool) -> usize {
        let count = self.faces.len();
        (self.chosen + if back { count - 1 } else { 1 }) % count
    }

    fn left(&self) -> f32 {
        (ROW[0] as f32 - STEP * self.faces.len() as f32) / 2.0
    }

    /// Who stands at this place, counted from the left side of the row.
    pub fn at(&self, x: f32) -> Option<usize> {
        let at = (x - self.left()) / STEP;
        (at >= 0.0 && (at as usize) < self.faces.len()).then_some(at as usize)
    }

    pub fn draw(&self, canvas: &mut Canvas, fonts: &mut Fonts, scale: f32) {
        for (at, face) in self.faces.iter().enumerate() {
            let x = self.left() + STEP * at as f32 + (STEP - CIRCLE) / 2.0;
            let is_chosen = at == self.chosen;
            if is_chosen {
                let ring = [x - 4.0, ABOVE - 4.0, CIRCLE + 8.0, CIRCLE + 8.0].map(|side| side * scale);
                canvas.round(ring, ring[2] / 2.0, Some(2.0 * scale), |_| white(0.95));
            }
            face.draw(canvas, fonts, [x, ABOVE, CIRCLE].map(|side| side * scale));
            // A name that is too long gets smaller, down to a size that can still be read.
            let size = 12.0 * scale;
            let Some(line) = fonts.line(&face.name, Style::Bold, size, 0.0) else { continue };
            let most = (STEP - 6.0) * scale;
            let first = face.name.split(' ').next().unwrap_or_default();
            let line = if line.width <= most { Some(line) } else { fonts.line(first, Style::Bold, size, 0.0) };
            let line = line.and_then(|line| {
                if line.width <= most { Some(line) } else { fonts.line(first, Style::Bold, (size * most / line.width).max(8.0 * scale), 0.0) }
            });
            let Some(line) = line else { continue };
            let mut letters = Mask::new(canvas.width, canvas.height);
            fonts.draw(&line, &mut letters, x * scale + (CIRCLE * scale - line.width) / 2.0, (ABOVE + CIRCLE + 22.0) * scale);
            let mut shadow = Mask::new(canvas.width, canvas.height);
            shadow.lay(&letters, scale as usize);
            shadow.blur((4.0 * scale) as usize);
            canvas.fill(&shadow, |_| [0.0, 0.0, 0.0, 0.6]);
            canvas.fill(&letters, |_| white(if is_chosen { 1.0 } else { 0.8 }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn crowd(count: u32) -> Crowd {
        let people: Vec<Value> = (0..count).map(|at| json!({ "user": format!("a{at}"), "name": format!("Person {at}"), "uid": 1000 + at })).collect();
        let mut state = people[1].clone();
        state["people"] = people.into();
        Crowd::read(&state, |about| {
            Face::new(about["user"].as_str().unwrap(), about["name"].as_str().unwrap().into(), "P".into(), about["uid"].as_u64().unwrap() as u32)
        })
    }

    #[test]
    fn the_own_person_comes_first_and_everybody_can_be_chosen() {
        let mut crowd = crowd(3);
        assert_eq!(crowd.faces.iter().map(|face| face.user.as_str()).collect::<Vec<_>>(), ["a1", "a0", "a2"]);
        assert_eq!((crowd.next(false), crowd.next(true)), (1, 2));
        crowd.choose(2);
        assert_eq!((crowd.chosen().user.as_str(), crowd.next(false)), ("a2", 0));
        let middle = ROW[0] as f32 / 2.0;
        assert_eq!([middle - STEP, middle, middle + STEP].map(|x| crowd.at(x)), [Some(0), Some(1), Some(2)]);
        assert_eq!([0.0, ROW[0] as f32 - 1.0].map(|x| crowd.at(x)), [None, None]);
        assert!(!Crowd::default().is_several() && Crowd::default().next(true) == 0);
    }

    #[test]
    fn a_row_fits_in_every_size() {
        let mut fonts = Fonts::new();
        for scale in [1.0, 1.25, 2.0] {
            let [width, height] = ROW.map(|side| (side as f32 * scale).round() as usize);
            let mut pixels = vec![0; width * height];
            crowd(9).draw(&mut Canvas { width, height, pixels: &mut pixels }, &mut fonts, scale);
            assert!(pixels.iter().any(|dot| *dot > 0xf000_0000));
            assert!(pixels[(height - 1) * width..].iter().all(|dot| *dot == 0));
        }
    }

    #[test]
    fn the_first_person_is_green_as_before() {
        let [red, green, blue, _] = color(hue(FIRST), 0.62);
        assert!((red - 0.460).abs() < 0.002 && (green - 0.780).abs() < 0.002 && (blue - 0.567).abs() < 0.002);
        assert_ne!(hue(1001), hue(1002));
    }
}
