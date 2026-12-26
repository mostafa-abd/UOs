//! Disks as a whole: a disk image onto a USB stick, erasing, names and repairs, and a check of the
//! disk that the system is on. A disk that the system uses is never touched. One that is inside
//! the computer needs the password, which main.rs asks for.

use crate::password;
use crate::run::{run, run_with, words_of, Answer};
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const PART: usize = 4 << 20;
const CHECK: &str = "universal-os-check.service";

/* ---------- Which disk ---------- */

#[derive(Debug, PartialEq)]
struct Target {
    device: String,
    /// The disk that a partition is on, or the disk itself.
    disk: String,
    /// It can be pulled out.
    loose: bool,
}

/// "sdb" or "sdb1", from "/dev/sdb1".
fn target(device: &str, blocks: &Path) -> Answer<Target> {
    let name = device.strip_prefix("/dev/").unwrap_or_default();
    let good = !name.is_empty() && name.len() < 32 && name.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let real = |start: &str| ["sd", "nvme", "mmcblk", "vd"].iter().any(|kind| start.starts_with(kind));
    if !good || !real(name) {
        return Err("This disk is no longer available".into());
    }
    let disks = fs::read_dir(blocks).into_iter().flatten().flatten().filter_map(|entry| entry.file_name().into_string().ok());
    let disk = disks.filter(|disk| name == disk || blocks.join(disk).join(name).is_dir()).max_by_key(String::len);
    let disk = disk.ok_or("This disk is no longer available")?;
    let folder = blocks.join(&disk);
    let is_removable = fs::read_to_string(folder.join("removable")).is_ok_and(|text| text.trim() == "1");
    let is_usb = folder.canonicalize().is_ok_and(|place| place.to_string_lossy().contains("/usb"));
    Ok(Target { device: format!("/dev/{name}"), disk: format!("/dev/{disk}"), loose: is_removable || is_usb })
}

/// Everything on it that is in use, as lsblk writes it: one place in each line.
fn is_used(device: &str) -> bool {
    let Ok(text) = run("lsblk", &["--noheadings", "--raw", "--output", "TYPE,MOUNTPOINTS", device], 20) else { return true };
    text.lines().any(|line| {
        let (kind, places) = line.split_once(' ').unwrap_or((line, ""));
        kind == "crypt" || kind == "lvm" || kind.starts_with("raid") || !places.trim().is_empty()
    })
}

fn find(uid: u32, device: &str, password: &str) -> Answer<Target> {
    let target = target(device, Path::new("/sys/block"))?;
    if !target.loose {
        password::check(uid, password)?;
    }
    if is_used(&target.device) {
        return Err("This disk is in use. First eject it".into());
    }
    Ok(target)
}

fn settle(target: &Target) {
    let _ = run("blockdev", &["--rereadpt", &target.disk], 20);
    let _ = run("udevadm", &["settle", "--timeout=10"], 15);
}

/* ---------- A disk image onto a stick ---------- */

/// The image, if it is a file of the user. Links are not followed, so it is the file it seems to be.
/// It is looked at before it is really opened: a pipe would wait for somebody to write, and some
/// devices begin to work.
fn image(uid: u32, file: &str) -> Answer<(File, u64)> {
    let found = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_PATH).open(file).map_err(|_| "This file cannot be read")?;
    let about = found.metadata().map_err(|error| error.to_string())?;
    if !about.is_file() || about.uid() != uid || about.len() < 1024 {
        return Err("This is not a disk image".into());
    }
    let mut input = File::open(format!("/proc/self/fd/{}", found.as_raw_fd())).map_err(|_| "This file cannot be read")?;
    let mut start = [0; 512];
    input.read_exact(&mut start).map_err(|error| error.to_string())?;
    let mut disc = [0; 5];
    let is_disc = input.seek(SeekFrom::Start(32769)).and_then(|_| input.read_exact(&mut disc)).is_ok() && &disc == b"CD001";
    if is_disc && start[510..] != [0x55, 0xaa] {
        return Err("This image can only start from a disc, not from a USB stick. This applies to Windows images. The provider of the system has a tool for USB sticks".into());
    }
    input.seek(SeekFrom::Start(0)).map_err(|error| error.to_string())?;
    Ok((input, about.len()))
}

