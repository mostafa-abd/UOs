//! Names of disks. Each format has its own rules for them.

use crate::run::Answer;

/// Signs that a name on a FAT disk cannot have.
const NOT_ON_FAT: &str = "\"*+,./:;<=>?[\\]|";

/// Whether a disk with this format can get another name here.
pub fn can_change(format: &str) -> bool {
    longest(format).is_some()
}

/// How many signs a name can have.
fn longest(format: &str) -> Option<usize> {
    match format {
        "vfat" | "exfat" => Some(11),
        "ext2" | "ext3" | "ext4" => Some(16),
        "ntfs" => Some(32),
        "btrfs" => Some(60),
        _ => None,
    }
}

/// The name as the disk takes it, or why it does not take it.
pub fn fit(name: &str, format: &str) -> Answer<String> {
    let name = name.trim();
    let most = longest(format).ok_or("The name of a disk with this format cannot be changed here")?;
    if name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control) || name.contains('/') {
        return Err("This name cannot be used for a disk".into());
    }
    let length = match format {
        // These count the bytes of a name, the others its letters.
        "ext2" | "ext3" | "ext4" => name.len(),
        _ => name.encode_utf16().count(),
    };
    if length > most {
        return Err(format!("This name is too long. This disk accepts names of up to {most} characters"));
    }
    if format == "vfat" {
        if !name.is_ascii() || name.contains(|sign| NOT_ON_FAT.contains(sign)) {
            return Err("This disk only accepts names with the letters A to Z, numbers and spaces".into());
        }
        return Ok(name.to_ascii_uppercase());
    }
    Ok(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_to_fit_the_format() {
        assert_eq!(fit("  Photos 24 ", "vfat").unwrap(), "PHOTOS 24");
        assert_eq!(fit("Photos", "exfat").unwrap(), "Photos");
        assert_eq!(fit("صور العائلة", "ntfs").unwrap(), "صور العائلة");
        assert!(fit("صور", "vfat").is_err());
        assert!(fit("a/b", "vfat").is_err() && fit("what?", "vfat").is_err());
        assert!(fit("twelve letter", "vfat").is_err() && fit("twelve letter", "exfat").is_err());
        assert!(fit("صور العائلة", "ext4").is_err(), "more than 16 bytes");
    }

    #[test]
    fn a_name_is_never_an_option_of_a_program() {
        for name in ["-n", "--help", "", "  ", "a\nb", "a/b"] {
            assert!(fit(name, "ext4").is_err(), "{name:?}");
        }
        assert!(fit("Disc", "iso9660").is_err() && !can_change("udf") && can_change("vfat"));
    }
}
