//! The accounts of this computer, for the page: "people.*". The keeper decides about everything.
//! See bin/universal-os-keeper/household.rs.

use crate::owner::KEEPER;
use crate::run::Answer;
use crate::socket::ask;
use serde_json::{json, Value};

/// The request for the keeper. Only what is named here goes on, each part with its kind.
fn request(name: &str, args: &[Value]) -> Option<Value> {
    let text = |at: usize| args.get(at).and_then(Value::as_str);
    let flag = |at: usize| args.get(at).and_then(Value::as_bool);
    Some(match name {
        "people.list" => json!({ "ask": "people" }),
        // The user, the full name, the new password, may manage, opens the disk, the own password.
        "people.add" => json!({
            "ask": "add", "user": text(0)?, "name": text(1)?, "new": text(2)?, "admin": flag(3)?, "disk": flag(4)?, "password": text(5)?,
        }),
        "people.remove" => json!({ "ask": "remove", "user": text(0)?, "keep": flag(1)?, "password": text(2)? }),
        "people.rename" => json!({ "ask": "change", "user": text(0)?, "name": text(1)?, "password": text(2)? }),
        "people.manage" => json!({ "ask": "change", "user": text(0)?, "admin": flag(1)?, "password": text(2)? }),
        "people.reset" => json!({ "ask": "reset", "user": text(0)?, "new": text(1)?, "password": text(2)? }),
        "people.guest" => json!({ "ask": "guest", "on": flag(0)?, "password": text(1)? }),
        "people.automatic" => json!({ "ask": "automatic", "on": flag(0)?, "password": text(1)? }),
        "people.face" => json!({ "ask": "face", "picture": text(0)? }),
        "people.leave" => json!({ "ask": "leave" }),
        _ => return None,
    })
}

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    ask(KEEPER, &request(name, args).ok_or("Unknown request")?, |_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_requests_go_on() {
        let args = [json!("lina"), json!("Lina"), json!("a new password"), json!(false), json!(true), json!("mine"), json!("more")];
        let whole = request("people.add", &args).unwrap();
        assert_eq!((whole["user"].as_str(), whole["admin"].as_bool(), whole["disk"].as_bool()), (Some("lina"), Some(false), Some(true)));
        assert!(request("people.add", &args[..5]).is_none());
        assert!(request("people.remove", &[json!("lina"), json!("yes"), json!("mine")]).is_none());
        assert!(request("people.manage", &[json!("lina"), Value::Null, json!("mine")]).is_none());
        assert!(request("people.everything", &args).is_none());
        assert_eq!(request("people.leave", &args), Some(json!({ "ask": "leave" })));
    }
}
