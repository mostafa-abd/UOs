//! The way to the helper that changes what belongs to the whole computer, see
//! bin/universal-os-warden. It checks each request itself, so the page can ask it directly.

use crate::run::Answer;
use crate::socket;
use serde_json::{json, Value};

const DOOR: &str = "/run/universal-os-warden.sock";

pub fn ask(request: &Value, tell: impl FnMut(Value)) -> Answer<Value> {
    socket::ask(DOOR, request, tell)
}

pub fn state() -> Answer<Value> {
    ask(&json!({ "ask": "state" }), |_| ())
}

/// `ask` names what is wanted, and `with` has the rest.
pub fn call(what: &str, with: &Value, tell: impl FnMut(Value)) -> Answer<Value> {
    let mut request = if with.is_object() { with.clone() } else { json!({}) };
    request["ask"] = what.into();
    ask(&request, tell)
}
