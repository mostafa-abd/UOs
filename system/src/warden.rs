//! The way to the helper that changes what belongs to the whole computer, see
//! bin/universal-os-warden. It checks each request itself, so the page can ask it directly.

use crate::files;
use crate::run::Answer;
use crate::socket;
use serde_json::{json, Value};
use std::path::PathBuf;

const DOOR: &str = "/run/universal-os-warden.sock";

pub fn ask(request: &Value, tell: impl FnMut(Value)) -> Answer<Value> {
    socket::ask(DOOR, request, tell)
}

/// Shared folders also get the path that the page knows them by, or null when they are gone.
pub fn state() -> Answer<Value> {
    let mut state = ask(&json!({ "ask": "state" }), |_| ())?;
    for folder in state["shares"]["folders"].as_array_mut().into_iter().flatten() {
        let path = PathBuf::from(folder["path"].as_str().unwrap_or_default());
        folder["page"] = path.is_dir().then(|| files::page_path(&path)).flatten().into();
    }
    Ok(state)
}

/// Turns the paths of the page into real ones, which the warden needs.
fn real(request: &mut Value) -> Answer<()> {
    let turn = |value: &mut Value| -> Answer<()> {
        *value = files::existing(value.as_str().unwrap_or_default())?.to_string_lossy().into();
        Ok(())
    };
    if request["file"].is_string() {
        turn(&mut request["file"])?;
    }
    request["folders"].as_array_mut().into_iter().flatten().try_for_each(|folder| {
        let mut path = folder["page"].take();
        turn(&mut path)?;
        folder["path"] = path;
        Ok(())
    })
}

/// `ask` names what is wanted, and `with` has the rest.
pub fn call(what: &str, with: &Value, tell: impl FnMut(Value)) -> Answer<Value> {
    let mut request = if with.is_object() { with.clone() } else { json!({}) };
    real(&mut request)?;
    request["ask"] = what.into();
    ask(&request, tell)
}
