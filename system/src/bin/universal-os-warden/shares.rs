//! Folders for Windows and Mac computers in the same network, by Samba. They have a password of
//! their own, because it is kept in a way that is easier to guess than the one of the user.

use crate::choices::{self, write_whole};
use crate::run::{run, run_with, Answer};
use crate::people::{self, FIRST};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

const FILE: &str = "/etc/samba/smb.conf";
const SHORTEST: usize = 8;

#[derive(Debug, PartialEq)]
struct Share {
    /// Whose folder it is. Others reach it with the name of this person and the password for sharing.
    user: String,
    name: String,
    path: String,
    write: bool,
}

/// A folder of the user, with a name that Windows can show.
fn read(folder: &Value, user: &str, is_mine: impl Fn(&Path) -> bool) -> Answer<Share> {
    let (name, path) = (folder["name"].as_str().unwrap_or_default().trim(), folder["path"].as_str().unwrap_or_default());
    let bad_name = name.is_empty() || name.chars().count() > 60 || name.chars().any(|letter| letter.is_control() || "\\/:*?\"<>|[]=;,+%$".contains(letter));
    let reserved = ["global", "homes", "printers", "print$", "ipc$"].contains(&name.to_lowercase().as_str());
    if bad_name || reserved {
        return Err(format!("\"{name}\" cannot be the name of a shared folder"));
    }
    // Samba takes a last "\\" as "the next line belongs to this one", and leaves out a space at the end.
    let is_odd = path.ends_with(char::is_whitespace) || path.chars().any(|letter| letter.is_control() || "%\\".contains(letter));
    if !path.starts_with('/') || is_odd || !is_mine(Path::new(path)) {
        return Err(format!("\"{name}\" cannot be shared"));
    }
    Ok(Share { user: user.into(), name: name.into(), path: path.into(), write: folder["write"] == true })
}

/// What Samba reads. Nothing but these folders is offered, and only to addresses of a home.
fn words(shares: &[Share], shown: &str) -> String {
    let mut text = format!(
        "# Written by System Settings > Sharing.
[global]
server role = standalone server
server string = {shown}
disable netbios = yes
smb ports = 445
server min protocol = SMB2_10
server smb encrypt = desired
map to guest = Never
restrict anonymous = 2
hosts allow = 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 169.254.0.0/16 fe80::/10 fc00::/7 127.0.0.1
load printers = no
printcap name = /dev/null
disable spoolss = yes
usershare max shares = 0
log level = 0
max log size = 100
vfs objects = catia fruit streams_xattr
fruit:metadata = stream
fruit:model = Xserve
"
    );
    for share in shares {
        let user = &share.user;
        let read_only = if share.write { "no" } else { "yes" };
        text += &format!("\n[{}]\npath = {}\nvalid users = {user}\nforce user = {user}\nread only = {read_only}\ncreate mask = 0644\ndirectory mask = 0755\n", share.name, share.path);
    }
    text
}

/// Those of the first account have no name, because there was nobody else in earlier versions.
fn owner_of<'a>(folder: &'a Value, first: &'a str) -> &'a str {
    folder["user"].as_str().unwrap_or(first)
}

/// Where it is written down that this person has a password for sharing.
fn secret_of(uid: u32) -> String {
    if uid == FIRST { "secret".into() } else { format!("secret-{uid}") }
}

fn folders(choices: &Value) -> Vec<Value> {
    choices["folders"].as_array().cloned().unwrap_or_default()
}

fn name_of(uid: u32) -> Option<String> {
    people::by_number(uid).map(|person| person.user)
}

fn is_of(uid: u32, path: &Path) -> bool {
    path.canonicalize().is_ok_and(|full| full == path) && fs::metadata(path).is_ok_and(|about| about.is_dir() && about.uid() == uid)
}

pub fn state(choices: &Value, uid: u32) -> Value {
    let (user, first) = (name_of(uid).unwrap_or_default(), name_of(FIRST).unwrap_or_default());
    let own: Vec<Value> = folders(choices).into_iter().filter(|folder| owner_of(folder, &first) == user).collect();
    json!({ "folders": own, "user": user, "secret": choices[secret_of(uid)] == true })
}

/// The folders of other people in the list. Those that are gone, with their owner or without, are left out.
fn of_others(choices: &Value, user: &str) -> Vec<Share> {
    let people = people::all();
    let Some(first) = people.iter().find(|person| person.uid == FIRST) else { return Vec::new() };
    let share = |folder: Value| {
        let owner = people.iter().find(|person| person.user == owner_of(&folder, &first.user) && person.user != user)?;
        read(&folder, &owner.user, |path| is_of(owner.uid, path)).ok()
    };
    folders(choices).into_iter().filter_map(share).collect()
}

/// An empty secret keeps the one from before.
pub fn set(uid: u32, folders: &Value, secret: &str) -> Answer<()> {
    if !Path::new("/usr/sbin/smbd").exists() {
        return Err("Sharing folders is not installed yet".into());
    }
    let user = name_of(uid).ok_or("This account is not known")?;
    let list = folders.as_array().filter(|list| list.len() <= 50).ok_or("Unknown request")?;
    let mut shares = list.iter().map(|folder| read(folder, &user, |path| is_of(uid, path))).collect::<Answer<Vec<_>>>()?;
    shares.extend(of_others(&choices::read(), &user));
    if shares.iter().enumerate().any(|(at, share)| shares[..at].iter().any(|other| other.name.to_lowercase() == share.name.to_lowercase())) {
        return Err("Two shared folders cannot have the same name".into());
    }
    if !secret.is_empty() {
        if secret.chars().count() < SHORTEST || secret.len() > 120 || secret.chars().any(char::is_control) {
            return Err(format!("The password needs at least {SHORTEST} letters"));
        }
        run_with("smbpasswd", &["-s", "-a", &user], Some(&format!("{secret}\n{secret}\n")), 30)?;
        choices::keep(&secret_of(uid), true.into())?;
    } else if choices::read()[secret_of(uid)] != true {
        return Err("First choose a password for the other computers".into());
    }
    let shown = crate::names::name()["shown"].as_str().unwrap_or("Universal OS").replace(['%', '\n'], " ");
    write_whole(FILE, &words(&shares, &shown))?;
    let kept = shares.iter().map(|share| json!({ "user": share.user, "name": share.name, "path": share.path, "write": share.write }));
    choices::keep("folders", kept.collect::<Vec<_>>().into())?;
    // Those who are connected keep their connection.
    let _ = run("smbcontrol", &["all", "reload-config"], 20);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_folders_of_the_user_with_plain_names() {
        let read = |name: &str, path: &str| read(&json!({ "name": name, "path": path, "write": true }), "a", |path| path.starts_with("/home/a"));
        assert_eq!(read("Photos", "/home/a/Photos").unwrap(), Share { user: "a".into(), name: "Photos".into(), path: "/home/a/Photos".into(), write: true });
        assert!(read("صور", "/home/a/صور").is_ok());
        for (name, path) in [("", "/home/a"), ("global", "/home/a"), ("a]\npath = /", "/home/a"), ("x", "/etc"), ("x", "home/a"), ("x", "/home/a\nguest ok = yes"), ("x", "/home/a/%U"), ("x", "/home/a/x\\"), ("x", "/home/a/x ")] {
            assert!(read(name, path).is_err(), "{name} {path}");
        }
        let text = words(&[read("Photos", "/home/a/Photos").unwrap()], "PC");
        assert!(text.contains("[Photos]\npath = /home/a/Photos\nvalid users = a\n") && text.contains("read only = no") && !text.contains("guest ok"));
    }
}
