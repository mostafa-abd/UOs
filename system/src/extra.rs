//! Programs that are not in the system because most people never need them, or because their
//! licence does not let us put them in. They come from Debian when the user asks, for this user
//! alone. apt checks the signature, and what is in the package is unpacked in a closed room.

use crate::archives::room::{run, Input, Job, Output, Room};
use crate::archives::BSDTAR;
use crate::files::why;
use crate::run::Answer;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

/// Where Debian keeps its packages, and the keys that the lists are signed with. The https is only
/// for privacy, because apt believes nothing without a signature.
fn source(component: &str) -> String {
    format!(
        "Types: deb\nURIs: https://deb.debian.org/debian\nSuites: trixie\nComponents: {component}\nArchitectures: amd64\n\
         Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg\n"
    )
}

pub struct Package<'a> {
    pub name: &'a str,
    /// How it is called in messages.
    pub title: &'a str,
    pub component: &'a str,
    /// What is needed of it, such as "./usr/bin/rar".
    pub files: &'a [&'a str],
}

/// Gets a package and unpacks the files that are needed into "out" in the folder `work`. The caller
/// empties that folder before and after. `job` makes a job that can be stopped.
pub fn fetch(package: &Package, work: &Path, job: &dyn Fn() -> Arc<Job>, tell: &dyn Fn(f64)) -> Answer<PathBuf> {
    let lost = format!("{} could not be downloaded", package.title);
    for name in ["lists/partial", "archives/partial", "out"] {
        fs::create_dir_all(work.join(name)).map_err(why)?;
    }
    let list = work.join("extra.sources");
    fs::write(&list, source(package.component)).map_err(why)?;
    let option = |name: &str, path: &Path| [OsString::from("-o"), format!("{name}={}", path.display()).into()];
    // apt keeps everything in this folder, so it needs no rights and changes nothing of the system.
    let options: Vec<OsString> = [
        option("Dir::Etc::SourceList", &list), option("Dir::Etc::SourceParts", Path::new("/dev/null")),
        option("Dir::State", work), option("Dir::State::status", Path::new("/var/lib/dpkg/status")), option("Dir::Cache", work),
        ["-o".into(), "Acquire::Languages=none".into()], ["-o".into(), "Acquire::Retries=2".into()],
        ["-o".into(), "Acquire::IndexTargets::deb::Contents-deb::DefaultEnabled=false".into()], ["-o".into(), "APT::Sandbox::User=".into()],
    ].concat();
    let apt = |args: &[&str]| -> Answer<()> {
        let mut command = Command::new("apt-get");
        command.args(&options).args(args).env("LC_ALL", "C.UTF-8").current_dir(work);
        let done = run(Input::Nothing, vec![command], Output::Text, &job(), &|_| ())?;
        let signs = ["Could not resolve", "Could not connect", "Failed to fetch", "Temporary failure"];
        match () {
            _ if signs.iter().any(|words| done.errors.contains(words)) => Err(format!("{lost}. Check the internet connection")),
            _ if !done.is_good() => Err(done.errors.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or(&lost).to_owned()),
            _ => Ok(()),
        }
    };
    tell(10.0);
    apt(&["update"])?;
    tell(40.0);
    apt(&["download", package.name])?;
    tell(80.0);
    let is_package = |path: &PathBuf| path.extension().is_some_and(|end| end == "deb");
    let file = fs::read_dir(work).map_err(why)?.flatten().map(|entry| entry.path()).find(is_package).ok_or(&*lost)?;
    let out = work.join("out");
    let commands = vec![
        Room::new().command(BSDTAR, ["-xOf", "-", "--", "data.tar*"]),
        Room::new().open(&out, "/out").command(BSDTAR, [&["-xf", "-", "-C", "/out", "--"], package.files].concat()),
    ];
    let done = run(Input::File(fs::File::open(file).map_err(why)?), commands, Output::Text, &job(), &|_| ())?;
    let is_there = out.join(package.files[0]).symlink_metadata().is_ok_and(|about| about.is_file());
    if done.is_good() && is_there { Ok(out) } else { Err(format!("The package of {} is not as expected", package.title)) }
}
