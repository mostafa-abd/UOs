//! The round window buttons in Android. It draws the title bars of its windows itself, inside each
//! app, so an overlay of Android changes these drawings: image/android-frames.

use crate::android_facts::WORK;
use std::path::Path;
use std::{fs, io};

const OURS: &str = "/usr/share/universal-os/android/frames.apk";
/// Waydroid lays the folder "overlay" over the files of Android when it starts.
const PLACE: &str = "overlay/system/product/overlay";
const NAME: &str = "UniversalOSFrames.apk";

fn copy_in(ours: &Path, work: &Path) -> io::Result<()> {
    let new = fs::read(ours)?;
    let folder = work.join(PLACE);
    let file = folder.join(NAME);
    if fs::read(&file).is_ok_and(|old| old == new) {
        return Ok(());
    }
    fs::create_dir_all(&folder)?;
    let half = folder.join(".frames");
    fs::write(&half, new)?;
    fs::rename(half, file)
}

/// Runs before each start. Without it Android works as well, with buttons of its own.
pub fn copy() {
    if let Err(error) = copy_in(Path::new(OURS), Path::new(WORK)) {
        eprintln!("The window buttons of Android stay as they are: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_overlay_takes_the_place_of_the_old_one() {
        let base = std::env::temp_dir().join(format!("uos-frames-{}", std::process::id()));
        let (ours, work) = (base.join("frames.apk"), base.join("work"));
        fs::create_dir_all(&base).unwrap();
        let file = work.join(PLACE).join(NAME);
        assert!(copy_in(&ours, &work).is_err());
        assert!(!work.exists());
        for text in ["first", "second", "second"] {
            fs::write(&ours, text).unwrap();
            copy_in(&ours, &work).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), text);
            assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
        }
        fs::remove_dir_all(&base).unwrap();
    }
}
