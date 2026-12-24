//! Lies over all displays while the user chooses what to take a picture of: an area, a window or a
//! whole display. Only small surfaces are drawn, and the compositor stretches them, because a
//! large one would be too much for a computer without a graphics card.

use crate::letters::{Fonts, Style};
use crate::memory::{Buffer, Link, Papers, Sheet};
use crate::paint::{white, Canvas, Mask};
use crate::tell;
use crate::wayland::Arg::{New, Number};
use serde_json::{json, Value};

const ESCAPE: u32 = 1;
const ENTER: [u32; 2] = [28, 96];
const SPACE: u32 = 57;

/// Shapes of the pointer in cursor-shape-v1.
pub const ARROW: u32 = 1;
const CROSS: u32 = 8;
const MOVE: u32 = 13;
/// For the handles, from the upper left corner around.
const HANDLES: [u32; 8] = [21, 19, 20, 25, 23, 22, 24, 18];
const SMALLEST: i32 = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// Pulls an area once. That is the choice.
    Quick,
    /// Pulls and changes an area until the tools say what to do with it.
    Area,
    Window,
    Screen,
    /// Nothing can be chosen. A frame shows which area is being recorded.
    Frame,
}

impl Mode {
    pub fn read(name: &str) -> Option<Self> {
        Some(match name {
            "quick" => Mode::Quick,
            "area" => Mode::Area,
            "window" => Mode::Window,
            "screen" => Mode::Screen,
            "frame" => Mode::Frame,
            _ => return None,
        })
    }
}

/// A small surface on a sheet, stretched to any size.
struct Block {
    surface: u32,
    place: u32,
    view: u32,
    shown: Option<(u32, [i32; 4])>,
}

impl Block {
    fn new(link: &Link, parent: u32) -> Self {
        let surface = link.make(link.offers.compositor, 0);
        let place = link.wayland.send(link.offers.subcompositor, 1, &[New, Number(surface), Number(parent)]);
        let view = link.wayland.send(link.offers.viewporter, 1, &[New, Number(surface)]);
        // Clicks go to the sheet below.
        let region = link.make(link.offers.compositor, 1);
        link.send(surface, 5, &[region]);
        link.send(region, 0, &[]);
        Block { surface, place, view, shown: None }
    }

    /// It changes on the screen together with the sheet.
    fn put(&mut self, link: &Link, buffer: u32, place: [i32; 4]) {
        let [x, y, width, height] = place;
        if width < 1 || height < 1 {
            return self.hide(link);
        }
        if self.shown == Some((buffer, place)) {
            return;
        }
        self.shown = Some((buffer, place));
        link.send(self.place, 1, &[x as u32, y as u32]);
        link.send(self.view, 2, &[width as u32, height as u32]);
        link.send(self.surface, 1, &[buffer, 0, 0]);
        link.send(self.surface, 9, &[0, 0, 4096, 4096]);
        link.send(self.surface, 6, &[]);
    }

    /// Takes only the middle of a plain buffer, because the compositor mixes black into its edge.
    fn plain(&self, link: &Link) {
        link.send(self.view, 1, &[2 * 256, 2 * 256, 4 * 256, 4 * 256]);
    }

    fn hide(&mut self, link: &Link) {
        if self.shown.take().is_some() {
            link.send(self.surface, 1, &[0, 0, 0]);
            link.send(self.surface, 6, &[]);
        }
    }

    fn end(&self, link: &Link) {
        for object in [self.view, self.place, self.surface] {
            link.send(object, 0, &[]);
        }
    }
}

/// The surfaces on one display.
struct View {
    sheet: Sheet,
    dims: [Block; 4],
    fill: Block,
    lines: [Block; 4],
    handles: [Block; 8],
    label: Block,
    papers: Papers,
    is_shown: bool,
}

/// What the hand does while the button is down.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pull {
    New([i32; 2]),
    /// The place of the hand in the area.
    Move([i32; 2]),
    /// The side that stays, where it is, per direction. Nothing for a side that does not change.
    Size([Option<i32>; 2]),
}

