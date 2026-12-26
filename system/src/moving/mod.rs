//! "Bring Your Things": what comes along from Windows, and what goes from one browser here to
//! another. See docs/architecture.md, "Moving from Windows".
//!
//! package.rs   finds the package and checks it
//! place.rs     puts files in place, and sets aside what was there
//! work.rs      goes through the programs and keeps the state of each
//! kept.rs      the files that are still on the old partition
//! signin.rs    the closed file with sign-ins
//! browsers.rs  the browsers here, and what they let in and out
//! pipe.rs      speaks to a browser that this program started

mod browsers;
mod kept;
mod package;
mod pipe;
mod place;
mod registry;
mod signin;
mod work;

pub use work::listen;

use crate::files::{full_path, why};
use crate::run::Answer;
use crate::{apps, passwords, wine};
use package::Package;
use serde_json::{json, Value};
use std::path::PathBuf;

const GONE: &str = "The folder from Windows is no longer available. Please connect the disk that contains it";

fn package() -> Answer<Package> {
    package::find()?.ok_or_else(|| GONE.into())
}

/// The package, or why it cannot be used, and how far everything is.
fn look() -> Value {
    let mut all = json!({ "state": work::state(), "stays": browsers::stays(), "package": null, "problem": null });
    match package::find() {
        Ok(Some(package)) => {
            all["package"] = package.view();
            all["old"] = kept::old_partition(&package).is_some().into();
            all["package"]["windows"] = package.programs.iter().filter_map(|program| Some((program.id.clone(), wine::adopted(&program.id)?.into()))).collect::<serde_json::Map<_, _>>().into();
        }
        Ok(None) => {}
        Err(reason) => all["problem"] = reason.into(),
    }
    all
}

/// Programs have short names, so this is a file that the person chose.
fn is_file(from: &str) -> bool {
    from.ends_with(".uosmove")
}

/// The file with sign-ins of a program in the package, or one that the person chose.
fn file(from: &str) -> Answer<PathBuf> {
    if is_file(from) {
        return full_path(from).map(PathBuf::from);
    }
    let package = package()?;
    let program = package.programs.iter().find(|program| program.id == from);
    program.and_then(|program| program.sign_in.as_ref()).map(|path| package.root.join(path)).ok_or_else(|| "There are no sign-ins for this program".into())
}

fn take_sign_ins(from: &str, password: &str, to: &str, wanted: &Value) -> Answer<Value> {
    passwords::gate()?;
    let all = signin::open(&file(from)?, password)?;
    if wanted["stay"] == true {
        browsers::set_stay(true)?;
    }
    let done = browsers::take_in(all, to, browsers::Parts::read(wanted))?;
    if !is_file(from) {
        work::set(from, "ask", "The sign-ins are in place. Please open the sites that are important to you and check them", true);
    }
    Ok(done)
}

/// The person said yes: the sign-ins are in the browser, and nobody needs the file any more.
fn forget_file(from: &str) -> Answer<Value> {
    passwords::gate()?;
    let path = file(from)?;
    // Nothing else can be deleted this way.
    if path.extension().is_none_or(|end| end != "uosmove") {
        return Err("This is not a file with sign-ins".into());
    }
    std::fs::remove_file(&path).map_err(why)?;
    crate::safe::settle(path.parent().unwrap_or(&path));
    Ok(Value::Null)
}

fn open(id: &str) -> Answer<Value> {
    if let Some(program) = wine::adopted(id) {
        return wine::launch(&program);
    }
    if let Ok(browser) = browsers::find(id) {
        return browser.show(None).map(|()| Value::Null);
    }
    if let Some(app) = work::app(id) {
        return apps::launch(app);
    }
    // Some programs of Windows are a page on the internet here.
    let page = package()?.programs.into_iter().find(|program| program.id == id && program.way == "web").map(|program| program.target);
    browsers::find("brave")?.show(Some(&page.filter(|page| page.starts_with("https://")).ok_or("This program is not installed")?)).map(|()| Value::Null)
}

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    let text = |at: usize| args.get(at).and_then(Value::as_str).unwrap_or_default();
    let flag = |at: usize| args.get(at).and_then(Value::as_bool);
    let value = |at: usize| args.get(at).unwrap_or(&Value::Null);
    match name {
        "move.look" => Ok(look()),
        "move.check" => {
            let mut told = 0;
            let count = package()?.check(|done, all| {
                if done - told > 32 << 20 {
                    told = done;
                    work::tell(json!({ "checked": done, "all": all }));
                }
            })?;
            Ok(json!({ "files": count }))
        }
        "move.start" => {
            let again: Vec<String> = value(0).as_array().into_iter().flatten().filter_map(|id| id.as_str().map(str::to_owned)).collect();
            let package = package()?;
            if again.iter().any(|id| !package.programs.iter().any(|program| program.id == *id)) {
                return Err("Unknown request".into());
            }
            work::start(package, &again)
        }
        "move.stop" => Ok(work::stop()),
        "move.done" => work::done(),
        "move.seen" => work::seen(&package()?.mark()),
        "move.open" => open(text(0)),
        "move.say" => work::say(text(0), flag(1) == Some(true)),
        "move.signins" => take_sign_ins(text(0), text(1), text(2), value(3)),
        "move.forget" => forget_file(text(0)),
        "move.stay" => browsers::set_stay(flag(0) == Some(true)).map(|()| Value::Null),
        "move.site" => {
            let site = text(0);
            let state = work::say_site(site, None)?;
            browsers::find(text(1))?.show(Some(&format!("https://{site}/")))?;
            Ok(state)
        }
        "move.extension" => {
            let page = text(0);
            if !signin::SHOPS.iter().any(|shop| page.starts_with(shop)) {
                return Err("This is not the page of an extension".into());
            }
            browsers::find(text(1))?.show(Some(page)).map(|()| Value::Null)
        }
        "move.siteSay" => work::say_site(text(0), Some(flag(1) == Some(true))),
        "move.browsers" => Ok(browsers::ALL.iter().map(browsers::Browser::view).collect()),
        "move.between" => {
            passwords::gate()?;
            browsers::between(text(0), text(1), browsers::Parts::read(value(2)))
        }
        "move.browser" => browsers::find(text(0))?.show(None).map(|()| Value::Null),
        "move.give" => kept::give(text(0)),
        "move.changed" => Ok(kept::changed().into()),
        _ => Err(format!("Unknown request: {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shops_of_extensions_open() {
        assert!(call("move.extension", &["https://evil.example/".into(), "brave".into()]).unwrap_err().contains("not the page"));
        assert!(is_file("disk:1/a.uosmove") && is_file("edge.uosmove") && !is_file("edge"));
    }
}
