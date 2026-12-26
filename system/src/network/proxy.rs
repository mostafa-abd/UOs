//! A proxy, as some companies and schools need it. It is used by Brave with all web apps, by apps
//! from Flathub that ask for it, by this program, and by the updates of the system.

use crate::files::home;
use crate::run::{run, Answer};
use crate::{traces, warden};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

/// Two lines that the start script of Brave gives to it as they are. No line, no proxy.
const SWITCHES: &str = ".config/universal-os/proxy";
const VARIABLES: [&str; 6] = ["http_proxy", "https_proxy", "HTTP_PROXY", "HTTPS_PROXY", "no_proxy", "NO_PROXY"];

fn file() -> PathBuf {
    home().join(SWITCHES)
}

#[derive(Debug, PartialEq, Default)]
struct Proxy {
    /// "http://proxy.example.org:8080" or "socks5://…"
    server: String,
    /// Or the address of a script that says which proxy counts for which page.
    script: String,
    /// Names that are reached without it.
    except: Vec<String>,
}

fn good_host(host: &str) -> bool {
    !host.is_empty() && host.len() < 200 && host.bytes().all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte)) && !host.starts_with('-')
}

fn read(wish: &Value) -> Answer<Proxy> {
    let text = |key: &str| wish[key].as_str().unwrap_or_default().trim();
    match text("mode") {
        "off" => Ok(Proxy::default()),
        "script" => {
            let script = text("script");
            let good = ["http://", "https://"].iter().any(|start| script.starts_with(start)) && script.len() < 500 && script.bytes().all(|byte| byte.is_ascii_graphic() && !b"\"'`\\<>".contains(&byte));
            if good { Ok(Proxy { script: script.into(), ..Proxy::default() }) } else { Err("The address of the script begins with http:// or https://".into()) }
        }
        "server" => {
            let port = wish["port"].as_u64().or_else(|| text("port").parse().ok()).filter(|port| (1..=65535).contains(port)).ok_or("The port is a number, such as 8080")?;
            let host = text("host").trim_start_matches("http://").trim_end_matches('/');
            if !good_host(host) {
                return Err("Enter the name of the proxy, such as proxy.example.org".into());
            }
            let except: Vec<String> = text("except").split([',', ';', ' ', '\n']).map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned).collect();
            if let Some(bad) = except.iter().find(|name| !good_host(name.trim_start_matches("*.").trim_start_matches('.'))) {
                return Err(format!("\"{bad}\" is not the name of a server"));
            }
            let way = if text("kind") == "socks" { "socks5" } else { "http" };
            Ok(Proxy { server: format!("{way}://{host}:{port}"), script: String::new(), except })
        }
        _ => Err("Unknown request".into()),
    }
}

fn switches(proxy: &Proxy) -> String {
    let mut text = String::new();
    if !proxy.script.is_empty() {
        text += &format!("--proxy-pac-url={}\n", proxy.script);
    }
    if !proxy.server.is_empty() {
        text += &format!("--proxy-server={}\n", proxy.server);
        if !proxy.except.is_empty() {
            text += &format!("--proxy-bypass-list={}\n", proxy.except.join(";"));
        }
    }
    text
}

fn read_switches(text: &str) -> Proxy {
    let after = |start: &str| text.lines().find_map(|line| line.strip_prefix(start)).unwrap_or_default().to_owned();
    let except = after("--proxy-bypass-list=").split(';').filter(|name| !name.is_empty()).map(str::to_owned).collect();
    Proxy { server: after("--proxy-server="), script: after("--proxy-pac-url="), except }
}

fn now() -> Proxy {
    read_switches(&fs::read_to_string(file()).unwrap_or_default())
}

pub fn state() -> Value {
    let proxy = now();
    let (way, place) = proxy.server.split_once("://").unwrap_or(("http", ""));
    let (host, port) = place.rsplit_once(':').unwrap_or((place, ""));
    let mode = if !proxy.script.is_empty() { "script" } else if !proxy.server.is_empty() { "server" } else { "off" };
    json!({ "mode": mode, "kind": if way == "socks5" { "socks" } else { "http" }, "host": host, "port": port, "except": proxy.except.join(", "), "script": proxy.script })
}