struct Colors {
    clear: Buffer,
    dim: Buffer,
    fill: Buffer,
    line: Buffer,
    red: Buffer,
    handle: Buffer,
    camera: Buffer,
}

pub struct Stage {
    pub mode: Mode,
    views: Vec<View>,
    colors: Colors,
    /// The chosen area in points of the desktop, and the number of the display it is on.
    area: Option<[i32; 4]>,
    output: u32,
    hand: [i32; 2],
    pull: Option<Pull>,
    is_space_down: bool,
    is_stale: bool,
    camera: u32,
}

/// An area between two points, however they lie.
fn between([a, b]: [i32; 2], [x, y]: [i32; 2]) -> [i32; 4] {
    [a.min(x), b.min(y), (a - x).abs(), (b - y).abs()]
}

/// The area inside of a display. With `moves` its size stays.
pub fn inside([x, y, width, height]: [i32; 4], [left, top, wide, high]: [i32; 4], moves: bool) -> [i32; 4] {
    if moves {
        let (width, height) = (width.min(wide), height.min(high));
        return [x.clamp(left, left + wide - width), y.clamp(top, top + high - height), width, height];
    }
    let (a, b) = (x.clamp(left, left + wide), y.clamp(top, top + high));
    [a, b, (x + width).clamp(a, left + wide) - a, (y + height).clamp(b, top + high) - b]
}

/// The middle of the eight handles, from the upper left corner around.
fn handles([x, y, width, height]: [i32; 4]) -> [[i32; 2]; 8] {
    let (middle_x, middle_y, right, bottom) = (x + width / 2, y + height / 2, x + width, y + height);
    [[x, y], [middle_x, y], [right, y], [right, middle_y], [right, bottom], [middle_x, bottom], [x, bottom], [x, middle_y]]
}

fn camera(canvas: &mut Canvas) {
    let (light, dark) = (|_: f32| white(0.95), |_: f32| [0.1, 0.1, 0.12, 0.92]);
    let body = |canvas: &mut Canvas, inset: f32, color: &dyn Fn(f32) -> [f32; 4]| {
        canvas.round([9.0 + inset, 2.0 + inset, 12.0 - 2.0 * inset, 10.0], 3.0 - inset * 0.5, None, color);
        canvas.round([1.0 + inset, 6.0 + inset, 28.0 - 2.0 * inset, 19.0 - 2.0 * inset], 5.0 - inset * 0.5, None, color);
    };
    body(canvas, 0.0, &light);
    body(canvas, 1.6, &dark);
    canvas.round([9.5, 10.0, 11.0, 11.0], 5.5, None, light);
    canvas.round([11.5, 12.0, 7.0, 7.0], 3.5, None, dark);
}

impl Stage {
    pub fn new(link: &Link, mode: Mode, area: Option<[i32; 4]>) -> std::io::Result<Self> {
        let picture = |width: usize, height: usize, draw: &dyn Fn(&mut Canvas)| -> std::io::Result<Buffer> {
            let mut buffer = Buffer::new(link, width, height, crate::memory::CLEAR)?;
            let pixels = buffer.pixels();
            draw(&mut Canvas { width, height, pixels });
            Ok(buffer)
        };
        let colors = Colors {
            clear: Buffer::plain(link, 0)?,
            dim: Buffer::plain(link, 0x5900_0000)?,
            fill: Buffer::plain(link, 0x2e2e_2e2e)?,
            line: Buffer::plain(link, 0xffff_ffff)?,
            red: Buffer::plain(link, 0xffff_3b30)?,
            handle: picture(28, 28, &|canvas| {
                canvas.round([2.0, 3.0, 24.0, 24.0], 12.0, None, |_| [0.0, 0.0, 0.0, 0.3]);
                canvas.round([4.0, 4.0, 20.0, 20.0], 10.0, None, |_| white(1.0));
            })?,
            camera: picture(30, 27, &camera)?,
        };
        let keys = mode != Mode::Frame;
        let views = link.outputs.iter().map(|output| {
            let sheet = Sheet::new(link, output, [0, 0, output.size[0], output.size[1]], keys);
            let block = || Block::new(link, sheet.surface);
            let plain = || {
                let block = block();
                block.plain(link);
                block
            };
            let view = View {
                dims: [plain(), plain(), plain(), plain()],
                fill: plain(),
                lines: [plain(), plain(), plain(), plain()],
                handles: std::array::from_fn(|_| block()),
                label: block(),
                papers: Papers::default(),
                is_shown: false,
                sheet,
            };
            if mode == Mode::Frame {
                view.sheet.catch(link, &[]);
            }
            view
        });
        let mut stage = Stage {
            mode, views: views.collect(), colors, area: None, output: 0, hand: [i32::MIN / 2; 2], pull: None, is_space_down: false,
            is_stale: true, camera: link.make(link.offers.compositor, 0),
        };
        stage.set(link, mode, area);
        Ok(stage)
    }

