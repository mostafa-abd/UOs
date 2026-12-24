//! Draws the glass of messages and tools: what lies behind them, soft and tinted, with round
//! corners, a thin edge of light and a shadow. The numbers follow shell/styles/overlays.css.

use crate::paint::Canvas;

/// How large the pieces are that a blurred picture is made of, in dots.
const PIECE: usize = 4;

/// A picture without holes, as the compositor copied it.
#[derive(Clone, Default)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

/// What lies behind, soft. It is small, because nobody can see small things in it.
pub struct Frost {
    width: usize,
    height: usize,
    pieces: Vec<[f32; 3]>,
}

fn colors(pixel: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (pixel >> shift & 0xff) as f32 / 255.0)
}

impl Frost {
    pub fn new(picture: &Picture, radius: f32) -> Self {
        let (width, height) = (picture.width.div_ceil(PIECE).max(1), picture.height.div_ceil(PIECE).max(1));
        let mut pieces = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let (mut sum, mut count) = ([0.0; 3], 0.0f32);
                for row in y * PIECE..((y + 1) * PIECE).min(picture.height) {
                    for column in x * PIECE..((x + 1) * PIECE).min(picture.width) {
                        let color = colors(picture.pixels[row * picture.width + column]);
                        (0..3).for_each(|at| sum[at] += color[at]);
                        count += 1.0;
                    }
                }
                pieces.push(sum.map(|value| value / count.max(1.0)));
            }
        }
        let mut frost = Frost { width, height, pieces };
        let reach = (radius / PIECE as f32 / 1.7).round().max(1.0) as usize;
        for _ in 0..3 {
            frost.soften(reach);
        }
        // Glass makes the colours behind it stronger.
        for color in &mut frost.pieces {
            let gray = 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
            *color = color.map(|value| (gray + (value - gray) * 1.7).clamp(0.0, 1.0));
        }
        frost
    }

    fn soften(&mut self, reach: usize) {
        let (width, height) = (self.width, self.height);
        for y in 0..height {
            average(&mut self.pieces, y * width, 1, width, reach);
        }
        for x in 0..width {
            average(&mut self.pieces, x, width, height, reach);
        }
    }

    /// The colour at a dot of the picture it was made of.
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let place = |at: f32, length: usize| {
            let at = (at / PIECE as f32 - 0.5).clamp(0.0, (length - 1) as f32);
            (at as usize, (at as usize + 1).min(length - 1), at.fract())
        };
        let (left, right, x) = place(x, self.width);
        let (top, bottom, y) = place(y, self.height);
        let row = |row: usize| {
            let (a, b) = (self.pieces[row * self.width + left], self.pieces[row * self.width + right]);
            [0, 1, 2].map(|at| a[at] + (b[at] - a[at]) * x)
        };
        let (a, b) = (row(top), row(bottom));
        [0, 1, 2].map(|at| a[at] + (b[at] - a[at]) * y)
    }
}

/// Averages one row or column. At the ends the last colour goes on.
fn average(pieces: &mut [[f32; 3]], start: usize, step: usize, length: usize, reach: usize) {
    let old: Vec<[f32; 3]> = (0..length).map(|at| pieces[start + at * step]).collect();
    let near = |at: isize| old[at.clamp(0, length as isize - 1) as usize];
    let reach = reach as isize;
    let mut sum = [0.0; 3];
    for at in -reach..=reach {
        let color = near(at);
        (0..3).for_each(|part| sum[part] += color[part]);
    }
    for at in 0..length as isize {
        pieces[start + at as usize * step] = sum.map(|value| value / (2 * reach + 1) as f32);
        let (new, gone) = (near(at + reach + 1), near(at - reach));
        (0..3).for_each(|part| sum[part] += new[part] - gone[part]);
    }
}