fn fill(input: &mut impl Read, part: &mut [u8]) -> std::io::Result<usize> {
    let mut end = 0;
    while end < part.len() {
        match input.read(&mut part[end..])? {
            0 => break,
            size => end += size,
        }
    }
    Ok(end)
}

/// Copies, or compares when `check` is true. Tells how much of a hundred is done.
fn pass(input: &mut File, stick: &mut File, size: u64, check: bool, mut tell: impl FnMut(u64)) -> std::io::Result<bool> {
    input.seek(SeekFrom::Start(0))?;
    stick.seek(SeekFrom::Start(0))?;
    let (mut one, mut other) = (vec![0; PART], vec![0; PART]);
    let (mut done, mut told) = (0, u64::MAX);
    loop {
        let count = fill(input, &mut one)?;
        if count == 0 {
            return Ok(true);
        }
        if check {
            if fill(stick, &mut other[..count])? != count || one[..count] != other[..count] {
                return Ok(false);
            }
        } else {
            stick.write_all(&one[..count])?;
            // Without this, all of it would wait in memory and the numbers would mean nothing.
            if done / (64 << 20) != (done + count as u64) / (64 << 20) {
                stick.sync_data()?;
            }
        }
        done += count as u64;
        let percent = done * 100 / size.max(1);
        if percent != told {
            tell(percent);
            told = percent;
        }
    }
}