    /// The tools chose another way, or the area of the last time is shown again.
    pub fn set(&mut self, link: &Link, mode: Mode, area: Option<[i32; 4]>) {
        self.mode = mode;
        self.pull = None;
        self.is_stale = true;
        if let Some(area) = area {
            let middle = [area[0] + area[2] / 2, area[1] + area[3] / 2];
            // A display that was there the last time can be gone.
            if let Some(output) = link.output_at(middle[0], middle[1]).or(link.outputs.first()) {
                let place = [output.place[0], output.place[1], output.size[0], output.size[1]];
                self.output = output.global;
                self.area = Some(inside(area, place, true));
            }
        }
    }

    fn view(&self, surface: u32) -> Option<&View> {
        self.views.iter().find(|view| view.sheet.surface == surface)
    }

    pub fn owns(&self, surface: u32) -> bool {
        self.view(surface).is_some()
    }

    pub fn configured(&mut self, link: &Link, layer: u32, serial: u32) -> bool {
        let Some(view) = self.views.iter_mut().find(|view| view.sheet.layer == layer) else { return false };
        view.sheet.configured(link, serial);
        self.is_stale = true;
        true
    }

    pub fn release(&mut self, buffer: u32) {
        self.views.iter_mut().for_each(|view| view.papers.release(buffer));
    }

    pub fn is_stale(&self) -> bool {
        self.is_stale
    }