/// Puts a colour over what is there.
pub fn over(pixel: &mut u32, color: [f32; 3], cover: f32) {
    if cover <= 0.002 {
        return;
    }
    let old = *pixel;
    let mix = |shift: u32, new: f32| {
        let old = (old >> shift & 0xff) as f32;
        ((new * cover * 255.0 + old * (1.0 - cover) + 0.5) as u32).min(255) << shift
    };
    *pixel = mix(24, 1.0) | mix(16, color[0]) | mix(8, color[1]) | mix(0, color[2]);
}

/// The same for a dot that already holds how much of it is seen through.
fn lay(pixel: &mut u32, new: u32, cover: f32) {
    if new >> 24 == 0 || cover <= 0.002 {
        return;
    }
    let away = 1.0 - (new >> 24) as f32 / 255.0 * cover;
    let old = *pixel;
    let mix = |shift: u32| {
        let (new, old) = ((new >> shift & 0xff) as f32, (old >> shift & 0xff) as f32);
        ((new * cover + old * away + 0.5) as u32).min(255) << shift
    };
    *pixel = mix(24) | mix(16) | mix(8) | mix(0);
}

/// How far a point is from the edge of a box with round corners, below zero inside.
pub fn distance([x, y, width, height]: [f32; 4], radius: f32, at_x: f32, at_y: f32) -> f32 {
    let away_x = (at_x - x - width / 2.0).abs() - width / 2.0 + radius;
    let away_y = (at_y - y - height / 2.0).abs() - height / 2.0 + radius;
    away_x.max(0.0).hypot(away_y.max(0.0)) + away_x.max(away_y).min(0.0) - radius
}

/// How a card looks: the colour of its glass and how much it covers.
#[derive(Clone, Copy)]
pub struct Look {
    pub tint: [f32; 3],
    pub cover: f32,
    pub is_dark: bool,
}

/// Everything about one card for one picture. Places and sizes are in dots.
pub struct Card<'a> {
    pub place: [f32; 4],
    pub radius: f32,
    pub scale: f32,
    pub look: Look,
    /// What lies behind it, or nothing where that is not known. Then the glass is a plain colour.
    pub frost: Option<&'a Frost>,
    pub cover: f32,
    /// What is written on it, in its own size, and how much of that is seen.
    pub words: &'a Picture,
    pub words_size: [f32; 2],
    pub words_cover: f32,
    /// The part under the pointer.
    pub light: Option<([f32; 4], f32)>,
}

