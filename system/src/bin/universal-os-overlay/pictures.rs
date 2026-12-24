//! Reads, changes and writes pictures: the raw ones of "grim", PNG files, small ones to show, and
//! windows with their shadow and nothing behind it.

use crate::glass::{distance, Picture};
use miniz_oxide::deflate::compress_to_vec_zlib;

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

/// The bytes of a dot as PNG wants them, with colours that do not hold how much is seen through.
fn bytes_of(pixel: u32, has_holes: bool) -> [u8; 4] {
    let [alpha, red, green, blue] = pixel.to_be_bytes();
    if !has_holes || alpha == 255 {
        return [red, green, blue, 255];
    }
    let whole = |part: u8| (u32::from(part) * 255 + u32::from(alpha) / 2).checked_div(alpha.into()).unwrap_or(0).min(255) as u8;
    [whole(red), whole(green), whole(blue), alpha]
}

fn crc(bytes: &[u8], start: u32) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut at = 0;
        while at < 256 {
            let (mut value, mut bit) = (at as u32, 0);
            while bit < 8 {
                value = if value & 1 == 1 { value >> 1 ^ 0xedb8_8320 } else { value >> 1 };
                bit += 1;
            }
            table[at] = value;
            at += 1;
        }
        table
    };
    bytes.iter().fold(start, |sum, byte| sum >> 8 ^ TABLE[((sum ^ u32::from(*byte)) & 0xff) as usize])
}

fn part(file: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    file.extend((data.len() as u32).to_be_bytes());
    file.extend(name);
    file.extend(data);
    file.extend((!crc(data, crc(name, !0))).to_be_bytes());
}

/// `dots` is how many dots lie on one point of the display. With more than one, other programs
/// show the picture as large as it was on the screen.
pub fn write_png(picture: &Picture, dots: f32) -> Vec<u8> {
    let has_holes = picture.pixels.iter().any(|pixel| pixel >> 24 != 0xff);
    let size = if has_holes { 4 } else { 3 };
    let row = picture.width * size;
    let mut rows = Vec::with_capacity((row + 1) * picture.height);
    let (mut last, mut this) = (vec![0u8; row], Vec::with_capacity(row));
    let mut tries: [Vec<u8>; 3] = Default::default();
    for pixels in picture.pixels.chunks_exact(picture.width) {
        this.clear();
        pixels.iter().for_each(|pixel| this.extend_from_slice(&bytes_of(*pixel, has_holes)[..size]));
        // Each row is written as the difference to its neighbour. The smallest one packs best.
        for (kind, line) in tries.iter_mut().enumerate() {
            line.clear();
            line.extend((0..row).map(|at| {
                let left = if at < size { 0 } else { this[at - size] };
                let up = last[at];
                this[at].wrapping_sub(match kind {
                    0 => left,
                    1 => up,
                    _ => nearest(left, up, if at < size { 0 } else { last[at - size] }),
                })
            }));
        }
        let weight = |line: &Vec<u8>| line.iter().map(|byte| u64::from((*byte as i8).unsigned_abs())).sum::<u64>();
        let best = (0..3).min_by_key(|kind| weight(&tries[*kind])).unwrap_or(0);
        rows.push([1, 2, 4][best]);
        rows.extend_from_slice(&tries[best]);
        std::mem::swap(&mut last, &mut this);
    }
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend((picture.width as u32).to_be_bytes());
    head.extend((picture.height as u32).to_be_bytes());
    head.extend([8, if has_holes { 6 } else { 2 }, 0, 0, 0]);
    part(&mut file, b"IHDR", &head);
    part(&mut file, b"sRGB", &[0]);
    if dots > 1.01 {
        let meter = (dots * 96.0 / 0.0254) as u32;
        part(&mut file, b"pHYs", &[&meter.to_be_bytes()[..], &meter.to_be_bytes()[..], &[1]].concat());
    }
    part(&mut file, b"IDAT", &compress_to_vec_zlib(&rows, 6));
    part(&mut file, b"IEND", &[]);
    file
}

/// The neighbour that is closest to left + up - corner, as PNG defines it.
fn nearest(left: u8, up: u8, corner: u8) -> u8 {
    let (a, b, c) = (i32::from(left), i32::from(up), i32::from(corner));
    let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
    if pa <= pb && pa <= pc { left } else if pb <= pc { up } else { corner }
}

/// A smaller copy. Each dot is the average of those it stands for, so letters do not flicker.
pub fn shrink(picture: &Picture, width: usize, height: usize) -> Picture {
    let (width, height) = (width.clamp(1, picture.width.max(1)), height.clamp(1, picture.height.max(1)));
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        let rows = y * picture.height / height..((y + 1) * picture.height / height).max(y * picture.height / height + 1);
        for x in 0..width {
            let start = x * picture.width / width;
            let end = ((x + 1) * picture.width / width).max(start + 1);
            let mut sum = [0u32; 4];
            for row in rows.clone() {
                for pixel in &picture.pixels[row * picture.width + start..row * picture.width + end] {
                    pixel.to_be_bytes().iter().enumerate().for_each(|(at, part)| sum[at] += u32::from(*part));
                }
            }
            let count = (rows.len() * (end - start)) as u32;
            pixels.push(u32::from_be_bytes(sum.map(|part| ((part + count / 2) / count) as u8)));
        }
    }
    Picture { width, height, pixels }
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

    /// Undoes what `write_png` did, to compare.
    fn read_png(file: &[u8]) -> Vec<u8> {
        let number = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let (width, height, size) = (number(16), number(20), if file[25] == 6 { 4 } else { 3 });
        let (mut at, mut data) = (8, Vec::new());
        while at < file.len() {
            let length = number(at);
            assert_eq!(number(at + 8 + length) as u32, !crc(&file[at + 4..at + 8 + length], !0));
            if &file[at + 4..at + 8] == b"IDAT" {
                data.extend_from_slice(&file[at + 8..at + 8 + length]);
            }
            at += length + 12;
        }
        let rows = miniz_oxide::inflate::decompress_to_vec_zlib(&data).unwrap();
        let mut all: Vec<u8> = Vec::new();
        for (y, row) in rows.chunks_exact(width * size + 1).enumerate() {
            for (x, byte) in row[1..].iter().enumerate() {
                let start = all.len() - x;
                let left = if x < size { 0 } else { all[start + x - size] };
                let up = if y == 0 { 0 } else { all[start + x - width * size] };
                let corner = if y == 0 || x < size { 0 } else { all[start + x - width * size - size] };
                all.push(byte.wrapping_add(match row[0] {
                    1 => left,
                    2 => up,
                    _ => nearest(left, up, corner),
                }));
            }
        }
        assert_eq!(all.len(), width * height * size);
        all
    }

    #[test]
    fn png_files_hold_every_dot() {
        let picture = noise(37, 11);
        let bytes: Vec<u8> = picture.pixels.iter().flat_map(|pixel| pixel.to_be_bytes()[1..].to_vec()).collect();
        assert_eq!(read_png(&write_png(&picture, 1.0)), bytes);
        let holes = Picture { width: 2, height: 1, pixels: vec![0x8040_2000, 0] };
        assert_eq!(read_png(&write_png(&holes, 2.0)), [128, 64, 0, 128, 0, 0, 0, 0]);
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
    fn smaller_copies_are_averages() {
        let picture = Picture { width: 4, height: 2, pixels: vec![0xff00_0000, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xff00_0000, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff] };
        assert_eq!(shrink(&picture, 2, 1).pixels, [0xff80_8080, 0xffff_ffff]);
        assert_eq!(shrink(&picture, 90, 90).pixels.len(), 8);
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
