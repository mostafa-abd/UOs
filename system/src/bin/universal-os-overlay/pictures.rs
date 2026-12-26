//! Reads and changes pictures: the raw ones of "grim", and windows with their shadow and nothing
//! behind it.

use crate::glass::distance;
use crate::picture::Picture;

/// Reads the plain format of "grim -t ppm".
pub fn read_ppm(bytes: &[u8]) -> Option<Picture> {
    let mut at = 0;
    let mut word = || {
        let start = at + bytes.get(at..)?.iter().position(|byte| !byte.is_ascii_whitespace())?;
        let end = start + bytes[start..].iter().position(u8::is_ascii_whitespace)?;
        at = end + 1;
        std::str::from_utf8(&bytes[start..end]).ok()
    };
    if word()? != "P6" {
        return None;
    }
    let mut number = || word()?.parse::<usize>().ok().filter(|number| (1..=32_768).contains(number));
    let (width, height, _) = (number()?, number()?, number().filter(|most| *most == 255)?);
    let dots = bytes.get(at..at + width * height * 3)?;
    let pixels = dots.chunks_exact(3).map(|dot| 0xff00_0000 | u32::from(dot[0]) << 16 | u32::from(dot[1]) << 8 | u32::from(dot[2]));
    Some(Picture { width, height, pixels: pixels.collect() })
}

/// Makes round corners that can be seen through.
pub fn round_corners(picture: &mut Picture, radius: f32) {
    let (width, height) = (picture.width, picture.height);
    let place = [0.0, 0.0, width as f32, height as f32];
    let reach = (radius.ceil().max(0.0) as usize).min(width / 2).min(height / 2);
    for y in (0..reach).chain(height - reach..height) {
        for x in (0..reach).chain(width - reach..width) {
            let cover = (0.5 - distance(place, radius, x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
            let pixel = &mut picture.pixels[y * width + x];
            *pixel = u32::from_be_bytes(pixel.to_be_bytes().map(|part| (f32::from(part) * cover + 0.5) as u8));
        }
    }
}

/// How far the shadow of a window reaches, in points.
const SHADOW: f32 = 46.0;
/// Corners of windows are never rounder than this, in points.
const CORNER: f32 = 14.0;

/// The same screen was copied twice, once with black and once with white behind the window. What
/// changed by all of it is empty, what did not change is the window, and the rest is the shadow
/// or an edge. Returns the window and its shadow with nothing behind. `at` is a dot inside of it.
pub fn lift(black: &Picture, white: &Picture, at: [usize; 2], scale: f32) -> Option<Picture> {
    let (width, height) = (black.width, black.height);
    if (white.width, white.height) != (width, height) || at[0] >= width || at[1] >= height {
        return None;
    }
    let cover = |place: usize| {
        let (dark, bright) = (black.pixels[place].to_be_bytes(), white.pixels[place].to_be_bytes());
        // The largest difference: a picture in the window that moved meanwhile makes one smaller.
        let change = (1..4).map(|part| i32::from(bright[part]) - i32::from(dark[part])).max().unwrap_or(0);
        (255 - change).clamp(0, 255) as u32
    };
    let is_solid = |x: usize, y: usize| cover(y * width + x) > 200;
    let [x, y] = at;
    if !is_solid(x, y) {
        return None;
    }
    let left = (0..x).rev().find(|x| !is_solid(*x, y)).map_or(0, |x| x + 1);
    let right = (x..width).find(|x| !is_solid(*x, y)).unwrap_or(width);
    let top = (0..y).rev().find(|y| !is_solid(x, *y)).map_or(0, |y| y + 1);
    let bottom = (y..height).find(|y| !is_solid(x, *y)).unwrap_or(height);
    if right - left < 8 || bottom - top < 8 {
        return None;
    }
    let shadow = (SHADOW * scale) as usize;
    let (first_x, last_x) = (left.saturating_sub(shadow), (right + shadow).min(width));
    let (first_y, last_y) = (top.saturating_sub(shadow), (bottom + shadow).min(height));
    let corner = (CORNER * scale) as usize;
    let mut pixels = Vec::with_capacity((last_x - first_x) * (last_y - first_y));
    for y in first_y..last_y {
        for x in first_x..last_x {
            let place = y * width + x;
            let is_in = (left..right).contains(&x) && (top..bottom).contains(&y);
            let is_corner = (x < left + corner || x + corner >= right) && (y < top + corner || y + corner >= bottom);
            pixels.push(if is_in && !is_corner {
                black.pixels[place] | 0xff00_0000
            } else {
                let alpha = cover(place);
                let [_, red, green, blue] = black.pixels[place].to_be_bytes();
                // Behind black, the colours already are as much as they cover.
                let part = |part: u8| u32::from(part).min(alpha);
                alpha << 24 | part(red) << 16 | part(green) << 8 | part(blue)
            });
        }
    }
    Some(Picture { width: last_x - first_x, height: last_y - first_y, pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(width: usize, height: usize) -> Picture {
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            0xff00_0000 | seed >> 8
        };
        Picture { width, height, pixels: (0..width * height).map(|_| next()).collect() }
    }

    #[test]
    fn raw_pictures_are_read_with_care() {
        let picture = read_ppm(b"P6\n2 1\n255\nabcdef").unwrap();
        assert_eq!((picture.width, picture.height, picture.pixels[1]), (2, 1, 0xff64_6566));
        for bytes in [&b"P6\n2 1\n255\nabcde"[..], b"P5\n2 1\n255\nabcdef", b"P6\n99999999 99999999\n255\n", b"P6", b""] {
            assert!(read_ppm(bytes).is_none());
        }
    }

    #[test]
    fn round_corners_can_be_seen_through() {
        let mut round = noise(30, 20);
        round_corners(&mut round, 8.0);
        assert!(round.pixels[0] >> 24 == 0 && round.pixels[10 * 30 + 15] >> 24 == 255);
    }

    #[test]
    fn a_window_is_lifted_off_with_its_shadow() {
        let (width, height) = (200, 180);
        let screen = |behind: f32| {
            let pixels = (0..width * height).map(|at| {
                let (x, y) = (at % width, at / width);
                if (60..140).contains(&x) && (60..120).contains(&y) {
                    return 0xff20_4060;
                }
                // A shadow of one third next to the window.
                let shade = if (50..150).contains(&x) && (50..130).contains(&y) { 2.0 / 3.0 } else { 1.0 };
                let part = (behind * shade) as u32;
                0xff00_0000 | part << 16 | part << 8 | part
            });
            Picture { width, height, pixels: pixels.collect() }
        };
        let window = lift(&screen(0.0), &screen(255.0), [100, 90], 1.0).unwrap();
        assert_eq!((window.width, window.height), (80 + 2 * 46, 60 + 2 * 46));
        assert_eq!(window.pixels[(46 + 30) * window.width + 46 + 40], 0xff20_4060);
        let shadow = window.pixels[(46 + 30) * window.width + 40];
        assert!((84..=86).contains(&(shadow >> 24)) && shadow & 0xff_ffff == 0, "{shadow:x}");
        assert_eq!(window.pixels[0], 0);
        assert!(lift(&screen(0.0), &screen(255.0), [5, 5], 1.0).is_none());
    }
}