pub fn draw(canvas: &mut Canvas, card: &Card) {
    let [x, y, width, height] = card.place;
    let radius = card.radius.min(width / 2.0).min(height / 2.0);
    let (soft, down) = (22.0 * card.scale, 7.0 * card.scale);
    let strength = if card.look.is_dark { 0.42 } else { 0.24 };
    let rows = (y - soft).floor().max(0.0) as usize..((y + height + soft + down).ceil().max(0.0) as usize).min(canvas.height);
    let columns = (x - soft).floor().max(0.0) as usize..((x + width + soft).ceil().max(0.0) as usize).min(canvas.width);

    // The words stay in the middle while the card grows, and exactly on the dots at the end.
    let [wide, high] = card.words_size;
    let left = (x + (width - wide) / 2.0).round();
    let top = (y + (height - high) / 2.0).round();
    let step = card.words.width as f32 / wide.max(1.0);
    let is_exact = (step - 1.0).abs() < 0.001;
    let light = card.light.map(|([light_x, light_y, wide, high], radius)| ([left + light_x, top + light_y, wide, high], radius));
    let (light_color, light_cover) = if card.look.is_dark { ([1.0; 3], 0.14) } else { ([0.0; 3], 0.08) };

    for row in rows {
        for column in columns.clone() {
            let pixel = &mut canvas.pixels[row * canvas.width + column];
            let (at_x, at_y) = (column as f32 + 0.5, row as f32 + 0.5);
            let away = distance(card.place, radius, at_x, at_y);
            if away > -1.0 {
                let fall = distance([x, y + down, width, height], radius, at_x, at_y) / soft;
                let shade = (0.5 - fall * 0.5).clamp(0.0, 1.0);
                over(pixel, [0.0; 3], shade * shade * (3.0 - 2.0 * shade) * strength * card.cover);
                // A thin dark line outside keeps a light card apart from a light window.
                over(pixel, [0.0; 3], (1.0 - (away - 0.5).abs()).clamp(0.0, 1.0) * 0.16 * card.cover);
            }
            let inside = (0.5 - away).clamp(0.0, 1.0) * card.cover;
            if inside <= 0.0 {
                continue;
            }
            let tint = card.look.tint;
            let color = card.frost.map_or(tint, |frost| {
                let behind = frost.at(at_x, at_y);
                [0, 1, 2].map(|at| behind[at] + (tint[at] - behind[at]) * card.look.cover)
            });
            over(pixel, color, inside);
            // Light falls on the upper edge and leaves at the lower one.
            let edge = (1.0 + away / card.scale.max(1.0)).clamp(0.0, 1.0);
            if edge > 0.0 {
                let turn = (at_y - y) / height.max(1.0);
                let shine = if card.look.is_dark { 0.34 - 0.2 * turn } else { 0.75 - 0.35 * turn };
                over(pixel, [1.0; 3], edge * shine * inside);
            }
            if let Some((place, radius)) = light {
                let cover = (0.5 - distance(place, radius, at_x, at_y)).clamp(0.0, 1.0);
                over(pixel, light_color, cover * light_cover * inside);
            }
            let (from_x, from_y) = (at_x - left, at_y - top);
            if from_x < 0.0 || from_y < 0.0 || from_x >= wide || from_y >= high || card.words_cover <= 0.0 {
                continue;
            }
            let word = if is_exact {
                let (from_x, from_y) = (from_x as usize, from_y as usize);
                if from_x < card.words.width && from_y < card.words.height { card.words.pixels[from_y * card.words.width + from_x] } else { 0 }
            } else {
                stretched(card.words, from_x * step, from_y * step)
            };
            lay(pixel, word, card.words_cover * inside);
        }
    }
}

/// A dot between the dots of a picture.
fn stretched(picture: &Picture, x: f32, y: f32) -> u32 {
    let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
    let (left, top) = ((x as usize).min(picture.width - 1), (y as usize).min(picture.height - 1));
    let (right, bottom) = ((left + 1).min(picture.width - 1), (top + 1).min(picture.height - 1));
    let (x, y) = (x.fract(), y.fract());
    let dot = |column: usize, row: usize, shift: u32| (picture.pixels[row * picture.width + column] >> shift & 0xff) as f32;
    [24, 16, 8, 0].iter().fold(0, |all, shift| {
        let upper = dot(left, top, *shift) * (1.0 - x) + dot(right, top, *shift) * x;
        let lower = dot(left, bottom, *shift) * (1.0 - x) + dot(right, bottom, *shift) * x;
        all | ((upper * (1.0 - y) + lower * y + 0.5) as u32).min(255) << shift
    })
}

