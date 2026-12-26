//! Cards above all windows: messages, the small picture after a screenshot and the tools for it.
//! The shell draws what is written on them. This draws the glass below and moves them.

use crate::glass::{self, Frost, Look};
use crate::memory::{Link, Output, Papers, Sheet};
use crate::picture::Picture;
use crate::tell;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// Around the cards, for their shadow.
const PAD: f32 = 34.0;
const GAP: f32 = 8.0;
/// The most cards that are seen at once. The oldest one makes room.
const MOST: usize = 3;
/// The pill in the menu bar that a message grows out of.
const PILL: [f32; 2] = [112.0, 20.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    /// At the top, out of the middle of the menu bar.
    Center,
    /// At the top, from the right.
    Right,
    /// In the corner below, from the right.
    Corner,
    /// At the bottom, where the shell says.
    Bottom,
}

impl Place {
    pub fn read(name: &str) -> Option<Self> {
        Some(match name {
            "center" => Place::Center,
            "right" => Place::Right,
            "corner" => Place::Corner,
            "bottom" => Place::Bottom,
            _ => return None,
        })
    }
}

/// Moves like something with weight that hangs on a spring.
pub struct Spring {
    pub value: f32,
    speed: f32,
    pub target: f32,
    /// About how many seconds it takes, and how little it swings.
    response: f32,
    damping: f32,
}

impl Spring {
    pub fn new(value: f32, target: f32, response: f32, damping: f32) -> Self {
        Spring { value, speed: 0.0, target, response, damping }
    }

    pub fn step(&mut self, seconds: f32) {
        let pull = (std::f32::consts::TAU / self.response).powi(2);
        let brake = 2.0 * self.damping * std::f32::consts::TAU / self.response;
        let steps = (seconds / 0.004).ceil().max(1.0);
        for _ in 0..steps as usize {
            self.speed += (pull * (self.target - self.value) - brake * self.speed) * seconds / steps;
            self.value += self.speed * seconds / steps;
        }
        if (self.target - self.value).abs() < 0.002 && self.speed.abs() < 0.02 {
            (self.value, self.speed) = (self.target, 0.0);
        }
    }

    pub fn is_still(&self) -> bool {
        self.value == self.target && self.speed == 0.0
    }

    fn put(&mut self, value: f32) {
        (self.value, self.target, self.speed) = (value, value, 0.0);
    }
}

/// A part of a card that can be clicked, in points from its upper left corner.
#[derive(Clone)]
struct Hot {
    place: [f32; 4],
    radius: f32,
    name: String,
}

pub struct Card {
    pub id: u64,
    size: [f32; 2],
    radius: f32,
    look: Look,
    words: Picture,
    hot: Vec<Hot>,
    /// Only for the cards at the bottom.
    at: [f32; 2],
    has_close: bool,
    /// No movement, for people who do not want any.
    is_calm: bool,
    /// The file that is carried when the card is dragged into an app.
    pub file: Option<String>,
    seconds: Option<f32>,
    until: Option<Instant>,

    show: Spring,
    y: Spring,
    away: [Spring; 2],
    leaving: Option<&'static str>,
}

