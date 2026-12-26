//! The room of the old Windows becomes a second part of the system. When the disk is encrypted, that
//! part has a lock of its own, and its key lies in the first part, in sectors that btrfs never uses.
//! So whoever opens the first one with the password or the recovery key has both, and nothing changes
//! when the password does. The start image looks for it by its label:
//! image/config/includes.chroot/etc/initramfs-tools/scripts/local-premount/universal-os-joined

use crate::run::{run_with, Answer};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::FileExt;

/// The label of the second part, when it is encrypted.
pub const LABEL: &str = "universal-os-joined";
/// Opened, it is /dev/mapper/<this>.
pub const OPENED: &str = "system-joined";
/// The first 64 KB of a btrfs belong to whoever starts the computer from it. Nobody does that here.
const PLACE: u64 = 4096;
const MARK: &[u8; 16] = b"UOS-JOINED-KEY-1";
/// In letters, so that it never looks like the start of another file system.
const LENGTH: usize = 128;

/// Makes the key. This is done before the system is used for the first time.
pub fn prepare(system: &str) -> Answer<()> {
    let why = |error: std::io::Error| format!("The key for additional space could not be written ({error})");
    let mut random = [0; LENGTH / 2];
    File::open("/dev/urandom").and_then(|mut source| source.read_exact(&mut random)).map_err(why)?;
    let key: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    let disk = OpenOptions::new().write(true).open(system).map_err(why)?;
    disk.write_all_at(&[&MARK[..], key.as_bytes()].concat(), PLACE).and_then(|()| disk.sync_all()).map_err(why)
}

pub fn key(system: &str) -> Answer<String> {
    let none = "This system has no key for additional space";
    let mut bytes = [0; MARK.len() + LENGTH];
    File::open(system).and_then(|disk| disk.read_exact_at(&mut bytes, PLACE)).map_err(|error| format!("{none} ({error})"))?;
    let key = bytes.strip_prefix(MARK).filter(|key| key.iter().all(u8::is_ascii_hexdigit)).ok_or(none)?;
    String::from_utf8(key.to_vec()).map_err(|_| none.into())
}

/// Nobody can guess the key, so one guess may be quick, and the start does not wait for it.
fn lock(part: &str) -> [&str; 14] {
    ["luksFormat", "--batch-mode", "--type", "luks2", "--cipher", "aes-xts-plain64", "--key-size", "512", "--pbkdf", "pbkdf2", "--label", LABEL, "--key-file=-", part]
}

/// Locks a partition with the key, opens it, and gives its new name.
pub fn encrypt(part: &str, key: &str) -> Answer<String> {
    run_with("cryptsetup", &lock(part), Some(key), 300)?;
    run_with("cryptsetup", &["open", "--type", "luks2", "--allow-discards", "--key-file=-", part, OPENED], Some(key), 120)?;
    Ok(format!("/dev/mapper/{OPENED}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_lies_where_btrfs_never_writes() {
        let path = std::env::temp_dir().join(format!("uos-joined-{}", std::process::id()));
        std::fs::write(&path, vec![1; 1 << 20]).unwrap();
        let system = path.to_str().unwrap();
        assert!(key(system).is_err());
        prepare(system).unwrap();
        let first = key(system).unwrap();
        assert_eq!(first.len(), LENGTH);
        let bytes = std::fs::read(&path).unwrap();
        let end = PLACE as usize + MARK.len() + LENGTH;
        assert!(end < 64 << 10, "the notes of btrfs begin there");
        assert!(bytes[..PLACE as usize].iter().chain(&bytes[end..]).all(|byte| *byte == 1));
        prepare(system).unwrap();
        assert_ne!(key(system).unwrap(), first);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn the_start_image_knows_the_same_place() {
        let script = include_str!("../../image/config/includes.chroot/etc/initramfs-tools/scripts/local-premount/universal-os-joined");
        for text in [format!("LABEL={LABEL}"), format!(" {OPENED}"), String::from_utf8_lossy(MARK).into_owned()] {
            assert!(script.contains(&text), "{text}");
        }
        assert!(script.contains(&format!("skip={PLACE} count={}", MARK.len() + LENGTH)));
        assert!(lock("/dev/x").contains(&"--key-file=-"), "the key is never an argument");
    }
}
