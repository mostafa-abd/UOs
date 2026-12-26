//! The other drives of the old computer that are inside this one. Programs from Windows can have parts
//! on them, and the files that the program for Windows has put together can be there too. Nobody but
//! root opens a disk inside the computer, so the keeper does it: only for reading, only for the first
//! account, and only on a computer where this system took the place of a Windows.

use crate::people::Person;
use crate::run::{run, Answer};
use crate::{has_windows, windows};
use serde_json::{json, Value};

const PLACES: &str = "/run/universal-os/old-drives";
/// The formats that Windows gives to a drive for files, and what opens them here.
const FORMATS: [(&str, &str); 2] = [("ntfs", "ntfs-3g"), ("exfat", "exfat")];

/// What opens a partition, or nothing when it is not a drive of Windows.
fn command(part: &str, format: &str, asker: &Person) -> Option<Vec<String>> {
    let (_, kind) = FORMATS.iter().find(|(name, _)| *name == format)?;
    let name = part.strip_prefix("/dev/").filter(|name| !name.is_empty() && name.bytes().all(|letter| letter.is_ascii_alphanumeric()))?;
    let options = format!("--options=ro,nosuid,nodev,noexec,uid={},gid={},umask=0077", asker.uid, asker.gid);
    // They belong to units of their own, so they stay when this service ends.
    let all = ["systemd-mount", "--quiet", "--collect", "--fsck=no", &format!("--type={kind}"), &options, part, &format!("{PLACES}/{name}")];
    Some(all.map(str::to_owned).to_vec())
}

/// Opens those that are not open yet. One that cannot be opened does not stop the others, and is named.
pub fn open(asker: &Person) -> Answer<Value> {
    let own = windows::own_part().ok_or("This system did not take the place of Windows")?;
    let list = run("lsblk", &["--json", "--tree", "--output", "NAME,KNAME,PATH,TYPE,RM,HOTPLUG,TRAN,FSTYPE"], 20)?;
    let list: Value = serde_json::from_str(&list).map_err(|error| error.to_string())?;
    let mut closed = Vec::new();
    for (part, format) in has_windows::partitions(&list) {
        // The partition of Windows itself has a place of its own.
        if own.as_deref() == Some(part.as_str()) || !windows::places(&part).is_empty() {
            continue;
        }
        let Some(command) = command(&part, &format, asker) else { continue };
        let args: Vec<&str> = command[1..].iter().map(String::as_str).collect();
        if let Err(reason) = run(&command[0], &args, 120) {
            eprintln!("{part} could not be opened: {reason}");
            closed.push(part);
        }
    }
    Ok(json!({ "closed": closed }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person() -> Person {
        Person { user: "live".into(), name: "Live".into(), uid: 1000, gid: 1000, home: "/home/live".into() }
    }

    #[test]
    fn drives_of_windows_open_only_for_reading_and_for_one_person() {
        let command = |part: &str, format: &str| command(part, format, &person());
        let ntfs = command("/dev/nvme0n1p5", "ntfs").unwrap();
        assert_eq!(ntfs[4..], ["--type=ntfs-3g", "--options=ro,nosuid,nodev,noexec,uid=1000,gid=1000,umask=0077", "/dev/nvme0n1p5", "/run/universal-os/old-drives/nvme0n1p5"]);
        assert!(command("/dev/sdb1", "exfat").unwrap().contains(&"--type=exfat".to_owned()));
        // The start partition, our own ones, locked ones, and names that are no partition.
        for (part, format) in [("/dev/sda1", "vfat"), ("/dev/sda3", "btrfs"), ("/dev/sda4", "BitLocker"), ("/dev/mapper/system", "ntfs"), ("/dev/", "ntfs"), ("--help", "ntfs")] {
            assert_eq!(command(part, format), None, "{part}");
        }
    }

    /// UOS_PARTS are partitions that a script has made.
    #[test]
    #[ignore = "opens the partitions that UOS_PARTS names"]
    fn trial() {
        for part in std::env::var("UOS_PARTS").unwrap().split(' ') {
            assert!(part.starts_with("/dev/loop"), "never a real disk");
            let command = command(part, "ntfs", &person()).unwrap();
            run(&command[0], &command[1..].iter().map(String::as_str).collect::<Vec<_>>(), 120).unwrap();
            println!("{part}: {:?}", windows::places(part));
        }
    }
}