impl Card {
    /// What the bridge sends. The numbers come from the page, so none is taken as it is.
    pub fn read(value: &Value, words: Picture) -> Option<Self> {
        let number = |name: &str, least: f64, most: f64, usual: f64| value[name].as_f64().unwrap_or(usual).clamp(least, most) as f32;
        let numbers = |value: &Value| -> Vec<f32> {
            value.as_array().into_iter().flatten().map(|number| number.as_f64().unwrap_or(0.0).clamp(-4000.0, 4000.0) as f32).collect()
        };
        let hot = value["hot"].as_array().into_iter().flatten().take(64).filter_map(|part| {
            let list = numbers(part);
            let name = part[5].as_str()?.chars().take(80).collect();
            Some(Hot { place: list.get(..4)?.try_into().ok()?, radius: list[4], name })
        });
        let tint = numbers(&value["tint"]);
        let tint = [0, 1, 2].map(|at| tint.get(at).map_or(1.0, |part| (part / 255.0).clamp(0.0, 1.0)));
        let at = numbers(&value["at"]);
        let is_calm = value["calm"] == true;
        let size = [number("width", 8.0, 1200.0, 8.0), number("height", 8.0, 1200.0, 8.0)];
        if words.pixels.is_empty() || words.pixels.len() != words.width * words.height {
            return None;
        }
        Some(Card {
            id: value["id"].as_u64()?,
            size,
            radius: number("radius", 0.0, 200.0, 20.0),
            look: Look { tint, cover: number("cover", 0.0, 1.0, 0.6), is_dark: value["dark"] == true },
            words,
            hot: hot.collect(),
            at: [at.first().copied().unwrap_or(0.0), at.get(1).copied().unwrap_or(0.0)],
            has_close: value["close"] == true,
            is_calm,
            file: value["file"].as_str().map(str::to_owned),
            seconds: value["seconds"].as_f64().map(|seconds| seconds.clamp(0.5, 3600.0) as f32),
            until: None,
            show: if is_calm { Spring::new(0.0, 1.0, 0.2, 1.0) } else { Spring::new(0.0, 1.0, 0.42, 0.78) },
            y: Spring::new(0.0, 0.0, 0.4, 0.86),
            away: [Spring::new(0.0, 0.0, 0.35, 1.0), Spring::new(0.0, 0.0, 0.35, 1.0)],
            leaving: None,
        })
    }

    fn leave(&mut self, why: &'static str) {
        if self.leaving.is_none() {
            self.leaving = Some(why);
            self.until = None;
            self.show.target = 0.0;
            (self.show.response, self.show.damping) = (0.3, 1.0);
        }
    }

    pub fn words(&self) -> &Picture {
        &self.words
    }

    pub fn size(&self) -> [f32; 2] {
        self.size
    }

