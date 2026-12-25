//! Brings the updates and the free drivers into the new system before its first start. The system
//! is whole already, and its own keeper does the work, with the same servers, the same keys and the
//! same way back as after every later update. So nothing that goes wrong here can break it.

use crate::install::Tell;
use crate::run::run;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::{symlink, DirBuilderExt};
use std::path::Path;
use std::process::{Command, Stdio};

/// A unit of its own, because the installer has read the password and so may not use the network.
const UNIT: &str = "universal-os-installer-updates.service";
const KEEPER: &str = "/usr/libexec/universal-os/keeper";
const FOLDER: &str = "/run/universal-os-first";
/// Where names of servers become addresses. The programs in the new system ask the live one.
const NAMES: &str = "/run/systemd/resolve";
/// All of the work ends after this time, also on a very slow network. What is missing comes later.
const LONGEST: &str = "--property=RuntimeMaxSec=2h";
/// How much of the whole installation the two parts are, in percent.
const DOWNLOAD: (u8, u8) = (74, 86);
const INSTALL: (u8, u8) = (86, 97);

/// "download 45" from the keeper, as a step for the page.
fn step_of(line: &str) -> Option<(&'static str, u8)> {
    let (name, percent) = line.trim().split_once(' ')?;
    let percent = percent.parse::<u32>().ok()?.min(100);
    let (step, (from, to)) = match name {
        "download" => ("updates", DOWNLOAD),
        "install" => ("renew", INSTALL),
        _ => return None,
    };
    Some((step, from + (percent * u32::from(to - from) / 100) as u8))
}

/// Enters the folder of the new system, which only the installer sees.
fn command(target: &str, installer: u32) -> Vec<String> {
    let start = ["--quiet", "--collect", "--wait", "--pipe", "--property=KillMode=mixed", "--property=TimeoutStopSec=30min", LONGEST];
    let mut all: Vec<String> = start.map(str::to_owned).to_vec();
    all.push(format!("--unit={UNIT}"));
    all.extend(["nsenter".to_owned(), format!("--mount=/proc/{installer}/ns/mnt")]);
    all.extend(["chroot", target, "env", &format!("RUNTIME_DIRECTORY={FOLDER}"), KEEPER, "--first"].map(str::to_owned));
    all
}

fn prepare(target: &str) -> std::io::Result<()> {
    let names = format!("{target}{NAMES}");
    fs::create_dir_all(&names)?;
    run("mount", &["--rbind", "--make-rslave", NAMES, &names], 60).map_err(std::io::Error::other)?;
    // Each start of the system makes the same link.
    let file = Path::new(target).join("etc/resolv.conf");
    let _ = fs::remove_file(&file);
    symlink("../run/systemd/resolve/stub-resolv.conf", file)?;
    fs::DirBuilder::new().mode(0o700).recursive(true).create(format!("{target}{FOLDER}"))
}

/// "new" when something was brought, "none" when there was nothing, and "later" when it did not
/// work or was skipped. Then the new system brings it by itself.
pub fn bring(target: &str, tell: Tell) -> &'static str {
    tell("updates", DOWNLOAD.0);
    if let Err(reason) = prepare(target) {
        eprintln!("The updates have to wait: {reason}");
        return "later";
    }
    let child = Command::new("systemd-run").args(command(target, std::process::id())).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(reason) => {
            eprintln!("The updates have to wait: {reason}");
            return "later";
        }
    };
    let mut result = "later";
    for line in child.stdout.take().into_iter().flat_map(|output| BufReader::new(output).lines()).map_while(Result::ok) {
        match (step_of(&line), line.as_str()) {
            (Some((step, percent)), _) => tell(step, percent),
            (_, "result new") => result = "new",
            (_, "result none") => result = "none",
            _ => {}
        }
    }
    if child.wait().is_ok_and(|status| status.success()) { result } else { "later" }
}

/// Stops a download. An installation that has begun is finished first, as the keeper does always.
pub fn skip() {
    let _ = run("systemctl", &["stop", "--no-block", UNIT], 20);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_of_the_keeper_are_told_in_the_time_of_the_installation() {
        assert_eq!(step_of("download 0"), Some(("updates", 74)));
        assert_eq!(step_of("download 100\n"), Some(("updates", 86)));
        assert_eq!(step_of("install 50"), Some(("renew", 91)));
        assert_eq!(step_of("install 900"), Some(("renew", 97)));
        for other in ["", "result new", "12 packages were updated", "install", "install x"] {
            assert_eq!(step_of(other), None, "{other}");
        }
    }

    #[test]
    fn the_work_is_done_by_the_new_system_itself() {
        let command = command("/run/x/target", 7);
        let at = command.iter().position(|part| part == "chroot").unwrap();
        assert_eq!(command[at - 1], "--mount=/proc/7/ns/mnt");
        assert_eq!(command[at + 1..], ["/run/x/target", "env", "RUNTIME_DIRECTORY=/run/universal-os-first", KEEPER, "--first"]);
        // Only the keeper hears that it should stop, so it can finish what it has begun.
        assert!(command.contains(&"--property=KillMode=mixed".to_owned()));
    }
}
