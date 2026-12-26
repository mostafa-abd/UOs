//! A picture in memory: a smaller copy of it, and its PNG file. The bridge and the overlay use it.

use miniz_oxide::deflate::compress_to_vec_zlib;

/// Each dot holds how much it covers, red, green and blue. The colours are as much as they cover.
#[derive(Clone, Default)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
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
    fn smaller_copies_are_averages() {
        let picture = Picture { width: 4, height: 2, pixels: vec![0xff00_0000, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xff00_0000, 0xffff_ffff, 0xffff_ffff, 0xffff_ffff] };
        assert_eq!(shrink(&picture, 2, 1).pixels, [0xff80_8080, 0xffff_ffff]);
        assert_eq!(shrink(&picture, 90, 90).pixels.len(), 8);
    }
}
