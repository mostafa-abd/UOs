//! Finds the servers for a mail address: from a small table, then from the collection that
//! Thunderbird keeps, then from the provider itself. Only the part after the @ is ever sent.

use super::accounts::good_address;
use crate::run::{run, Answer};
use crate::web;
use serde_json::{json, Value};

/// Providers that need more than a password: what the page explains, the ends of their
/// addresses, and the ends of the servers that take mail for other names.
const KNOWN: &[(&str, &[&str], &[&str])] = &[
    ("google", &["gmail.com", "googlemail.com"], &["google.com", "googlemail.com"]),
    ("apple", &["icloud.com", "me.com", "mac.com"], &["icloud.com"]),
    ("yahoo", &["yahoo.com", "yahoo.co.uk", "yahoo.de", "yahoo.fr", "ymail.com", "rocketmail.com", "myyahoo.com"], &["yahoodns.net"]),
    ("aol", &["aol.com", "aim.com"], &[]),
    ("fastmail", &["fastmail.com", "fastmail.fm"], &["messagingengine.com"]),
    ("microsoft", &["outlook.com", "hotmail.com", "live.com", "msn.com", "hotmail.co.uk", "hotmail.fr", "hotmail.de", "outlook.de", "outlook.fr"], &["outlook.com"]),
    ("proton", &["proton.me", "protonmail.com", "pm.me", "protonmail.ch"], &["protonmail.ch"]),
    ("tuta", &["tuta.com", "tutanota.com", "tutanota.de", "tuta.io", "tutamail.com", "keemail.me"], &["tutanota.de"]),
];

fn known(domain: &str) -> Option<&'static str> {
    KNOWN.iter().find(|(_, names, _)| names.contains(&domain)).map(|(id, ..)| *id)
}

fn server(host: &str, port: u16, user: &str) -> Value {
    json!({ "host": host, "port": port, "starttls": port == 587 || port == 143, "user": user })
}

/// { kind, imap, smtp }. Without servers when Mail cannot work with this provider yet.
fn settings(kind: &str, address: &str) -> Value {
    let name = address.split('@').next().unwrap_or_default();
    let pair = |imap: &str, smtp: &str, port: u16, user: &str| json!({ "kind": kind, "imap": server(imap, 993, user), "smtp": server(smtp, port, address) });
    match kind {
        "google" => pair("imap.gmail.com", "smtp.gmail.com", 465, address),
        "apple" => pair("imap.mail.me.com", "smtp.mail.me.com", 587, name),
        "yahoo" => pair("imap.mail.yahoo.com", "smtp.mail.yahoo.com", 465, address),
        "aol" => pair("imap.aol.com", "smtp.aol.com", 465, address),
        "fastmail" => pair("imap.fastmail.com", "smtp.fastmail.com", 465, address),
        _ => json!({ "kind": kind }),
    }
}

/// The text between two marks, and what follows it.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<(&'a str, &'a str)> {
    let (_, rest) = text.split_once(start)?;
    rest.split_once(end)
}

/// Reads the best server of a kind from the file that Thunderbird and providers use.
fn server_from(file: &str, tag: &str, kind: &str, address: &str) -> Answer<Option<Value>> {
    let (mut rest, mut best, mut only_oauth) = (file, None, false);
    for _ in 0..20 {
        let Some((entry, after)) = between(rest, &format!("<{tag}"), &format!("</{tag}>")) else { break };
        rest = after;
        let field = |name: &str| between(entry, &format!("<{name}>"), &format!("</{name}>")).map(|(value, _)| value.trim()).unwrap_or_default();
        let secure = field("socketType");
        if !entry.trim_start().starts_with(&format!("type=\"{kind}\"")) || !["SSL", "STARTTLS"].contains(&secure) {
            continue;
        }
        if !entry.contains("<authentication>password-cleartext<") && entry.contains("<authentication>OAuth2<") {
            only_oauth = true;
            continue;
        }
        let (name, domain) = address.split_once('@').unwrap_or_default();
        let fill = |text: &str| text.replace("%EMAILADDRESS%", address).replace("%EMAILLOCALPART%", name).replace("%EMAILDOMAIN%", domain);
        let user = Some(fill(field("username"))).filter(|user| !user.is_empty() && !user.contains('%'));
        let value = json!({ "host": fill(field("hostname")).to_lowercase(), "port": field("port").parse::<u16>().unwrap_or(0), "starttls": secure == "STARTTLS", "user": user.unwrap_or(address.into()) });
        // Encrypted from the first byte is better than changing to it later.
        if super::accounts::Server::read(&value).is_ok() && (best.is_none() || secure == "SSL" && best.as_ref().is_some_and(|best: &Value| best["starttls"] == true)) {
            best = Some(value);
        }
    }
    if best.is_none() && only_oauth { Err("oauth".into()) } else { Ok(best) }
}

