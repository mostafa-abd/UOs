//! Names that are too long for the disk. Windows allows 255 letters and Linux 255 bytes, so a name of
//! 128 Arabic letters does not fit any more. The same name always gets the same short form: whoever
//! puts a file in place and whoever looks for it later both ask here.
//!
//! "a very long name.mp4" -> "a very lo~1a2b3c4d.mp4", with the start of the SHA-256 of the whole name.

use ring::digest::{digest, SHA256};
use std::borrow::Cow;
use std::path::{Component, Path, PathBuf};

/// Bytes that a name can have.
pub const MOST: usize = 255;
/// An ending such as ".mp4" stays when it is not longer than this, with its dot.
const ENDING: usize = 16;

/// The name as it is written on the disk. One that fits stays as it is.
pub fn fit(name: &str) -> Cow<'_, str> {
    if name.len() <= MOST {
        return Cow::Borrowed(name);
    }
    let sum = digest(&SHA256, name.as_bytes());
    let mark: String = sum.as_ref()[..4].iter().map(|byte| format!("{byte:02x}")).collect();
    let ending = name.rfind('.').map_or("", |dot| &name[dot..]);
    let ending = if ending.len() <= ENDING { ending } else { "" };
    let mut end = MOST - 1 - mark.len() - ending.len();
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    Cow::Owned(format!("{}~{mark}{ending}", &name[..end]))
}

/// The same for each part of a path. A part that is not text cannot have come from Windows, and stays.
pub fn fit_path(path: &Path) -> PathBuf {
    let part = |part: Component| match part.as_os_str().to_str() {
        Some(name) => PathBuf::from(fit(name).as_ref()),
        None => part.as_os_str().into(),
    };
    path.components().map(part).collect()
}

/// How many parts of a path had to be shortened.
pub fn count(path: &Path) -> usize {
    path.components().filter(|part| part.as_os_str().to_str().is_some_and(|name| name.len() > MOST)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 25 letters and 5 spaces.
    const PART: &str = "محاضرات الفصل الأول كاملة مع ";

    fn long(end: &str) -> String {
        PART.repeat(6) + end
    }

    #[test]
    fn a_name_that_fits_stays() {
        for name in ["", "a.txt", &"ب".repeat(127), &"x".repeat(255)] {
            assert_eq!(fit(name), name);
        }
    }

    #[test]
    fn a_long_name_is_cut_between_two_letters() {
        for end in ["الشرح.mp4", "xالشرح.mp4", "بلا نهاية", ".", ".an-ending-that-is-far-too-long", ".نهاية"] {
            let (name, short) = (long(end), fit(&long(end)).into_owned());
            assert!(name.chars().count() < 256 && name.len() > MOST);
            assert!((MOST - 1..=MOST).contains(&short.len()), "{}", short.len());
            let (start, rest) = short.rsplit_once('~').unwrap();
            assert!(name.starts_with(start) && rest[..8].bytes().all(|letter| letter.is_ascii_hexdigit()));
            assert_eq!(fit(&short), short);
        }
        assert!(fit(&long(".mp4")).ends_with(".mp4") && fit(&long(".نهاية")).ends_with(".نهاية"));
        assert!(!fit(&long(".an-ending-that-is-far-too-long")).contains("ending"));
        // Only the end is different, and the short names are different too.
        assert_ne!(fit(&long("1.mp4")), fit(&long("2.mp4")));
    }

    /// Whoever reads old notes needs the same answer after every update.
    #[test]
    fn the_form_never_changes() {
        assert_eq!(fit(&"a".repeat(300)), format!("{}~{}", "a".repeat(246), "9835fa6b"));
        assert_eq!(fit(&("a".repeat(296) + ".mp4")).len(), 255);
    }

    #[test]
    fn each_part_of_a_path_fits() {
        let path = Path::new("Videos").join(long("")).join("short").join(long(".mp4"));
        let short = fit_path(&path);
        assert!(short.starts_with("Videos") && short.components().all(|part| part.as_os_str().len() <= MOST));
        assert_eq!((count(&path), count(&short), short.components().count()), (2, 0, 4));
        assert_eq!(fit_path(Path::new("/a/b")), Path::new("/a/b"));
        // The disk takes it.
        let folder = std::env::temp_dir().join(format!("uos-long-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(std::fs::write(folder.join(long(".mp4")), "x").is_err());
        std::fs::write(folder.join(fit(&long(".mp4")).as_ref()), "x").unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
