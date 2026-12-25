//! Draws into memory: shapes, letters and soft shadows.

/// Red, green, blue and how much of them, from 0 to 1.
pub type Color = [f32; 4];

pub const fn white(cover: f32) -> Color {
    [1.0, 1.0, 1.0, cover]
}

/// Where something is, from 0 to 255.
pub struct Mask {
    width: usize,
    height: usize,
    cover: Vec<u8>,
}

impl Mask {
    pub fn new(width: usize, height: usize) -> Self {
        Mask { width, height, cover: vec![0; width * height] }
    }

    pub fn add(&mut self, x: i32, y: i32, cover: f32) {
        if (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y) {
            let place = &mut self.cover[y as usize * self.width + x as usize];
            *place = place.saturating_add((cover * 255.0 + 0.5) as u8);
        }
    }

    /// Adds another mask of the same size, a little lower.
    pub fn lay(&mut self, other: &Mask, down: usize) {
        for (place, cover) in self.cover.iter_mut().skip(down * self.width).zip(&other.cover) {
            *place = place.saturating_add(*cover);
        }
    }

    #[cfg(test)]
    pub fn at(&self, x: usize, y: usize) -> u8 {
        self.cover[y * self.width + x]
    }

    /// Three times the average of the neighbours looks like a soft shadow.
    pub fn blur(&mut self, radius: usize) {
        for _ in 0..3 {
            let (width, height) = (self.width, self.height);
            for y in 0..height {
                average(&mut self.cover, y * width, 1, width, radius);
            }
            for x in 0..width {
                average(&mut self.cover, x, width, height, radius);
            }
        }
    }
}

/// Averages one row or column. What is outside counts as empty.
fn average(cover: &mut [u8], start: usize, step: usize, length: usize, radius: usize) {
    let old: Vec<u32> = (0..length).map(|at| u32::from(cover[start + at * step])).collect();
    let mut sum: u32 = old.iter().take(radius).sum();
    for at in 0..length {
        sum += old.get(at + radius).copied().unwrap_or(0);
        cover[start + at * step] = (sum / (2 * radius as u32 + 1)) as u8;
        sum -= at.checked_sub(radius).map_or(0, |at| old[at]);
    }
}

/// A picture that can be seen through, as the compositor wants it.
pub struct Canvas<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a mut [u32],
}

impl Canvas<'_> {
    fn blend(&mut self, at: usize, [red, green, blue, alpha]: Color, cover: f32) {
        let alpha = alpha * cover;
        if alpha <= 0.0 {
            return;
        }
        let old = self.pixels[at];
        let mix = |shift: u32, new: f32| {
            let old = (old >> shift & 0xff) as f32;
            ((new * alpha * 255.0 + old * (1.0 - alpha) + 0.5) as u32).min(255) << shift
        };
        self.pixels[at] = mix(24, 1.0) | mix(16, red) | mix(8, green) | mix(0, blue);
    }

    /// Fills what the mask covers. The colour can be another one in each row.
    pub fn fill(&mut self, mask: &Mask, color: impl Fn(usize) -> Color) {
        for y in 0..mask.height.min(self.height) {
            let color = color(y);
            for x in 0..mask.width.min(self.width) {
                self.blend(y * self.width + x, color, f32::from(mask.cover[y * mask.width + x]) / 255.0);
            }
        }
    }

    /// A round picture, which has `side` dots in each row.
    pub fn picture(&mut self, [x, y, size]: [f32; 3], dots: &[u32], side: usize) {
        for row in 0..size.ceil() as usize {
            for column in 0..size.ceil() as usize {
                let middle = size / 2.0;
                let away = (column as f32 + 0.5 - middle).hypot(row as f32 + 0.5 - middle) - middle;
                let at = |place: usize| ((place as f32 + 0.5) / size * side as f32) as usize;
                let (left, top) = (x as usize + column, y as usize + row);
                let Some(dot) = dots.get(at(row).min(side - 1) * side + at(column).min(side - 1)) else { continue };
                if left < self.width && top < self.height {
                    let part = |shift: u32| (dot >> shift & 0xff) as f32 / 255.0;
                    self.blend(top * self.width + left, [part(16), part(8), part(0), 1.0], (0.5 - away).clamp(0.0, 1.0));
                }
            }
        }
    }

    /// A box with round corners. With `line` only its edge is drawn, so thick.
    pub fn round(&mut self, [x, y, width, height]: [f32; 4], radius: f32, line: Option<f32>, color: impl Fn(f32) -> Color) {
        let rows = y.floor().max(0.0) as usize..((y + height).ceil().max(0.0) as usize).min(self.height);
        let columns = x.floor().max(0.0) as usize..((x + width).ceil().max(0.0) as usize).min(self.width);
        for row in rows {
            let color = color((row as f32 + 0.5 - y) / height);
            for column in columns.clone() {
                // How far this point is from the edge, below zero inside.
                let away_x = (column as f32 + 0.5 - x - width / 2.0).abs() - width / 2.0 + radius;
                let away_y = (row as f32 + 0.5 - y - height / 2.0).abs() - height / 2.0 + radius;
                let away = away_x.max(0.0).hypot(away_y.max(0.0)) + away_x.max(away_y).min(0.0) - radius;
                let inside = (0.5 - away).clamp(0.0, 1.0);
                let hole = line.map_or(0.0, |line| (0.5 - away - line).clamp(0.0, 1.0));
                self.blend(row * self.width + column, color, inside - hole);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_mixed_with_what_is_there() {
        let mut pixels = vec![0; 16];
        let mut canvas = Canvas { width: 4, height: 4, pixels: &mut pixels };
        canvas.round([0.0, 0.0, 4.0, 4.0], 0.0, None, |_| white(0.5));
        assert_eq!(canvas.pixels[5], 0x8080_8080);
        canvas.round([0.0, 0.0, 4.0, 2.0], 0.0, None, |_| [0.0, 0.0, 0.0, 1.0]);
        assert_eq!((canvas.pixels[0], canvas.pixels[15]), (0xff00_0000, 0x8080_8080));
    }

    #[test]
    fn a_circle_has_empty_corners() {
        let mut pixels = vec![0; 400];
        let mut canvas = Canvas { width: 20, height: 20, pixels: &mut pixels };
        canvas.round([0.0, 0.0, 20.0, 20.0], 10.0, None, |_| white(1.0));
        assert_eq!((canvas.pixels[0], canvas.pixels[210]), (0, 0xffff_ffff));
    }

    #[test]
    fn a_shadow_is_wider_and_weaker() {
        let mut mask = Mask::new(21, 21);
        mask.add(10, 10, 1.0);
        for x in 5..16 {
            mask.add(x, 10, 1.0);
        }
        mask.blur(2);
        assert!(mask.at(10, 10) < 255 && mask.at(10, 10) > mask.at(10, 13) && mask.at(10, 13) > 0);
        assert_eq!(mask.at(0, 0), 0);
        // Nothing outside is touched.
        mask.add(-1, 30, 1.0);
        Mask::new(3, 3).blur(5);
    }
}