/// The round button that takes a card away. It shows while the pointer is over the card.
pub fn draw_close(canvas: &mut Canvas, [x, y]: [f32; 2], scale: f32, look: &Look, is_under: bool, cover: f32) {
    let size = 20.0 * scale;
    let back = if look.is_dark { 0.30 } else { 0.97 } - if is_under { 0.07 } else { 0.0 };
    let ink = if look.is_dark { 0.95 } else { 0.25 };
    canvas.round([x - scale, y, size + 2.0 * scale, size + 2.0 * scale], size / 2.0 + scale, None, |_| [0.0, 0.0, 0.0, 0.14 * cover]);
    canvas.round([x, y, size, size], size / 2.0, None, |_| [back, back, back, cover]);
    let (middle_x, middle_y, arm) = (x + size / 2.0, y + size / 2.0, 3.6 * scale);
    let (first, last) = ((middle_y - arm - scale) as usize, (middle_y + arm + scale) as usize + 1);
    for row in first..last.min(canvas.height) {
        for column in (middle_x - arm - scale).max(0.0) as usize..((middle_x + arm + scale) as usize + 1).min(canvas.width) {
            let (at_x, at_y) = (column as f32 + 0.5 - middle_x, row as f32 + 0.5 - middle_y);
            let line = |along: f32, across: f32| across.abs().max(0.0) + (along.abs() - arm * std::f32::consts::SQRT_2).max(0.0);
            let turn = std::f32::consts::FRAC_1_SQRT_2;
            let (a, b) = ((at_x + at_y) * turn, (at_x - at_y) * turn);
            let away = line(a, b).min(line(b, a)) - 0.8 * scale;
            over(&mut canvas.pixels[row * canvas.width + column], [ink; 3], (0.5 - away).clamp(0.0, 1.0) * cover);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: Look = Look { tint: [1.0; 3], cover: 0.5, is_dark: false };

    #[test]
    fn frost_keeps_a_plain_colour_and_mixes_others() {
        let plain = Picture { width: 30, height: 9, pixels: vec![0xff80_8080; 270] };
        let color = Frost::new(&plain, 20.0).at(12.0, 4.0);
        assert!(color.iter().all(|part| (part - 128.0 / 255.0).abs() < 0.01), "{color:?}");
        let pixels = (0..64 * 8).map(|at| if at % 64 < 32 { 0xffff_ffff } else { 0xff00_0000 }).collect();
        let halves = Frost::new(&Picture { width: 64, height: 8, pixels }, 12.0);
        let (left, middle, right) = (halves.at(1.0, 4.0)[0], halves.at(32.0, 4.0)[0], halves.at(63.0, 4.0)[0]);
        assert!(left > middle && middle > right && (0.3..0.7).contains(&middle), "{left} {middle} {right}");
        // One dot is enough, and nothing at all does not end the program.
        Frost::new(&Picture { width: 1, height: 1, pixels: vec![0xff00_0000] }, 40.0).at(5.0, 5.0);
        Frost::new(&Picture::default(), 40.0).at(5.0, 5.0);
    }

    #[test]
    fn a_card_has_round_corners_words_and_a_shadow() {
        let mut pixels = vec![0; 100 * 80];
        let mut canvas = Canvas { width: 100, height: 80, pixels: &mut pixels };
        let words = Picture { width: 40, height: 20, pixels: vec![0xffff_0000; 800] };
        draw(&mut canvas, &Card {
            place: [30.0, 20.0, 40.0, 20.0], radius: 10.0, scale: 1.0, look: LOOK, frost: None, cover: 1.0, words: &words,
            words_size: [40.0, 20.0], words_cover: 1.0, light: None,
        });
        assert_eq!(canvas.pixels[30 * 100 + 50], 0xffff_0000);
        let corner = canvas.pixels[20 * 100 + 30];
        assert!(corner >> 24 < 0x80 && corner & 0xff_ffff == 0, "{corner:x}");
        assert!(canvas.pixels[46 * 100 + 50] >> 24 > 0 && canvas.pixels[0] == 0);
    }

    #[test]
    fn a_card_may_leave_the_canvas() {
        let mut pixels = vec![0; 400];
        let mut canvas = Canvas { width: 20, height: 20, pixels: &mut pixels };
        let words = Picture { width: 3, height: 3, pixels: vec![0x8000_0000; 9] };
        for place in [[-50.0, -5.0, 60.0, 9.0], [15.0, 18.0, 90.0, 90.0], [200.0, 200.0, 5.0, 5.0], [5.0, 5.0, 0.0, 0.0]] {
            draw(&mut canvas, &Card {
                place, radius: 40.0, scale: 1.0, look: LOOK, frost: None, cover: 0.5, words: &words, words_size: [7.0, 9.0],
                words_cover: 0.5, light: Some(([0.0, 0.0, 5.0, 5.0], 2.0)),
            });
            draw_close(&mut canvas, [place[0].max(0.0), place[1].max(0.0)], 1.0, &LOOK, true, 1.0);
        }
    }
}
