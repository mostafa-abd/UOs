//! The pointer in another colour. The pictures are those of the image (Adwaita), black with a
//! white edge. A copy with the chosen colour goes into the home folder, in one size only, so it
//! stays small. Apps in Flatpak find it there too.

use crate::files::{home, why};
use crate::run::Answer;
use std::fs;
use std::path::{Path, PathBuf};

pub const STANDARD: &str = "Adwaita";
pub const NAME: &str = "Universal-Pointer";
const FROM: &str = "/usr/share/icons/Adwaita/cursors";
/// The kind of a picture in these files.
const PICTURE: u32 = 0xfffd_0002;
const HEAD: usize = 36;

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// The pictures of a file: their size, and all bytes with their own head.
fn pictures(file: &[u8]) -> Option<Vec<(u32, &[u8])>> {
    if file.get(..4)? != b"Xcur" {
        return None;
    }
    let (head, count) = (number(file, 4)? as usize, number(file, 12)?.min(4096) as usize);
    let mut found = Vec::new();
    for at in (0..count).map(|place| head + place * 12) {
        if number(file, at)? != PICTURE {
            continue;
        }
        let start = number(file, at + 8)? as usize;
        let (width, height) = (number(file, start + 16)? as usize, number(file, start + 20)? as usize);
        if width > 512 || height > 512 {
            return None;
        }
        found.push((number(file, at + 4)?, file.get(start..start + HEAD + width * height * 4)?));
    }
    (!found.is_empty()).then_some(found)
}

/// One point: blue, green, red and how solid it is, already multiplied with that.
fn paint(point: &[u8], colour: [u8; 3], edge: [u8; 3]) -> [u8; 4] {
    let [blue, green, red, solid] = [0, 1, 2, 3].map(|at| u32::from(point[at]));
    let same = [point[0], point[1], point[2], point[3]];
    if solid == 0 {
        return same;
    }
    let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
    // 0 is the body and 255 the edge.
    let light = (most * 255 / solid).min(255);
    // Signs with colours of their own stay, and so does the soft shadow.
    if (most - least) * 6 > solid || (solid < 100 && light < 128) {
        return same;
    }
    let part = |at: usize| ((u32::from(colour[at]) * (255 - light) + u32::from(edge[at]) * light) / 255 * solid / 255) as u8;
    [part(2), part(1), part(0), solid as u8]
}

/// White is lost around a light colour.
fn edge_for([red, green, blue]: [u8; 3]) -> [u8; 3] {
    let light = (u32::from(red) * 30 + u32::from(green) * 59 + u32::from(blue) * 11) / 100;
    if light > 190 { [0; 3] } else { [255; 3] }
}

/// The same file with the pictures of the nearest size only, in the colour.
fn repaint(file: &[u8], colour: [u8; 3], size: u32) -> Option<Vec<u8>> {
    let all = pictures(file)?;
    let nearest = all.iter().map(|(own, _)| *own).min_by_key(|own| own.abs_diff(size))?;
    let chosen: Vec<&[u8]> = all.iter().filter(|(own, _)| *own == nearest).map(|(_, bytes)| *bytes).collect();
    let edge = edge_for(colour);
    let mut out = b"Xcur".to_vec();
    for value in [16, 0x1_0000, chosen.len() as u32] {
        out.extend(value.to_le_bytes());
    }
    let mut place = 16 + chosen.len() * 12;
    for bytes in &chosen {
        for value in [PICTURE, nearest, place as u32] {
            out.extend(value.to_le_bytes());
        }
        place += bytes.len();
    }
    for bytes in chosen {
        out.extend(&bytes[..HEAD]);
        out.extend(bytes[HEAD..].chunks_exact(4).flat_map(|point| paint(point, colour, edge)));
    }
    Some(out)
}

fn place() -> PathBuf {
    home().join(".local/share/icons").join(NAME)
}

/// Makes the pointer, unless the same one is there already.
pub fn make(colour: [u8; 3], size: u64) -> Answer<()> {
    let place = place();
    let about = format!("[Icon Theme]\nName=Universal Pointer\nComment={colour:?} {size}\nInherits={STANDARD}\n");
    if fs::read_to_string(place.join("index.theme")).is_ok_and(|text| text == about) {
        return Ok(());
    }
    let new = place.with_extension("new");
    let _ = fs::remove_dir_all(&new);
    copy(Path::new(FROM), &new.join("cursors"), colour, size as u32)?;
    fs::write(new.join("index.theme"), about).map_err(why)?;
    let _ = fs::remove_dir_all(&place);
    fs::rename(new, place).map_err(why)
}

fn copy(from: &Path, to: &Path, colour: [u8; 3], size: u32) -> Answer<()> {
    fs::create_dir_all(to).map_err(why)?;
    let mut count = 0;
    for entry in fs::read_dir(from).map_err(why)?.flatten() {
        let (old, new) = (entry.path(), to.join(entry.file_name()));
        if let Ok(target) = fs::read_link(&old) {
            // Many names stand for the same pointer. All of them are in this folder.
            if target.components().count() == 1 {
                std::os::unix::fs::symlink(target, new).map_err(why)?;
            }
        } else if let Some(bytes) = fs::read(&old).ok().and_then(|file| repaint(&file, colour, size)) {
            fs::write(new, bytes).map_err(why)?;
            count += 1;
        }
    }
    if count == 0 { Err("The pictures of the pointer were not found".into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with one point in two sizes.
    fn sample(points: &[(u32, [u8; 4])]) -> Vec<u8> {
        let mut file = b"Xcur".to_vec();
        for value in [16, 0x1_0000, points.len() as u32] {
            file.extend(u32::to_le_bytes(value));
        }
        for (at, (size, _)) in points.iter().enumerate() {
            for value in [PICTURE, *size, (16 + points.len() * 12 + at * 40) as u32] {
                file.extend(value.to_le_bytes());
            }
        }
        for (size, point) in points {
            for value in [HEAD as u32, PICTURE, *size, 1, 1, 1, 0, 0, 0] {
                file.extend(value.to_le_bytes());
            }
            file.extend(point);
        }
        file
    }

    #[test]
    fn the_body_gets_the_colour_and_the_edge_stays_white() {
        let red = [255, 0, 0];
        assert_eq!(paint(&[0, 0, 0, 255], red, [255; 3]), [0, 0, 255, 255]);
        assert_eq!(paint(&[255, 255, 255, 255], red, [255; 3]), [255, 255, 255, 255]);
        assert_eq!(paint(&[0, 0, 0, 40], red, [255; 3]), [0, 0, 0, 40], "the shadow");
        assert_eq!(paint(&[0, 200, 0, 255], red, [255; 3]), [0, 200, 0, 255], "a green plus");
        assert_eq!((edge_for([255, 220, 0]), edge_for([10, 122, 255])), ([0; 3], [255; 3]));
    }

    #[test]
    fn one_size_is_kept() {
        let file = sample(&[(24, [0, 0, 0, 255]), (48, [255, 255, 255, 255]), (96, [0, 0, 0, 255])]);
        let new = repaint(&file, [255, 0, 0], 50).unwrap();
        let found = pictures(&new).unwrap();
        assert_eq!((found.len(), found[0].0, &found[0].1[HEAD..]), (1, 48, &[255u8; 4][..]));
        for broken in [&file[..60], b"Xcur", b"", b"nothing of the kind"] {
            assert!(repaint(broken, [0; 3], 24).is_none());
        }
    }
}