fn gsettings(proxy: &Proxy) {
    let set = |schema: &str, key: &str, value: &str| drop(run("gsettings", &["set", schema, key, value], 5));
    let (way, place) = proxy.server.split_once("://").unwrap_or(("http", ""));
    let (host, port) = place.rsplit_once(':').unwrap_or(("", "0"));
    let empty = ("", "0");
    let (http, socks) = if way == "socks5" { (empty, (host, port)) } else { ((host, port), empty) };
    for (kind, (host, port)) in [("http", http), ("https", http), ("socks", socks)] {
        let schema = format!("org.gnome.system.proxy.{kind}");
        set(&schema, "host", host);
        set(&schema, "port", port);
    }
    let list = ["localhost", "127.0.0.0/8", "::1"].into_iter().chain(proxy.except.iter().map(String::as_str)).map(|name| format!("'{name}'")).collect::<Vec<_>>().join(", ");
    set("org.gnome.system.proxy", "ignore-hosts", &format!("[{list}]"));
    set("org.gnome.system.proxy", "autoconfig-url", &proxy.script);
    let mode = if !proxy.script.is_empty() { "auto" } else if !proxy.server.is_empty() { "manual" } else { "none" };
    set("org.gnome.system.proxy", "mode", mode);
}

/// Programs without a window of settings read these. A script cannot be told in this way.
fn flatpaks(proxy: &Proxy) -> Answer<()> {
    let list = [&["localhost".to_owned(), "127.0.0.1".to_owned()], &proxy.except[..]].concat().join(",");
    let words: Vec<String> = VARIABLES.iter().map(|name| {
        let value = if name.eq_ignore_ascii_case("no_proxy") { &list } else { &proxy.server };
        if proxy.server.is_empty() { format!("--unset-env={name}") } else { format!("--env={name}={value}") }
    }).collect();
    let args: Vec<&str> = ["override", "--user"].into_iter().chain(words.iter().map(String::as_str)).collect();
    run("flatpak", &args, 20).map(drop)
}

pub fn set(wish: &Value) -> Answer<()> {
    let proxy = read(wish)?;
    if proxy == Proxy::default() {
        if file().exists() {
            fs::remove_file(file()).map_err(crate::files::why)?;
        }
    } else {
        fs::create_dir_all(home().join(".config/universal-os")).map_err(crate::files::why)?;
        traces::replace(&file(), &switches(&proxy)).map_err(crate::files::why)?;
    }
    gsettings(&proxy);
    let result = flatpaks(&proxy);
    // The updates come with a proxy of their own. Without it they would only fail later.
    let _ = warden::ask(&json!({ "ask": "proxy", "server": proxy.server }), |_| ());
    result
}

/// At the start of this program, before anything else runs: curl reads the same words.
pub fn for_this_program() {
    let proxy = now();
    if proxy.server.is_empty() {
        return;
    }
    for name in VARIABLES {
        let value = if name.eq_ignore_ascii_case("no_proxy") { format!("localhost,127.0.0.1,{}", proxy.except.join(",")) } else { proxy.server.clone() };
        std::env::set_var(name, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proxy_is_checked_and_kept() {
        let wish = json!({ "mode": "server", "host": "http://proxy.example.org/", "port": "8080", "except": "*.example.org, 10.0.0.1" });
        let proxy = read(&wish).unwrap();
        assert_eq!(switches(&proxy), "--proxy-server=http://proxy.example.org:8080\n--proxy-bypass-list=*.example.org;10.0.0.1\n");
        assert_eq!(read_switches(&switches(&proxy)), proxy);
        assert_eq!(switches(&read(&json!({ "mode": "off" })).unwrap()), "");
        assert_eq!(read(&json!({ "mode": "server", "kind": "socks", "host": "a", "port": 1080 })).unwrap().server, "socks5://a:1080");
        for bad in [json!({ "mode": "server", "host": "a b", "port": 1 }), json!({ "mode": "server", "host": "a", "port": 0 }), json!({ "mode": "server", "host": "a", "port": 1, "except": "--x" }), json!({ "mode": "script", "script": "file:///x" }), json!({ "mode": "script", "script": "http://a\n--load-extension=/x" })] {
            assert!(read(&bad).is_err(), "{bad}");
        }
    }
}