    /// Brings all surfaces to what is chosen now.
    pub fn draw(&mut self, link: &Link, fonts: &mut Fonts) {
        self.is_stale = false;
        for view in self.views.iter_mut().filter(|view| view.sheet.is_ready) {
            let Some(output) = link.outputs.iter().find(|output| output.global == view.sheet.output) else { continue };
            let [left, top] = output.place;
            let [wide, high] = output.size;
            let area = self.area.filter(|_| self.output == output.global && matches!(self.mode, Mode::Quick | Mode::Area | Mode::Frame));
            let is_mine = (left..left + wide).contains(&self.hand[0]) && (top..top + high).contains(&self.hand[1]);
            if !view.is_shown {
                view.is_shown = true;
                // Nothing to see, but it takes the clicks.
                link.send(view.sheet.view, 1, &[2 * 256, 2 * 256, 4 * 256, 4 * 256]);
                link.send(view.sheet.view, 2, &[wide as u32, high as u32]);
                link.send(view.sheet.surface, 1, &[self.colors.clear.id, 0, 0]);
                link.send(view.sheet.surface, 9, &[0, 0, 8, 8]);
            }
            let [x, y, width, height] = area.map_or([0, 0, 0, 0], |[x, y, width, height]| [x - left, y - top, width, height]);
            let dims = if self.mode != Mode::Area {
                [[0; 4]; 4]
            } else if area.is_none() {
                [[0, 0, wide, high], [0; 4], [0; 4], [0; 4]]
            } else {
                [[0, 0, wide, y], [0, y + height, wide, high - y - height], [0, y, x, height], [x + width, y, wide - x - width, height]]
            };
            for (block, place) in view.dims.iter_mut().zip(dims) {
                block.put(link, self.colors.dim.id, place);
            }
            let fill = match self.mode {
                Mode::Quick => [x, y, width, height],
                Mode::Screen if is_mine => [0, 0, wide, high],
                _ => [0; 4],
            };
            view.fill.put(link, self.colors.fill.id, fill);
            // Outside of the area, so a recording of the area does not hold it.
            let thick = if self.mode == Mode::Frame { 2 } else { 1 };
            let color = if self.mode == Mode::Frame { self.colors.red.id } else { self.colors.line.id };
            let lines = if area.is_none() {
                [[0; 4]; 4]
            } else {
                let (wide, high) = (width + 2 * thick, height + 2 * thick);
                [[x - thick, y - thick, wide, thick], [x - thick, y + height, wide, thick], [x - thick, y, thick, high - 2 * thick], [x + width, y, thick, high - 2 * thick]]
            };
            for (block, place) in view.lines.iter_mut().zip(lines) {
                block.put(link, color, place);
            }
            let has_handles = area.is_some() && self.mode == Mode::Area && !matches!(self.pull, Some(Pull::New(_)));
            for (block, [x, y]) in view.handles.iter_mut().zip(handles([x, y, width, height])) {
                block.put(link, self.colors.handle.id, if has_handles { [x - 7, y - 7, 14, 14] } else { [0; 4] });
            }
            let words = match (self.mode, self.pull) {
                (Mode::Quick, Some(_)) | (Mode::Area, Some(Pull::New(_) | Pull::Size(_))) if area.is_some() => format!("{width} × {height}"),
                (Mode::Quick, None) if is_mine => format!("{}, {}", self.hand[0] - left, self.hand[1] - top),
                _ => String::new(),
            };
            write_label(link, view, fonts, &words, [self.hand[0] - left, self.hand[1] - top], [wide, high]);
            link.send(view.sheet.surface, 6, &[]);
        }
    }

    /* ---------- The hand and the keys ---------- */

    /// Which of these the hand is on: a handle, the inside, or nothing.
    fn grip(&self) -> Option<usize> {
        let area = self.area.filter(|_| self.mode == Mode::Area)?;
        let near = |[x, y]: &[i32; 2]| (x - self.hand[0]).abs() <= 9 && (y - self.hand[1]).abs() <= 9;
        if let Some(handle) = handles(area).iter().position(near) {
            return Some(handle);
        }
        let [x, y, width, height] = area;
        ((x..x + width).contains(&self.hand[0]) && (y..y + height).contains(&self.hand[1])).then_some(8)
    }

    /// The shape of the pointer, or nothing for the camera.
    pub fn shape(&self) -> Option<u32> {
        match self.mode {
            Mode::Window | Mode::Screen => None,
            Mode::Area => Some(self.grip().map_or(CROSS, |grip| HANDLES.get(grip).copied().unwrap_or(MOVE))),
            _ => Some(CROSS),
        }
    }

    /// The surface with the picture of a camera, for the pointer.
    pub fn camera(&self, link: &Link) -> u32 {
        link.send(self.camera, 1, &[self.colors.camera.id, 0, 0]);
        link.send(self.camera, 9, &[0, 0, 30, 27]);
        link.send(self.camera, 6, &[]);
        self.camera
    }

    fn output_box(&self, link: &Link) -> [i32; 4] {
        let output = link.outputs.iter().find(|output| output.global == self.output).or(link.outputs.first());
        output.map_or([0; 4], |output| [output.place[0], output.place[1], output.size[0], output.size[1]])
    }

