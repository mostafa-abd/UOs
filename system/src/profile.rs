//! The browser profile of the shell. All that matters in it has a second home (saved.rs), so a
//! profile that cannot be used makes room for a new one, and the page takes everything from there:
//! after three starts in a row that ended soon, and after going back to an older Brave, which may
//! not read what the newer one has written.

use crate::run::run;
use crate::{safe, saved};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const TRIES: u32 = 3;
/// A desktop that is there for so long has a profile that works.
const GOOD: Duration = Duration::from_secs(60);

fn numbers(version: &str) -> Vec<u32> {
    version.trim().split('.').map_while(|part| part.parse().ok()).collect()
}

/// "143.1.85.118" is Brave 1.85.118 with the parts of Chromium 143. This is how a profile names the
/// version that wrote it last, and the package has only the second half.
fn is_from_newer(last: &str, package: &str) -> bool {
    let (last, now) = (numbers(last), numbers(package));
    last.len() == 4 && now.len() == 3 && last[1..] > now[..]
}

/// "--user-data-dir=/home/mona/.config/universal-os/shell" among the options of the browser.
fn place(options: &[OsString]) -> Option<PathBuf> {
    let name = options.iter().filter_map(|option| option.to_str()).find_map(|option| option.strip_prefix("--user-data-dir="))?;
    Some(PathBuf::from(name))
}

/// Counts the starts that did not last.
fn notes(profile: &Path) -> PathBuf {
    profile.with_extension("starts")
}

/// Whether a new profile is needed. Notes that one more start begins.
fn is_used_up(profile: &Path, package: &str) -> bool {
    let starts: u32 = fs::read_to_string(notes(profile)).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0);
    let last = fs::read_to_string(profile.join("Last Version")).unwrap_or_default();
    let is_bad = starts >= TRIES || is_from_newer(&last, package);
    let starts = if is_bad { 1 } else { starts + 1 };
    let _ = fs::create_dir_all(profile).and_then(|()| safe::write(&notes(profile), starts.to_string().as_bytes(), 0o600));
    is_bad
}

/// The last one is kept beside it, for the case that somebody wants to look into it.
fn renew(profile: &Path) -> std::io::Result<()> {
    let old = profile.with_extension("old");
    let _ = fs::remove_dir_all(&old);
    fs::rename(profile, &old)
}

/// Runs before the browser, with its options.
pub fn prepare(options: &[OsString]) {
    let Some(profile) = place(options) else { return };
    let package = run("dpkg-query", &["--show", "--showformat=${Version}", "brave-browser"], 10).unwrap_or_default();
    // Without the second home, the data in it would be gone.
    if !is_used_up(&profile, &package) || !saved::is_there() {
        return;
    }
    eprintln!("The browser profile of the desktop is not used any more. A new one takes its place");
    if let Err(error) = renew(&profile) {
        eprintln!("It could not be moved away: {error}");
    }
}

/// Runs beside the desktop. When that ends early, this ends with it, and the start stays counted.
pub fn watch(options: &[OsString]) {
    std::thread::sleep(GOOD);
    if let Some(profile) = place(options) {
        let _ = fs::remove_file(notes(&profile));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_of_a_newer_brave_is_known() {
        assert!(is_from_newer("143.1.86.2\n", "1.85.118"));
        assert!(!is_from_newer("143.1.85.118", "1.85.118"));
        assert!(!is_from_newer("142.1.84.140", "1.85.118"));
        assert!(!is_from_newer("", "1.85.118") && !is_from_newer("143.1.86.2", ""));
    }

    #[test]
    fn a_profile_that_never_shows_the_desktop_is_replaced() {
        let base = std::env::temp_dir().join(format!("uos-profile-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let profile = place(&["--kiosk".into(), format!("--user-data-dir={}/shell", base.display()).into()]).unwrap();
        for _ in 0..TRIES {
            assert!(!is_used_up(&profile, "1.85.118"));
        }
        fs::write(profile.join("broken"), "x").unwrap();
        assert!(is_used_up(&profile, "1.85.118"));
        renew(&profile).unwrap();
        assert!(!profile.exists() && base.join("shell.old/broken").exists());
        assert!(!is_used_up(&profile, "1.85.118"), "the new one gets as many tries");
        fs::remove_file(notes(&profile)).unwrap();
        fs::write(profile.join("Last Version"), "143.1.86.2").unwrap();
        assert!(is_used_up(&profile, "1.85.118"));
        renew(&profile).unwrap();
        fs::remove_dir_all(base).unwrap();
    }
}
