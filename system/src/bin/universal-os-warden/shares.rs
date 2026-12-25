//! Folders for Windows and Mac computers in the same network, by Samba. They have a password of
//! their own, because it is kept in a way that is easier to guess than the one of the user.

use crate::choices::{self, write_whole};
use crate::run::{run, run_with, Answer};
use crate::socket::USER_ID;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

const FILE: &str = "/etc/samba/smb.conf";
const SHORTEST: usize = 8;

#[derive(Debug, PartialEq)]
struct Share {
    name: String,
    path: String,
    write: bool,
}

/// A folder of the user, with a name that Windows can show.
fn read(folder: &Value, is_mine: impl Fn(&Path) -> bool) -> Answer<Share> {
    let (name, path) = (folder["name"].as_str().unwrap_or_default().trim(), folder["path"].as_str().unwrap_or_default());
    let bad_name = name.is_empty() || name.chars().count() > 60 || name.chars().any(|letter| letter.is_control() || "\\/:*?\"<>|[]=;,+%$".contains(letter));
    let reserved = ["global", "homes", "printers", "print$", "ipc$"].contains(&name.to_lowercase().as_str());
    if bad_name || reserved {
        return Err(format!("\"{name}\" cannot be the name of a shared folder"));
    }
    if !path.starts_with('/') || path.chars().any(|letter| letter.is_control() || letter == '%') || !is_mine(Path::new(path)) {
        return Err(format!("\"{name}\" cannot be shared"));
    }
    Ok(Share { name: name.into(), path: path.into(), write: folder["write"] == true })
}

/// What Samba reads. Nothing but these folders is offered, and only to addresses of a home.
fn words(shares: &[Share], user: &str, shown: &str) -> String {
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
        let read_only = if share.write { "no" } else { "yes" };
        text += &format!("\n[{}]\npath = {}\nvalid users = {user}\nforce user = {user}\nread only = {read_only}\ncreate mask = 0644\ndirectory mask = 0755\n", share.name, share.path);
    }
    text
}

fn user() -> Answer<String> {
    run("id", &["--name", "--user", &USER_ID.to_string()], 10).map(|name| name.trim().to_owned())
}

pub fn state(choices: &Value) -> Value {
    let user = user().unwrap_or_default();
    json!({ "folders": choices["folders"].as_array().cloned().unwrap_or_default(), "user": user, "secret": choices["secret"] == true })
}

/// An empty secret keeps the one from before.
pub fn set(folders: &Value, secret: &str) -> Answer<()> {
    if !Path::new("/usr/sbin/smbd").exists() {
        return Err("Sharing folders is not there yet".into());
    }
    let is_mine = |path: &Path| path.canonicalize().is_ok_and(|full| full == path) && fs::metadata(path).is_ok_and(|about| about.is_dir() && about.uid() == USER_ID);
    let list = folders.as_array().filter(|list| list.len() <= 50).ok_or("Unknown request")?;
    let shares = list.iter().map(|folder| read(folder, is_mine)).collect::<Answer<Vec<_>>>()?;
    if shares.iter().enumerate().any(|(at, share)| shares[..at].iter().any(|other| other.name.to_lowercase() == share.name.to_lowercase())) {
        return Err("Two shared folders cannot have the same name".into());
    }
    let user = user()?;
    if !secret.is_empty() {
        if secret.chars().count() < SHORTEST || secret.len() > 120 || secret.chars().any(char::is_control) {
            return Err(format!("The password needs at least {SHORTEST} letters"));
        }
        run_with("smbpasswd", &["-s", "-a", &user], Some(&format!("{secret}\n{secret}\n")), 30)?;
        choices::keep("secret", true.into())?;
    } else if choices::read()["secret"] != true {
        return Err("Choose a password for the other computers first".into());
    }
    let shown = crate::names::name()["shown"].as_str().unwrap_or("Universal OS").replace(['%', '\n'], " ");
    write_whole(FILE, &words(&shares, &user, &shown))?;
    choices::keep("folders", shares.iter().map(|share| json!({ "name": share.name, "path": share.path, "write": share.write })).collect::<Vec<_>>().into())?;
    // Those who are connected keep their connection.
    let _ = run("smbcontrol", &["all", "reload-config"], 20);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_folders_of_the_user_with_plain_names() {
        let read = |name: &str, path: &str| read(&json!({ "name": name, "path": path, "write": true }), |path| path.starts_with("/home/a"));
        assert_eq!(read("Photos", "/home/a/Photos").unwrap(), Share { name: "Photos".into(), path: "/home/a/Photos".into(), write: true });
        assert!(read("صور", "/home/a/صور").is_ok());
        for (name, path) in [("", "/home/a"), ("global", "/home/a"), ("a]\npath = /", "/home/a"), ("x", "/etc"), ("x", "home/a"), ("x", "/home/a\nguest ok = yes"), ("x", "/home/a/%U")] {
            assert!(read(name, path).is_err(), "{name} {path}");
        }
        let text = words(&[read("Photos", "/home/a/Photos").unwrap()], "a", "PC");
        assert!(text.contains("[Photos]\npath = /home/a/Photos\nvalid users = a\n") && text.contains("read only = no") && !text.contains("guest ok"));
    }
}