    /// The hand is at a point of the surface.
    pub fn point(&mut self, link: &Link, surface: u32, [x, y]: [f32; 2]) {
        let Some(output) = self.view(surface).map(|view| view.sheet.output) else { return };
        let Some(place) = link.outputs.iter().find(|other| other.global == output).map(|output| output.place) else { return };
        let before = std::mem::replace(&mut self.hand, [place[0] + x.floor() as i32, place[1] + y.floor() as i32]);
        self.is_stale |= before != self.hand;
        if self.pull.is_none() {
            if self.mode == Mode::Quick {
                self.output = output;
            }
            return;
        }
        let screen = self.output_box(link);
        let [hand_x, hand_y] = self.hand;
        let old = self.area.unwrap_or([hand_x, hand_y, 0, 0]);
        if self.is_space_down && self.mode == Mode::Quick {
            // As long as the space bar is held, the whole area moves with the hand.
            let (dx, dy) = (hand_x - before[0], hand_y - before[1]);
            if let Some(Pull::New([a, b])) = &mut self.pull {
                (*a, *b) = (*a + dx, *b + dy);
            }
        }
        let new = match self.pull {
            Some(Pull::New(from)) => inside(between(from, self.hand), screen, false),
            Some(Pull::Move([dx, dy])) => inside([hand_x - dx, hand_y - dy, old[2], old[3]], screen, true),
            Some(Pull::Size([side_x, side_y])) => {
                let [a, _, w, _] = side_x.map_or([old[0], 0, old[2], 0], |side| between([side, 0], [hand_x, 0]));
                let [_, b, _, h] = side_y.map_or([0, old[1], 0, old[3]], |side| between([0, side], [0, hand_y]));
                inside([a, b, w, h], screen, false)
            }
            None => old,
        };
        self.area = Some(new);
    }

    /// Returns true when the choice is made and the stage has to go.
    pub fn click(&mut self, link: &Link, surface: u32, is_down: bool) -> bool {
        self.is_stale = true;
        let Some(output) = self.view(surface).map(|view| view.sheet.output) else { return false };
        match self.mode {
            Mode::Window | Mode::Screen => {
                let is_chosen = !is_down;
                if is_chosen {
                    self.output = output;
                }
                return is_chosen;
            }
            Mode::Frame => return false,
            _ => {}
        }
        if is_down {
            let [x, y, width, height] = self.area.unwrap_or_default();
            let hand = self.hand;
            self.pull = Some(match self.grip() {
                Some(8) => Pull::Move([hand[0] - x, hand[1] - y]),
                Some(handle) => Pull::Size([
                    match handle { 0 | 6 | 7 => Some(x + width), 2..=4 => Some(x), _ => None },
                    match handle { 0..=2 => Some(y + height), 4..=6 => Some(y), _ => None },
                ]),
                None => {
                    self.output = output;
                    self.area = Some([hand[0], hand[1], 0, 0]);
                    Pull::New(hand)
                }
            });
            return false;
        }
        let was = self.pull.take();
        let is_large = self.area.is_some_and(|[_, _, width, height]| width >= SMALLEST && height >= SMALLEST);
        if !is_large && was.is_some() {
            self.area = None;
        }
        if self.mode == Mode::Quick {
            return is_large && was.is_some();
        }
        tell(&json!({ "event": "area", "area": self.area }));
        let _ = link;
        false
    }

    /// Returns true when the stage has to go without a choice.
    pub fn key(&mut self, key: u32, is_down: bool) -> bool {
        if key == SPACE {
            self.is_space_down = is_down;
            if is_down && self.pull.is_none() && matches!(self.mode, Mode::Quick | Mode::Window) {
                self.mode = if self.mode == Mode::Quick { Mode::Window } else { Mode::Quick };
                self.is_stale = true;
            }
            return false;
        }
        if !is_down {
            return false;
        }
        if ENTER.contains(&key) {
            tell(&json!({ "event": "key", "name": "enter" }));
        }
        key == ESCAPE
    }

    pub fn leave(&mut self) {
        self.is_space_down = false;
    }

    /// What was chosen, for the bridge and for the picture of a window.
    pub fn choice(&self, link: &Link) -> Value {
        let output = link.outputs.iter().find(|output| output.global == self.output);
        json!({
            "display": output.map(|output| output.name.clone()), "at": self.hand,
            "area": self.area, "origin": output.map(|output| output.place),
        })
    }

    pub fn hand(&self) -> [i32; 2] {
        self.hand
    }

