//! Writes a PDF with one picture on each page. A JPEG goes into it as it is, so nothing is lost.

use crate::run::Answer;

/// The size of a JPEG, its colors (1 or 3), and its points in an inch.
fn look(jpeg: &[u8]) -> Option<(u32, u32, u8, f64)> {
    if !jpeg.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let (mut at, mut density) = (2, 0.0);
    while let [0xff, kind, high, low, ..] = jpeg.get(at..)? {
        let part = jpeg.get(at + 4..at + 2 + usize::from(u16::from_be_bytes([*high, *low])))?;
        let pair = |at: usize| Some(u32::from(u16::from_be_bytes([*part.get(at)?, *part.get(at + 1)?])));
        match kind {
            0xe0 if part.starts_with(b"JFIF\0") => {
                density = f64::from(pair(8)?) * match part.get(7)? {
                    1 => 1.0,
                    2 => 2.54,
                    _ => 0.0,
                };
            }
            // The start of the picture, in one of its many ways. The three others are tables.
            0xc0..=0xcf if ![0xc4, 0xc8, 0xcc].contains(kind) => return Some((pair(3)?, pair(1)?, *part.get(5)?, density)),
            _ => {}
        }
        at += 4 + part.len();
    }
    None
}

pub fn from_jpegs(pictures: &[Vec<u8>]) -> Answer<Vec<u8>> {
    let mut file = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut places = Vec::new();
    let mut add = |file: &mut Vec<u8>, number: usize, head: String, data: &[u8]| {
        places.push((number, file.len()));
        file.extend(format!("{number} 0 obj\n{head}\n").bytes());
        if !data.is_empty() {
            file.extend(b"stream\n");
            file.extend(data);
            file.extend(b"\nendstream\n");
        }
        file.extend(b"endobj\n");
    };
    // 1 and 2 are the book and the list of its pages. Each page has three numbers of its own.
    let pages: Vec<String> = (0..pictures.len()).map(|at| format!("{} 0 R", 3 + at * 3)).collect();
    add(&mut file, 1, "<< /Type /Catalog /Pages 2 0 R >>".into(), &[]);
    add(&mut file, 2, format!("<< /Type /Pages /Kids [{}] /Count {} >>", pages.join(" "), pages.len()), &[]);
    for (at, picture) in pictures.iter().enumerate() {
        let (width, height, colors, density) = look(picture).ok_or("This picture cannot be added to a PDF")?;
        let density = if (36.0..=4800.0).contains(&density) { density } else { 300.0 };
        let (wide, high) = (f64::from(width) * 72.0 / density, f64::from(height) * 72.0 / density);
        let (page, words, image) = (3 + at * 3, 4 + at * 3, 5 + at * 3);
        let color = if colors == 1 { "/DeviceGray" } else { "/DeviceRGB" };
        let draw = format!("q {wide:.2} 0 0 {high:.2} 0 0 cm /P Do Q");
        add(
            &mut file, page,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {wide:.2} {high:.2}] /Contents {words} 0 R /Resources << /XObject << /P {image} 0 R >> >> >>"),
            &[],
        );
        add(&mut file, words, format!("<< /Length {} >>", draw.len()), draw.as_bytes());
        add(
            &mut file, image,
            format!("<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace {color} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>", picture.len()),
            picture,
        );
    }
    let start = file.len();
    let table: String = places.iter().map(|(_, place)| format!("{place:010} 00000 n \n")).collect();
    let count = places.len() + 1;
    file.extend(format!("xref\n0 {count}\n0000000000 65535 f \n{table}trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n").bytes());
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The head of a gray picture of 600 by 300 points, 150 in an inch.
    fn jpeg() -> Vec<u8> {
        let mut all = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16];
        all.extend(b"JFIF\0\x01\x01\x01\0\x96\0\x96\0\0");
        all.extend([0xff, 0xc0, 0, 11, 8, 1, 44, 2, 88, 1, 1, 0x11, 0, 0xff, 0xd9]);
        all
    }

    #[test]
    fn a_picture_says_its_size() {
        assert_eq!(look(&jpeg()), Some((600, 300, 1, 150.0)));
        assert_eq!(look(b"PNG"), None);
        assert_eq!(look(&jpeg()[..20]), None);
    }

    #[test]
    fn every_part_is_where_the_table_says() {
        let file = from_jpegs(&[jpeg(), jpeg()]).unwrap();
        let text = String::from_utf8_lossy(&file).into_owned();
        assert!(text.contains("/Count 2") && text.contains("/MediaBox [0 0 288.00 144.00]") && text.contains("/DeviceGray"));
        let find = |what: &str| file.windows(what.len()).position(|part| part == what.as_bytes()).unwrap();
        let start: usize = text.lines().rev().nth(1).unwrap().parse().unwrap();
        assert_eq!(start, find("xref\n0 9"));
        let table = String::from_utf8_lossy(&file[start..]).into_owned();
        for (number, line) in table.lines().skip(3).take(8).enumerate() {
            let place: usize = line[..10].parse().unwrap();
            assert_eq!(place, find(&format!("\n{} 0 obj", number + 1)) + 1, "{line}");
        }
        assert!(from_jpegs(&[b"no".to_vec()]).is_err());
    }
}