pub fn write(uid: u32, file: &str, disk: &str, mut tell: impl FnMut(Value)) -> Answer<()> {
    let target = target(disk, Path::new("/sys/block"))?;
    if !target.loose || target.device != target.disk {
        return Err("Images are only written to USB sticks and other removable disks".into());
    }
    if is_used(&target.disk) {
        return Err("This disk is in use. First eject it".into());
    }
    let (mut input, size) = image(uid, file)?;
    let why = |error: std::io::Error| match error.raw_os_error() {
        Some(libc::EBUSY) => "This disk is in use. First eject it".to_owned(),
        Some(libc::ENOSPC) => "The image is larger than this disk".to_owned(),
        _ => format!("The disk could not be written ({error})"),
    };
    // Alone: a disk that something else has open is refused.
    let mut stick = OpenOptions::new().read(true).write(true).custom_flags(libc::O_EXCL).open(&target.disk).map_err(why)?;
    if stick.seek(SeekFrom::End(0)).map_err(why)? < size {
        return Err("The image is larger than this disk".into());
    }
    pass(&mut input, &mut stick, size, false, |percent| tell(json!({ "step": "write", "percent": percent }))).map_err(why)?;
    stick.sync_all().map_err(why)?;
    // What is read now has to come from the stick, not from memory.
    unsafe { libc::posix_fadvise(stick.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
    let is_same = pass(&mut input, &mut stick, size, true, |percent| tell(json!({ "step": "check", "percent": percent }))).map_err(why)?;
    drop(stick);
    settle(&target);
    if is_same { Ok(()) } else { Err("The disk does not contain what was written to it. It may be defective, or smaller than it reports".into()) }
}

/* ---------- Erasing, names, repairs ---------- */

fn good_name(name: &str, most: usize) -> Answer<String> {
    let name: String = name.trim().chars().filter(|letter| !letter.is_control() && !"\\/:*?\"<>|,;+=[]".contains(*letter)).collect();
    let end = name.char_indices().map(|(at, letter)| at + letter.len_utf8()).take_while(|end| *end <= most).last().unwrap_or(0);
    if name.starts_with('-') { Err("This name cannot be used".into()) } else { Ok(name[..end].to_owned()) }
}

/// The top folder of a disk of Linux belongs to whoever erased it.
const OWNER: &str = "root_owner=";

/// The program that makes a file system, the letters its names may have, and the kind of partition.
fn maker(format: &str) -> Option<(&'static str, &'static [&'static str], &'static str, usize)> {
    // Windows and Mac look at the kind of a partition before they look into it.
    const DATA: &str = "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7";
    const LINUX: &str = "0FC63DAF-8483-4772-8E79-3D69D8477DE4";
    Some(match format {
        "exfat" => ("mkfs.exfat", &["-L"], DATA, 15),
        "fat" => ("mkfs.vfat", &["-F", "32", "-n"], DATA, 11),
        "ntfs" => ("mkfs.ntfs", &["--fast", "--force", "--label"], DATA, 32),
        "ext4" => ("mkfs.ext4", &["-q", "-F", "-m", "0", "-E", OWNER, "-L"], LINUX, 16),
        _ => return None,
    })
}

fn partition(disk: &str, number: usize) -> String {
    let gap = if disk.ends_with(|letter: char| letter.is_ascii_digit()) { "p" } else { "" };
    format!("{disk}{gap}{number}")
}

fn make(uid: u32, device: &str, format: &str, name: &str) -> Answer<()> {
    let (program, args, _, most) = maker(format).ok_or("Unknown format")?;
    let name = good_name(name, most)?;
    let name = if name.is_empty() { "Disk".to_owned() } else if format == "fat" { name.to_uppercase() } else { name };
    let owner = format!("{OWNER}{uid}:{uid}");
    let args: Vec<&str> = args.iter().map(|arg| if *arg == OWNER { owner.as_str() } else { arg }).chain([name.as_str(), device]).collect();
    run(program, &args, 600).map(drop).map_err(|reason| format!("The disk could not be erased ({reason})"))
}

/// Erases a disk, or one partition of it. With a secret, nobody can read it without that. `parts`
/// divides a disk into so many of the same size.
pub fn erase(uid: u32, device: &str, format: &str, name: &str, secret: &str, parts: usize, password: &str) -> Answer<()> {
    let (_, _, kind, _) = maker(format).ok_or("Unknown format")?;
    if !(1..=4).contains(&parts) || (!secret.is_empty() && secret.chars().count() < 8) {
        return Err(if parts > 4 || parts == 0 { "Unknown request".into() } else { "The password needs at least 8 characters".into() });
    }
    let target = find(uid, device, password)?;
    let mut places = vec![target.device.clone()];
    if target.device == target.disk {
        run("wipefs", &["--all", "--force", &target.disk], 60)?;
        let size = run("blockdev", &["--getsize64", &target.disk], 10)?.trim().parse::<u64>().map_err(|error| error.to_string())?;
        let each = (size >> 20).saturating_sub(4) / parts as u64;
        let kind = if secret.is_empty() { kind } else { "CA7D7CCB-63ED-4C53-861C-1742536059CC" };
        let lines: String = (1..=parts).map(|at| if at == parts { format!("type={kind}\n") } else { format!("size={each}MiB, type={kind}\n") }).collect();
        run_with("sfdisk", &["--quiet", "--wipe", "always", "--wipe-partitions", "always", &target.disk], Some(&format!("label: gpt\n{lines}")), 60)?;
        settle(&target);
        places = (1..=parts).map(|at| partition(&target.disk, at)).collect();
    } else {
        run("wipefs", &["--all", "--force", &target.device], 60)?;
    }
    for (at, place) in places.iter().enumerate() {
        let name = if at == 0 { name.to_owned() } else { format!("{name} {}", at + 1) };
        if secret.is_empty() {
            make(uid, place, format, &name)?;
        } else {
            lock(uid, place, format, &name, secret)?;
        }
    }
    settle(&target);
    Ok(())
}

/// A part that asks for a password before it shows anything. Linux opens it, and nothing else.
fn lock(uid: u32, place: &str, format: &str, name: &str, secret: &str) -> Answer<()> {
    let label = good_name(name, 40)?;
    let vault = "universal-os-erase";
    run_with("cryptsetup", &["luksFormat", "--batch-mode", "--type", "luks2", "--label", &label, "--key-file", "-", place], Some(secret), 120)?;
    run_with("cryptsetup", &["open", "--key-file", "-", place, vault], Some(secret), 120)?;
    let result = make(uid, &format!("/dev/mapper/{vault}"), format, name);
    let _ = run("udevadm", &["settle", "--timeout=10"], 15);
    // Whoever has opened it already can go on with it.
    run("cryptsetup", &["close", "--deferred", vault], 60)?;
    result
}

fn format_of(device: &str) -> String {
    run("blkid", &["--probe", "--match-tag", "TYPE", "--output", "value", device], 20).unwrap_or_default().trim().to_owned()
}

pub fn label(uid: u32, device: &str, name: &str, password: &str) -> Answer<()> {
    let target = find(uid, device, password)?;
    let name = |most| good_name(name, most).and_then(|name| if name.is_empty() { Err("The disk needs a name".to_owned()) } else { Ok(name) });
    let device = target.device.as_str();
    match format_of(device).as_str() {
        "vfat" => run("fatlabel", &[device, &name(11)?.to_uppercase()], 30),
        "exfat" => run("exfatlabel", &[device, &name(15)?], 30),
        "ext2" | "ext3" | "ext4" => run("e2label", &[device, &name(16)?], 30),
        "ntfs" => run("ntfslabel", &["--force", device, &name(32)?], 30),
        "btrfs" => run("btrfs", &["filesystem", "label", device, &name(40)?], 30),
        "crypto_LUKS" => run("cryptsetup", &["config", "--label", &name(40)?, device], 30),
        _ => return Err("The name of this disk cannot be changed here".into()),
    }?;
    settle(&target);
    Ok(())
}

/// Looks for mistakes in the file system of a disk and corrects them. Returns what it did.
pub fn repair(uid: u32, device: &str, password: &str) -> Answer<Value> {
    let target = find(uid, device, password)?;
    let device = target.device.as_str();
    let format = format_of(device);
    let (program, args): (&str, &[&str]) = match format.as_str() {
        "vfat" => ("fsck.vfat", &["-a", "-w"]),
        "exfat" => ("fsck.exfat", &["-y"]),
        "ext2" | "ext3" | "ext4" => ("e2fsck", &["-f", "-y"]),
        "ntfs" => ("ntfsfix", &["--clear-dirty"]),
        // This one only looks. Repairs by hand make more damage than they help.
        "btrfs" => ("btrfs", &["check", "--readonly"]),
        _ => return Err("This disk cannot be checked here".into()),
    };
    let mut child = std::process::Command::new(program);
    let output = child.args(args).arg(device).env("LC_ALL", "C.UTF-8").stdin(std::process::Stdio::null()).output().map_err(|error| error.to_string())?;
    settle(&target);
    // 0 is good, and 1 means for all of them that mistakes were corrected.
    match output.status.code() {
        Some(0) => Ok("good".into()),
        Some(1) if format != "btrfs" && format != "ntfs" => Ok("repaired".into()),
        _ => Err("This disk has errors that could not be repaired. Copy all files that can still be read, then erase it".into()),
    }
}

/* ---------- The disk of the system ---------- */

/// Reads all that is written on it and compares it with its sums. That can take an hour.
pub fn check(stop: bool) -> Answer<()> {
    if run("findmnt", &["--noheadings", "--output", "FSTYPE", "/"], 10).map(|text| text.trim() != "btrfs").unwrap_or(true) {
        return Err("Only an installed system can check its disk".into());
    }
    if stop {
        return run("btrfs", &["scrub", "cancel", "/"], 30).map(drop);
    }
    let _ = run("systemctl", &["reset-failed", CHECK], 10);
    let program = PathBuf::from("/usr/bin/btrfs");
    run("systemd-run", &["--quiet", "--collect", &format!("--unit={CHECK}"), "--nice=10", "--property=IOSchedulingClass=idle", "--", &program.to_string_lossy(), "scrub", "start", "-B", "/"], 30)
        .map(drop)
}

/// What "btrfs scrub status -R" says, as { state, read, errors }.
fn read_check(text: &str) -> Value {
    let after = |key: &str| text.lines().find_map(|line| line.trim().strip_prefix(key)).map(str::trim);
    let Some(state) = after("Status:") else { return Value::Null };
    let count = |key: &str| after(key).and_then(|text| text.parse::<u64>().ok()).unwrap_or(0);
    let mistakes = ["read_errors:", "csum_errors:", "verify_errors:", "super_errors:", "uncorrectable_errors:"].iter().map(|key| count(key)).sum::<u64>();
    json!({
        "state": state, "read": count("data_bytes_scrubbed:") + count("tree_bytes_scrubbed:"), "errors": mistakes, "lost": count("uncorrectable_errors:"),
        "when": after("Scrub started:"),
    })
}

pub fn check_state() -> Value {
    read_check(&words_of("btrfs", &["scrub", "status", "-R", "/"], 20))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_is_found_by_its_name() {
        let blocks = std::env::temp_dir().join(format!("uos-sticks-{}", std::process::id()));
        for (folder, removable) in [("sda/sda1", "0"), ("sdb/sdb1", "1"), ("nvme0n1/nvme0n1p2", "0")] {
            fs::create_dir_all(blocks.join(folder)).unwrap();
            fs::write(blocks.join(folder).parent().unwrap().join("removable"), removable).unwrap();
        }
        assert_eq!(target("/dev/sdb1", &blocks).unwrap(), Target { device: "/dev/sdb1".into(), disk: "/dev/sdb".into(), loose: true });
        assert_eq!(target("/dev/nvme0n1p2", &blocks).unwrap(), Target { device: "/dev/nvme0n1p2".into(), disk: "/dev/nvme0n1".into(), loose: false });
        for bad in ["", "/dev/", "/dev/sdc", "/dev/../sda", "/dev/mapper/x", "/dev/sda --force", "sda"] {
            assert!(target(bad, &blocks).is_err(), "{bad}");
        }
        fs::remove_dir_all(blocks).unwrap();
        assert_eq!((partition("/dev/sdb", 1), partition("/dev/nvme0n1", 2)), ("/dev/sdb1".into(), "/dev/nvme0n1p2".into()));
    }

    #[test]
    fn a_name_fits() {
        assert_eq!(good_name(" My: Disk ", 11).unwrap(), "My Disk");
        assert_eq!(good_name("صور العائلة", 11).unwrap(), "صور ال");
        assert!(good_name("-x", 11).is_err());
    }

    #[test]
    fn an_image_is_copied_and_compared() {
        let folder = std::env::temp_dir().join(format!("uos-image-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let open = |name: &str| OpenOptions::new().read(true).write(true).create(true).truncate(false).open(folder.join(name)).unwrap();
        fs::write(folder.join("image"), vec![7; PART + 5]).unwrap();
        fs::write(folder.join("stick"), vec![0; PART + 100]).unwrap();
        let (mut image, mut stick) = (open("image"), open("stick"));
        let mut seen = Vec::new();
        assert!(!pass(&mut image, &mut stick, PART as u64 + 5, true, |_| ()).unwrap());
        assert!(pass(&mut image, &mut stick, PART as u64 + 5, false, |percent| seen.push(percent)).unwrap());
        assert!(pass(&mut image, &mut stick, PART as u64 + 5, true, |_| ()).unwrap());
        assert_eq!(seen, [99, 100]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_a_file_of_the_user_is_an_image() {
        let folder = std::env::temp_dir().join(format!("uos-image-kinds-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
        let me = unsafe { libc::geteuid() };
        fs::write(path("good"), vec![0; 4096]).unwrap();
        std::os::unix::fs::symlink(path("good"), path("link")).unwrap();
        let pipe = std::ffi::CString::new(path("pipe")).unwrap();
        assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
        assert!(image(me, &path("good")).is_ok());
        assert!(image(me + 1, &path("good")).is_err());
        for name in ["link", "missing", "."] {
            assert!(image(me, &path(name)).is_err(), "{name}");
        }
        // Nobody writes into this pipe, so opening it could take forever.
        let (tell, told) = std::sync::mpsc::channel();
        let pipe = path("pipe");
        std::thread::spawn(move || tell.send(image(me, &pipe).is_err()));
        assert_eq!(told.recv_timeout(std::time::Duration::from_secs(5)), Ok(true));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_check_is_read() {
        let text = "UUID: x\nScrub started:    Fri Dec 25 10:00:00 2026\nStatus:           finished\nDuration:         0:00:10\n\tdata_bytes_scrubbed: 4096\n\ttree_bytes_scrubbed: 100\n\tcsum_errors: 2\n\tuncorrectable_errors: 1\n";
        let state = read_check(text);
        assert_eq!((&state["state"], &state["read"], &state["errors"], &state["lost"]), (&json!("finished"), &json!(4196), &json!(3), &json!(1)));
        assert_eq!(read_check("no stats available\n"), Value::Null);
    }
}