    pub fn end(mut self, link: &Link) {
        for view in &mut self.views {
            for block in view.dims.iter().chain([&view.fill, &view.label]).chain(&view.lines).chain(&view.handles) {
                block.end(link);
            }
            view.papers.end(link);
            view.sheet.end(link);
        }
        link.send(self.camera, 0, &[]);
        let Colors { clear, dim, fill, line, red, handle, camera } = self.colors;
        for buffer in [clear, dim, fill, line, red, handle, camera] {
            buffer.end(link);
        }
    }
}

/// A few numbers next to the hand.
fn write_label(link: &Link, view: &mut View, fonts: &mut Fonts, words: &str, [x, y]: [i32; 2], [wide, high]: [i32; 2]) {
    let scale = view.sheet.scale;
    let size = 11.0 * scale;
    // The sign is not in the font of the lock, so two small lines take its place.
    let parts: Vec<_> = words.split(" × ").filter_map(|word| fonts.line(word, Style::Bold, size, 0.0)).collect();
    if words.is_empty() || parts.is_empty() {
        return view.label.hide(link);
    }
    let between = 14.0 * scale;
    let long: f32 = parts.iter().map(|part| part.width).sum::<f32>() + between * (parts.len() - 1) as f32;
    let width = ((long / scale).ceil() as i32 + 14 + 3) & !3;
    let height = 20;
    let dots = [width, height].map(|side| (side as f32 * scale).round() as usize);
    let buffer = view.papers.paint(link, dots[0], dots[1], |canvas| {
        let (wide, high) = (dots[0] as f32, dots[1] as f32);
        canvas.round([0.0, 0.0, wide, high], 6.0 * scale, None, |_| [0.08, 0.08, 0.1, 0.78]);
        let mut mask = Mask::new(canvas.width, canvas.height);
        let mut at = (wide - long) / 2.0;
        for (number, part) in parts.iter().enumerate() {
            if number > 0 {
                let (middle, arm) = ((at + between / 2.0, high / 2.0), (2.6 * scale) as i32);
                for step in -arm..=arm {
                    for way in [step, -step] {
                        mask.add(middle.0 as i32 + step, middle.1 as i32 + way, if step == 0 { 0.4 } else { 0.8 });
                    }
                }
                at += between;
            }
            fonts.draw(part, &mut mask, at, high / 2.0 + size * 0.36);
            at += part.width;
        }
        canvas.fill(&mask, |_| white(1.0));
    });
    let Some(buffer) = buffer else { return };
    let left = if x + 16 + width > wide { x - 12 - width } else { x + 16 };
    let top = if y + 16 + height > high { y - 12 - height } else { y + 16 };
    view.label.shown = None;
    view.label.put(link, buffer, [left, top, width, height]);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: [i32; 4] = [100, 0, 1000, 600];

    #[test]
    fn areas_stay_on_their_display() {
        assert_eq!(between([50, 60], [20, 90]), [20, 60, 30, 30]);
        assert_eq!(inside([50, 50, 100, 100], SCREEN, false), [100, 50, 50, 100]);
        assert_eq!(inside([50, 50, 100, 100], SCREEN, true), [100, 50, 100, 100]);
        assert_eq!(inside([1050, 550, 100, 100], SCREEN, true), [1000, 500, 100, 100]);
        assert_eq!(inside([5000, -9, 5000, 5000], SCREEN, false), [1100, 0, 0, 600]);
        assert_eq!(inside([0, 0, 5000, 5000], SCREEN, true), SCREEN);
    }

    #[test]
    fn handles_go_around() {
        let list = handles([10, 20, 100, 50]);
        assert_eq!((list[0], list[4], list[7]), ([10, 20], [110, 70], [10, 45]));
    }

    #[test]
    fn the_camera_is_drawn() {
        let mut pixels = vec![0; 30 * 27];
        camera(&mut Canvas { width: 30, height: 27, pixels: &mut pixels });
        assert!(pixels[0] == 0 && pixels[15 * 30 + 15] >> 24 > 200);
    }
}