    fn is_moving(&self) -> bool {
        !self.show.is_still() || !self.y.is_still() || self.away.iter().any(|spring| !spring.is_still())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Under {
    Nothing,
    Close(u64),
    Hot(u64, usize),
    Card(u64),
}

struct Press {
    id: u64,
    under: Under,
    from: [f32; 2],
    is_drag: bool,
}

/// What only the program as a whole can do.
#[derive(PartialEq, Debug)]
pub enum Act {
    None,
    /// The card is being dragged into an app.
    Carry(u64),
}

pub struct Column {
    pub place: Place,
    pub sheet: Sheet,
    papers: Papers,
    pub cards: Vec<Card>,
    frost: Option<Frost>,
    top: f32,
    hand: Option<[f32; 2]>,
    under: Under,
    press: Option<Press>,
    wheel: [f32; 2],
    catch: Vec<[i32; 4]>,
    is_stale: bool,
    last: Instant,
}

/// Where the surface of a column lies on its display.
pub fn room(place: Place, output: &Output, first: &Value) -> [i32; 4] {
    let [wide, high] = output.size;
    let side = |name: &str, usual: i32| first[name].as_f64().map_or(usual, |side| side as i32).clamp(8, 1200);
    let (width, height) = (side("width", 360), side("height", 76));
    let pad = PAD as i32;
    let (width, height) = match place {
        Place::Center | Place::Right => (width + 2 * pad, (height + GAP as i32) * MOST as i32 + side("top", 34) + pad),
        Place::Corner => (width + 2 * pad, height + 2 * pad),
        Place::Bottom => (first["room"][0].as_i64().unwrap_or(720).clamp(100, 1600) as i32, first["room"][1].as_i64().unwrap_or(480).clamp(80, 1200) as i32),
    };
    // An even number of points gives whole dots for most sizes of the display.
    let (width, height) = ((width & !3).min(wide), (height & !3).min(high));
    match place {
        Place::Center => [(wide - width) / 2, 0, width, height],
        Place::Right => [wide - width, 0, width, height],
        Place::Corner => [wide - width, high - height, width, height],
        Place::Bottom => [(wide - width) / 2, high - height, width, height],
    }
}

impl Column {
    pub fn new(link: &Link, output: &Output, place: Place, room: [i32; 4], top: f32, behind: Option<&Picture>) -> Self {
        let sheet = Sheet::new(link, output, room, false);
        let frost = behind.map(|picture| Frost::new(picture, 34.0 * sheet.scale));
        Column {
            place, sheet, papers: Papers::default(), cards: Vec::new(), frost, top, hand: None, under: Under::Nothing,
            press: None, wheel: [0.0; 2], catch: Vec::new(), is_stale: true, last: Instant::now(),
        }
    }

    /// A card with the same number takes the place of the one before, without moving.
    pub fn add(&mut self, mut card: Card) {
        self.is_stale = true;
        card.until = card.seconds.map(|seconds| Instant::now() + Duration::from_secs_f32(seconds));
        if let Some(old) = self.cards.iter_mut().find(|old| old.id == card.id && old.leaving.is_none()) {
            std::mem::swap(&mut card.show, &mut old.show);
            std::mem::swap(&mut card.y, &mut old.y);
            *old = card;
            return;
        }
        match self.place {
            Place::Corner => self.cards.iter_mut().for_each(|old| old.leave("new")),
            Place::Bottom => {}
            _ => self.cards.iter_mut().filter(|old| old.leaving.is_none()).skip(MOST - 1).for_each(|old| old.leave("time")),
        }
        card.y.put(self.top);
        self.cards.insert(0, card);
        self.settle();
    }

    pub fn close(&mut self, id: u64, why: &'static str) {
        self.is_stale = true;
        self.cards.iter_mut().filter(|card| card.id == id).for_each(|card| card.leave(why));
        self.settle();
    }

    /// Each card below another one goes where there is room.
    fn settle(&mut self) {
        if matches!(self.place, Place::Center | Place::Right) {
            let mut y = self.top;
            for card in self.cards.iter_mut().filter(|card| card.leaving.is_none()) {
                card.y.target = y;
                y += card.size[1] + GAP;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// How long ago the last picture was drawn.
    pub fn age(&self) -> Duration {
        self.last.elapsed()
    }

    /// Where a card is just now: its place, how round it is, how much of it and of its words is seen.
    fn pose(&self, at: usize) -> ([f32; 4], f32, f32, f32) {
        let card = &self.cards[at];
        let [width, height] = card.size;
        let (wide, high) = (self.sheet.size[0] as f32, self.sheet.size[1] as f32);
        let show = card.show.value;
        let [dx, dy] = [card.away[0].value, card.away[1].value];
        let gone = 1.0 - ((dx.abs() / width).max(dy.abs() / (height + 40.0))).clamp(0.0, 1.0);
        let seen = show.clamp(0.0, 1.0);
        let (x, y) = match self.place {
            Place::Center => ((wide - width) / 2.0, card.y.value),
            Place::Right => (wide - width - 12.0, card.y.value),
            Place::Corner => (wide - width - 20.0, high - height - 20.0),
            Place::Bottom => (card.at[0], card.at[1]),
        };
        let full = [x + dx, y + dy, width, height];
        if card.is_calm {
            return (full, card.radius, seen * gone, 1.0);
        }
        match self.place {
            Place::Center if at == 0 => {
                let pill = [(wide - PILL[0]) / 2.0 + dx, 4.0, PILL[0], PILL[1]];
                let mix = |from: f32, to: f32| from + (to - from) * show;
                let place = [0, 1, 2, 3].map(|side| mix(pill[side], full[side]));
                let words = ((show - 0.45) / 0.45).clamp(0.0, 1.0);
                let cover = if card.leaving.is_some() { (show * 6.0).clamp(0.0, 1.0) } else { 1.0 };
                (place, mix(PILL[1] / 2.0, card.radius), cover * gone, words * words * (3.0 - 2.0 * words))
            }
            Place::Center => {
                let small = 0.92 + 0.08 * seen;
                let (w, h) = (width * small, height * small);
                ([full[0] + (width - w) / 2.0, full[1] + (height - h) / 2.0, w, h], card.radius, seen * gone, seen)
            }
            Place::Right | Place::Corner => {
                ([full[0] + (1.0 - show) * (width + PAD), full[1], width, height], card.radius, gone, 1.0)
            }
            Place::Bottom => ([full[0], full[1] + (1.0 - show) * 14.0, width, height], card.radius, seen, 1.0),
        }
    }

    /// True while something changes from one picture to the next.
    pub fn is_moving(&self) -> bool {
        self.is_stale || self.cards.iter().any(Card::is_moving)
    }

    /// Sends the cards away whose time is over. Returns how long until the next one.
    pub fn check_time(&mut self) -> Option<Duration> {
        let now = Instant::now();
        if self.hand.is_some() || self.press.is_some() {
            return None;
        }
        let over: Vec<u64> = self.cards.iter().filter(|card| card.until.is_some_and(|until| until <= now)).map(|card| card.id).collect();
        over.into_iter().for_each(|id| self.close(id, "time"));
        self.cards.iter().filter_map(|card| card.until).min().map(|until| until.saturating_duration_since(now))
    }

    /// Draws the next picture. Cards that have gone are told to the bridge.
    pub fn draw(&mut self, link: &Link) {
        if !self.sheet.is_ready {
            return;
        }
        let seconds = if self.is_stale && !self.cards.iter().any(Card::is_moving) { 0.0 } else { self.last.elapsed().as_secs_f32().clamp(0.004, 0.034) };
        self.last = Instant::now();
        for card in &mut self.cards {
            card.show.step(seconds);
            card.y.step(seconds);
            card.away.iter_mut().for_each(|spring| spring.step(seconds));
        }
        let mut poses: Vec<_> = (0..self.cards.len()).map(|at| self.pose(at)).collect();
        for at in (0..self.cards.len()).rev() {
            let card = &self.cards[at];
            let Some(why) = card.leaving else { continue };
            if poses[at].2 < 0.02 || card.show.value < 0.02 {
                tell(&json!({ "event": "gone", "id": card.id, "why": why }));
                self.cards.remove(at);
                poses.remove(at);
            }
        }
        let [width, height] = self.sheet.dots();
        let scale = self.sheet.scale;
        let buffer = self.papers.paint(link, width, height, |canvas| {
            for (card, (place, radius, cover, words_cover)) in self.cards.iter().zip(&poses).rev() {
                let is_under = |under: Under| match under {
                    Under::Close(id) | Under::Hot(id, _) | Under::Card(id) => id == card.id,
                    Under::Nothing => false,
                };
                let light = match self.under {
                    Under::Hot(id, at) if id == card.id => card.hot.get(at).map(|hot| (hot.place.map(|side| side * scale), hot.radius * scale)),
                    _ => None,
                };
                glass::draw(canvas, &glass::Card {
                    place: place.map(|side| side * scale),
                    radius: radius * scale,
                    scale,
                    look: card.look,
                    frost: self.frost.as_ref(),
                    cover: *cover,
                    words: &card.words,
                    words_size: card.size.map(|side| (side * scale).round()),
                    words_cover: *words_cover,
                    light,
                });
                if card.has_close && is_under(self.under) && card.leaving.is_none() {
                    let at = [(place[0] - 7.0) * scale, (place[1] - 7.0) * scale];
                    glass::draw_close(canvas, at, scale, &card.look, matches!(self.under, Under::Close(_)), *cover);
                }
            }
        });
        let Some(buffer) = buffer else { return };
        let catch: Vec<_> = self.cards.iter().zip(&poses).filter(|(card, _)| card.leaving.is_none())
            .map(|(_, ([x, y, width, height], ..))| [*x as i32 - 7, *y as i32 - 7, *width as i32 + 14, *height as i32 + 14]).collect();
        if catch != self.catch || self.cards.is_empty() {
            self.sheet.catch(link, &catch);
            self.catch = catch;
        }
        self.sheet.show(link, buffer);
        self.is_stale = false;
    }

    /* ---------- The pointer ---------- */

    fn find(&self, [x, y]: [f32; 2]) -> Under {
        for at in 0..self.cards.len() {
            let card = &self.cards[at];
            if card.leaving.is_some() {
                continue;
            }
            let [left, top, width, height] = self.pose(at).0;
            let is_in = |[a, b, w, h]: [f32; 4]| (a..a + w).contains(&x) && (b..b + h).contains(&y);
            if card.has_close && is_in([left - 7.0, top - 7.0, 20.0, 20.0]) {
                return Under::Close(card.id);
            }
            if !is_in([left, top, width, height]) {
                continue;
            }
            let hot = card.hot.iter().position(|hot| is_in([left + hot.place[0], top + hot.place[1], hot.place[2], hot.place[3]]));
            return hot.map_or(Under::Card(card.id), |hot| Under::Hot(card.id, hot));
        }
        Under::Nothing
    }

    /// The pointer came, moved or went away. A card that is looked at waits.
    pub fn point(&mut self, hand: Option<[f32; 2]>) -> Act {
        if hand.is_none() != self.hand.is_none() {
            let now = Instant::now();
            for card in self.cards.iter_mut().filter(|card| card.until.is_some()) {
                card.until = card.seconds.map(|seconds| now + Duration::from_secs_f32(if hand.is_none() { seconds.min(2.5) } else { seconds }));
            }
            self.is_stale = true;
        }
        self.hand = hand;
        let under = hand.map_or(Under::Nothing, |hand| self.find(hand));
        if under != self.under && self.press.is_none() {
            self.under = under;
            self.is_stale = true;
        }
        let (Some([x, y]), Some(press)) = (hand, &mut self.press) else { return Act::None };
        let (dx, dy) = (x - press.from[0], y - press.from[1]);
        if !press.is_drag && dx.hypot(dy) < 6.0 || self.place == Place::Bottom {
            return Act::None;
        }
        let Some(card) = self.cards.iter_mut().find(|card| card.id == press.id) else { return Act::None };
        if !press.is_drag && card.file.is_some() && dx < dy.abs() * 1.5 {
            let id = press.id;
            self.press = None;
            return Act::Carry(id);
        }
        press.is_drag = true;
        self.under = Under::Card(card.id);
        self.is_stale = true;
        // It follows the hand where it can go away, and only a little in the other directions.
        let held = |way: f32| way.signum() * way.abs().powf(0.6);
        if self.place == Place::Center {
            card.away[0].put(if dx.abs() > dy.abs() { dx } else { 0.0 });
            card.away[1].put(if dx.abs() > dy.abs() { 0.0 } else if dy < 0.0 { dy } else { held(dy) });
        } else {
            card.away[0].put(if dx > 0.0 { dx } else { held(dx) });
        }
        Act::None
    }

    pub fn click(&mut self, is_down: bool) {
        self.is_stale = true;
        if is_down {
            let (Some(from), id) = (self.hand, match self.under {
                Under::Close(id) | Under::Hot(id, _) | Under::Card(id) => id,
                Under::Nothing => return,
            }) else {
                return;
            };
            self.press = Some(Press { id, under: self.under, from, is_drag: false });
            return;
        }
        let Some(press) = self.press.take() else { return };
        if press.is_drag {
            return self.let_go(press.id);
        }
        let under = self.hand.map_or(Under::Nothing, |hand| self.find(hand));
        if under != press.under {
            return;
        }
        match under {
            Under::Close(id) => self.close(id, "closed"),
            Under::Hot(id, at) => {
                let name = self.cards.iter().find(|card| card.id == id).and_then(|card| card.hot.get(at)).map(|hot| hot.name.clone());
                tell(&json!({ "event": "click", "id": id, "name": name }));
            }
            Under::Card(id) => tell(&json!({ "event": "click", "id": id, "name": "default" })),
            Under::Nothing => {}
        }
    }

    /// After a drag the card goes away or comes back.
    fn let_go(&mut self, id: u64) {
        let is_center = self.place == Place::Center;
        let Some(card) = self.cards.iter_mut().find(|card| card.id == id) else { return };
        let [dx, dy] = [card.away[0].value, card.away[1].value];
        if dx > 60.0 || is_center && dx < -60.0 {
            card.away[0].target = dx.signum() * (card.size[0] + 40.0);
        } else if is_center && dy < -16.0 {
            card.away[1].target = -(card.size[1] + 60.0);
        } else {
            card.away.iter_mut().for_each(|spring| spring.target = 0.0);
            return;
        }
        self.sweep(id);
    }

    /// The card flies away as it was pushed, not back into the menu bar.
    fn sweep(&mut self, id: u64) {
        if let Some(card) = self.cards.iter_mut().find(|card| card.id == id) {
            card.leaving = Some("closed");
            card.until = None;
            // Only so that it ends in any case.
            card.show.response = 1.2;
        }
        self.settle();
    }

    /// Two fingers on the touchpad push a card away too.
    pub fn scroll(&mut self, axis: u32, amount: f32) {
        let (Under::Card(id) | Under::Hot(id, _)) = self.under else { return };
        if self.place == Place::Bottom || self.press.is_some() {
            return;
        }
        let sum = &mut self.wheel[(axis & 1) as usize];
        *sum += amount;
        let Some(way) = Some(*sum).filter(|sum| sum.abs() > 45.0) else { return };
        let Some(card) = self.cards.iter_mut().find(|card| card.id == id && card.leaving.is_none()) else { return };
        match (axis, self.place) {
            (1, Place::Center) => card.away[0].target = way.signum() * (card.size[0] + 40.0),
            (1, _) => card.away[0].target = card.size[0] + 60.0,
            (_, Place::Center) => card.away[1].target = -(card.size[1] + 60.0),
            _ => return,
        }
        self.wheel = [0.0; 2];
        self.is_stale = true;
        self.sweep(id);
    }

    pub fn release(&mut self, buffer: u32) {
        self.papers.release(buffer);
    }

    pub fn end(mut self, link: &Link) {
        self.papers.end(link);
        self.sheet.end(link);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(value: Value) -> Option<Card> {
        Card::read(&value, Picture { width: 2, height: 1, pixels: vec![0; 2] })
    }

    #[test]
    fn springs_come_to_rest() {
        let mut spring = Spring::new(0.0, 1.0, 0.42, 0.78);
        let mut most = 0.0f32;
        for _ in 0..200 {
            spring.step(1.0 / 60.0);
            most = most.max(spring.value);
        }
        assert!(spring.is_still() && spring.value == 1.0 && most > 1.0 && most < 1.1, "{most}");
        // A long pause between two pictures does not throw it out of the screen.
        let mut slow = Spring::new(0.0, 1.0, 0.3, 1.0);
        slow.step(5.0);
        assert!((slow.value - 1.0).abs() < 0.01);
    }

    #[test]
    fn cards_take_only_good_numbers() {
        let good = card(json!({ "id": 4, "width": 300, "height": 1e9, "tint": [255, -3], "hot": [[1, 2, 3, 4, 5, "a"], [1, 2], 7], "seconds": 0 })).unwrap();
        assert_eq!((good.size, good.hot.len(), good.look.tint), ([300.0, 1200.0], 1, [1.0, 0.0, 1.0]));
        assert_eq!(good.seconds, Some(0.5));
        assert!(card(json!({ "width": 5 })).is_none(), "it has no number");
        assert!(Card::read(&json!({ "id": 1 }), Picture { width: 9, height: 9, pixels: vec![0; 2] }).is_none());
    }

    #[test]
    fn columns_stay_on_their_display() {
        let output = Output { size: [1280, 800], ..Output::default() };
        let first = json!({ "width": 360, "height": 76, "top": 34 });
        for place in [Place::Center, Place::Right, Place::Corner, Place::Bottom] {
            let [x, y, width, height] = room(place, &output, &first);
            assert!(x >= 0 && y >= 0 && x + width <= 1280 && y + height <= 800, "{place:?}");
        }
        let small = Output { size: [300, 200], ..Output::default() };
        assert_eq!(room(Place::Center, &small, &first)[2..], [300, 200]);
    }
}