fn read_file(file: &str, address: &str) -> Option<Value> {
    let servers = (server_from(file, "incomingServer", "imap", address), server_from(file, "outgoingServer", "smtp", address));
    match servers {
        (Ok(Some(imap)), Ok(Some(smtp))) => Some(json!({ "kind": "found", "imap": imap, "smtp": smtp })),
        (Err(_), _) | (_, Err(_)) => Some(json!({ "kind": "oauth" })),
        _ => None,
    }
}

fn ask(url: &str, address: &str) -> Option<Value> {
    let answer = web::fetch(url, &json!({})).ok()?;
    let text = answer["text"].as_str().filter(|text| answer["status"] == 200 && text.len() < 200_000)?;
    read_file(text, address)
}

/// The domain of the server that takes mail for a name, such as "google.com" for many companies.
fn mail_taker(answer: &str) -> Option<String> {
    let host = answer.lines().find_map(|line| line.split(" MX ").nth(1)?.split_whitespace().nth(1))?;
    let labels: Vec<&str> = host.trim_end_matches('.').rsplit('.').take(2).collect();
    let good = labels.len() == 2 && labels.iter().all(|label| !label.is_empty() && label.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'-'));
    good.then(|| format!("{}.{}", labels[1], labels[0]).to_ascii_lowercase())
}

pub fn servers(address: &str) -> Answer<Value> {
    let address = good_address(address.trim())?;
    let domain = address.split_once('@').map(|(_, domain)| domain.to_ascii_lowercase()).unwrap_or_default();
    if let Some(kind) = known(&domain) {
        return Ok(settings(kind, address));
    }
    let collection = |domain: &str| ask(&format!("https://autoconfig.thunderbird.net/v1.1/{domain}"), address);
    let found = collection(&domain)
        .or_else(|| ask(&format!("https://autoconfig.{domain}/mail/config-v1.1.xml"), address))
        .or_else(|| ask(&format!("https://{domain}/.well-known/autoconfig/mail/config-v1.1.xml"), address))
        .or_else(|| {
            let taker = mail_taker(&run("resolvectl", &["--legend=no", "--type=MX", "query", &domain], 10).ok()?)?;
            let kind = KNOWN.iter().find(|(_, _, takers)| takers.contains(&taker.as_str())).map(|(kind, ..)| *kind);
            kind.map(|kind| settings(kind, address)).or_else(|| collection(&taker))
        });
    // A guess that is right for many small providers. The page says that it is one.
    Ok(found.unwrap_or_else(|| {
        json!({ "kind": "guess", "imap": server(&format!("imap.{domain}"), 993, address), "smtp": server(&format!("smtp.{domain}"), 465, address) })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"<clientConfig><emailProvider id="x">
        <incomingServer type="pop3"><hostname>pop.example.net</hostname><port>995</port><socketType>SSL</socketType></incomingServer>
        <incomingServer type="imap"><hostname>old.example.net</hostname><port>143</port><socketType>STARTTLS</socketType><username>%EMAILLOCALPART%</username><authentication>password-cleartext</authentication></incomingServer>
        <incomingServer type="imap"><hostname>IMAP.%EMAILDOMAIN%</hostname><port>993</port><socketType>SSL</socketType><username>%EMAILADDRESS%</username><authentication>password-cleartext</authentication></incomingServer>
        <outgoingServer type="smtp"><hostname>smtp.example.net</hostname><port>587</port><socketType>STARTTLS</socketType><authentication>password-cleartext</authentication></outgoingServer>
        </emailProvider></clientConfig>"#;

    #[test]
    fn the_best_servers_are_taken_from_the_file() {
        assert_eq!(read_file(FILE, "sam@example.net").unwrap(), json!({ "kind": "found",
            "imap": { "host": "imap.example.net", "port": 993, "starttls": false, "user": "sam@example.net" },
            "smtp": { "host": "smtp.example.net", "port": 587, "starttls": true, "user": "sam@example.net" } }));
    }

    #[test]
    fn servers_without_encryption_or_passwords_are_not_taken() {
        assert_eq!(read_file(&FILE.replace("STARTTLS", "plain").replace("SSL", "plain"), "sam@example.net"), None);
        assert_eq!(read_file(&FILE.replace("password-cleartext", "OAuth2"), "sam@example.net").unwrap()["kind"], "oauth");
        assert_eq!(read_file(&FILE.replace("IMAP.", "a b/"), "sam@example.net").unwrap()["imap"]["host"], "old.example.net");
        for file in ["", "<incomingServer", "<incomingServer type=\"imap\"></incomingServer>"] {
            assert_eq!(read_file(file, "sam@example.net"), None);
        }
    }

    #[test]
    fn providers_behind_other_names_are_known() {
        assert_eq!(mail_taker("example.com IN MX 1 aspmx.l.google.com -- link: eth0"), Some("google.com".into()));
        assert_eq!(mail_taker("example.com IN MX 1 a/b.c -- link"), None);
        assert_eq!(mail_taker("no answer"), None);
        assert_eq!(settings("apple", "sam@icloud.com")["imap"]["user"], "sam");
        assert_eq!(settings("microsoft", "sam@outlook.com"), json!({ "kind": "microsoft" }));
        assert_eq!(known("hotmail.com"), Some("microsoft"));
    }
}
