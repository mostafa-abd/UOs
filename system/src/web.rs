//! Asks the stores. The page itself has no network, so this is the only way out for the shell.

use crate::run::{run_with, Answer};
use serde_json::{json, Value};

/// A public name such as "flathub.org". No numbers, no ports and nothing in the local network.
pub fn is_public(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let local = ["localhost", "local", "internal", "lan", "home", "arpa", "test"];
    let end = host.rsplit('.').next().unwrap_or_default();
    host.contains('.')
        && !local.contains(&end)
        && end.starts_with(|letter: char| letter.is_ascii_lowercase())
        && host.bytes().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || b".-".contains(&letter))
        && !url.bytes().any(|letter| letter <= b' ' || letter == 127)
}

pub fn fetch(url: &str, options: &Value) -> Answer<Value> {
    if !is_public(url) {
        return Err("This address cannot be requested".into());
    }
    let mut args = vec![
        "--silent", "--show-error", "--compressed", "--proto", "=https", "--proto-redir", "=https",
        "--max-time", "15", "--max-filesize", "4000000", "--max-redirs", "4",
        "--user-agent", "Mozilla/5.0 (X11; Linux x86_64) UniversalOS/0.1", "--write-out", "\n%{http_code}",
    ];
    if options["redirect"] != "error" {
        args.push("--location");
    }
    let body = options["body"].as_str();
    if body.is_some() {
        args.extend(["--header", "content-type: application/json", "--data-binary", "@-"]);
    }
    args.extend(["--", url]);
    let answer = run_with("curl", &args, body, 20).map_err(|reason| match reason.split("curl: ").nth(1) {
        Some(reason) if reason.starts_with("(6)") => "There is no internet connection".into(),
        _ => reason,
    })?;
    let (text, status) = answer.rsplit_once('\n').ok_or("The store did not respond")?;
    Ok(json!({ "status": status.parse::<u16>().unwrap_or(0), "text": text }))
}

#[cfg(test)]
mod tests {
    use super::is_public;

    #[test]
    fn only_public_sites_are_asked() {
        assert!(is_public("https://flathub.org/api/v2/search"));
        assert!(is_public("https://play.google.com/store/apps/details?id=a.b"));
        for url in [
            "http://flathub.org/", "file:///etc/passwd", "https://127.0.0.1/", "https://localhost/", "https://router.lan/",
            "https://flathub.org:8443/", "https://user@flathub.org/", "https://[::1]/", "https://flathub.org/ --output=x",
        ] {
            assert!(!is_public(url), "{url}");
        }
    }
}
