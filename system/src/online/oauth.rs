//! Signing in on the website of a provider (OAuth 2.0 for apps, RFC 8252, with PKCE, RFC 7636). The
//! browser of the person shows the page, and the answer comes back to a door that only this computer
//! can reach. Nobody types a password here.
//!
//! A provider lets in only programs that it knows. The numbers by which it knows this one are in
//! clients.json. Without a number this way is not offered.

use super::http::{Client, Pass, Url};
use crate::run::Answer;
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CLIENTS: &str = include_str!("clients.json");
/// How long somebody may take on the website.
const PATIENCE: Duration = Duration::from_secs(10 * 60);

pub struct Provider {
    pub id: &'static str,
    page: &'static str,
    token: &'static str,
    /// Microsoft wants the name of this computer and not its number.
    door: &'static str,
    scopes: &'static str,
    more: &'static str,
}

const PROVIDERS: [Provider; 2] = [
    Provider {
        id: "google",
        page: "https://accounts.google.com/o/oauth2/v2/auth",
        token: "https://oauth2.googleapis.com/token",
        door: "127.0.0.1",
        scopes: "openid email https://mail.google.com/ https://www.googleapis.com/auth/calendar https://www.googleapis.com/auth/carddav",
        more: "&access_type=offline&prompt=consent",
    },
    Provider {
        id: "microsoft",
        page: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
        token: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
        door: "localhost",
        scopes: "openid email offline_access https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send",
        more: "&prompt=select_account",
    },
];

pub fn provider(id: &str) -> Answer<&'static Provider> {
    PROVIDERS.iter().find(|provider| provider.id == id).ok_or("Unknown provider".into())
}

impl Provider {
    fn client(&self) -> (String, String) {
        let all: Value = serde_json::from_str(CLIENTS).unwrap_or_default();
        let text = |key: &str| all[self.id][key].as_str().unwrap_or_default().trim().to_owned();
        (text("id"), text("secret"))
    }
}

/// Which providers know this system: { google, microsoft }.
pub fn known() -> Value {
    PROVIDERS.iter().map(|provider| (provider.id.to_owned(), Value::from(!provider.client().0.is_empty()))).collect::<serde_json::Map<_, _>>().into()
}

/* ---------- Texts ---------- */

/// Base64 for addresses, without the signs at its end.
fn base64(bytes: &[u8]) -> String {
    crate::mail::imap::base64(bytes).replace('+', "-").replace('/', "_").trim_end_matches('=').to_owned()
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut bits, mut count) = (0u32, 0);
    for letter in text.trim_end_matches('=').bytes() {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(out)
}

fn encode(text: &str) -> String {
    text.bytes().map(|letter| if letter.is_ascii_alphanumeric() || b"-._~".contains(&letter) { (letter as char).to_string() } else { format!("%{letter:02X}") }).collect()
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| text.get(at + 1..at + 3).and_then(|code| u8::from_str_radix(code, 16).ok())).flatten();
        out.push(code.unwrap_or(if bytes[at] == b'+' { b' ' } else { bytes[at] }));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether an address is one of the pages for signing in.
pub fn is_page(address: &str) -> bool {
    PROVIDERS.iter().any(|provider| address.strip_prefix(provider.page).is_some_and(|rest| rest.starts_with('?')))
}

fn form(fields: &[(&str, &str)]) -> String {
    fields.iter().filter(|(_, value)| !value.is_empty()).map(|(key, value)| format!("{key}={}", encode(value))).collect::<Vec<_>>().join("&")
}

/* ---------- The website ---------- */

/// Waits for the browser to come back. One at a time: a new one takes the place of the last.
pub struct Visit {
    provider: &'static Provider,
    door: TcpListener,
    back: String,
    state: String,
    verifier: String,
}

/// What came back from the website.
#[derive(Debug)]
pub struct Signed {
    pub refresh: String,
    pub access: String,
    pub life: u64,
    pub address: String,
}

impl Visit {
    pub fn new(provider: &'static Provider) -> Answer<Visit> {
        if provider.client().0.is_empty() {
            return Err("This provider does not know Universal OS yet".into());
        }
        Visit::open(provider)
    }

    fn open(provider: &'static Provider) -> Answer<Visit> {
        let door = TcpListener::bind("127.0.0.1:0").map_err(|error| format!("The website cannot answer: {error}"))?;
        let port = door.local_addr().map_err(|error| error.to_string())?.port();
        door.set_nonblocking(true).map_err(|error| error.to_string())?;
        Ok(Visit { provider, door, back: format!("http://{}:{port}", provider.door), state: base64(&super::random_bytes()), verifier: base64(&super::random_bytes()) })
    }

    /// The page for the browser. `hint` is the address, when it is known.
    pub fn page(&self, hint: &str) -> String {
        let challenge = base64(digest(&SHA256, self.verifier.as_bytes()).as_ref());
        let client = self.provider.client().0;
        let fields = form(&[
            ("client_id", &client), ("redirect_uri", &self.back), ("response_type", "code"), ("scope", self.provider.scopes),
            ("state", &self.state), ("code_challenge", &challenge), ("code_challenge_method", "S256"), ("login_hint", hint),
        ]);
        format!("{}?{fields}{}", self.provider.page, self.provider.more)
    }

    /// Waits for the browser. `goes_on` says whether somebody still wants this.
    fn code(&self, goes_on: impl Fn() -> bool) -> Answer<String> {
        let end = Instant::now() + PATIENCE;
        while Instant::now() < end && goes_on() {
            match self.door.accept() {
                Ok((stream, _)) => {
                    if let Some(answer) = hear(stream, &self.state) {
                        return answer;
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(250)),
            }
        }
        Err("Nobody signed in on the website".into())
    }

    pub fn wait(self, goes_on: impl Fn() -> bool) -> Answer<Signed> {
        let code = self.code(goes_on)?;
        let (id, secret) = self.provider.client();
        let answer = ask(self.provider.token, &[
            ("client_id", &id), ("client_secret", &secret), ("code", &code), ("code_verifier", &self.verifier),
            ("grant_type", "authorization_code"), ("redirect_uri", &self.back),
        ])?;
        signed(&answer)
    }
}

fn signed(answer: &Value) -> Answer<Signed> {
    let text = |key: &str| answer[key].as_str().unwrap_or_default().to_owned();
    // This came directly from the provider over an encrypted connection, so nobody else wrote it.
    let about = text("id_token").split('.').nth(1).and_then(from_base64).and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()).unwrap_or_default();
    let address = ["email", "preferred_username"].iter().find_map(|key| about[key].as_str()).unwrap_or_default().to_owned();
    if text("refresh_token").is_empty() || address.is_empty() {
        return Err("The provider did not allow everything that is needed. Try it again and leave all boxes checked".into());
    }
    Ok(Signed { refresh: text("refresh_token"), access: text("access_token"), life: answer["expires_in"].as_u64().unwrap_or(0), address })
}

const PAGE: &str = "<!doctype html><meta charset=\"utf-8\"><title>Universal OS</title><style>body{font:18px/1.5 system-ui,sans-serif;display:grid;place-items:center;height:90vh;margin:0;color-scheme:light dark}</style><p>";

/// One request of the browser. None when it was about something else, such as the icon of the page.
fn hear(stream: TcpStream, state: &str) -> Option<Answer<String>> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut reader = BufReader::new(stream.take(16 << 10));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    // The rest of the request, so that the browser does not see a broken connection.
    let mut rest = String::new();
    while reader.read_line(&mut rest).is_ok_and(|count| count > 2) {
        rest.clear();
    }
    let answer = answer_of(&line, state);
    let text = match &answer {
        None => "",
        Some(Ok(_)) => "You are signed in. You can close this page.",
        Some(Err(_)) => "This did not work. Go back to Settings and try it again.",
    };
    let mut stream = reader.into_inner().into_inner();
    let status = if answer.is_some() { "200 OK" } else { "404 Not Found" };
    let page = format!("{PAGE}{text}</p>");
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{page}", page.len());
    answer
}

/// Reads "GET /?code=…&state=… HTTP/1.1". Somebody who does not know our state is not the website.
fn answer_of(line: &str, state: &str) -> Option<Answer<String>> {
    let path = line.strip_prefix("GET ")?.split(' ').next()?;
    let (_, query) = path.split_once('?')?;
    let get = |name: &str| query.split('&').filter_map(|pair| pair.split_once('=')).find(|(key, _)| *key == name).map(|(_, value)| decode(value));
    if get("state").as_deref() != Some(state) {
        return None;
    }
    match (get("code").filter(|code| !code.is_empty()), get("error")) {
        (Some(code), _) => Some(Ok(code)),
        (None, Some(error)) if error == "access_denied" => Some(Err("You did not allow this on the website".into())),
        _ => Some(Err("The website reported a problem".into())),
    }
}

/* ---------- Tokens ---------- */

/// The provider took the permission back, or the person did.
pub const ENDED: &str = "This account has to be signed in to again";

fn ask(address: &str, fields: &[(&str, &str)]) -> Answer<Value> {
    let url = Url::parse(address)?;
    let reply = Client::new(Pass::None).ask("POST", &url, &[("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json")], &form(fields))?;
    let answer: Value = serde_json::from_str(&reply.text()).unwrap_or_default();
    if reply.is_good() && answer["access_token"].is_string() {
        return Ok(answer);
    }
    Err(match answer["error"].as_str() {
        Some("invalid_grant" | "interaction_required" | "consent_required") => ENDED.into(),
        Some(word) => format!("The provider refused this ({})", word.chars().filter(|letter| letter.is_ascii_alphanumeric() || *letter == '_').take(40).collect::<String>()),
        None => reply.trouble(),
    })
}

/// Tokens that are good for about an hour. They are never written down.
static TOKENS: Mutex<Option<HashMap<String, (String, Instant)>>> = Mutex::new(None);
/// How to get a new one for an account. The service sets it, because it keeps the accounts.
type Renew = Box<dyn Fn(&str) -> Answer<(String, u64)> + Send + Sync>;
static RENEW: std::sync::OnceLock<Renew> = std::sync::OnceLock::new();

pub fn on_renew(renew: Renew) {
    let _ = RENEW.set(renew);
}

pub fn keep(account: &str, access: String, life: u64) {
    // A little earlier, so that it does not end on its way.
    let end = Instant::now() + Duration::from_secs(life.saturating_sub(120));
    TOKENS.lock().unwrap().get_or_insert_default().insert(account.to_owned(), (access, end));
}

pub fn forget(account: &str) {
    TOKENS.lock().unwrap().get_or_insert_default().remove(account);
}

/// A token for an account that is good now.
pub fn token(account: &str) -> Answer<String> {
    let known = TOKENS.lock().unwrap().get_or_insert_default().get(account).filter(|(_, end)| Instant::now() < *end).map(|(token, _)| token.clone());
    if let Some(token) = known {
        return Ok(token);
    }
    let (access, life) = RENEW.get().ok_or(ENDED)?(account)?;
    keep(account, access.clone(), life);
    Ok(access)
}

/// { access, life, refresh }. Some providers give a new refresh token each time, and end the old one.
pub fn renew(provider: &str, refresh: &str) -> Answer<(String, u64, Option<String>)> {
    let provider = self::provider(provider)?;
    let (id, secret) = provider.client();
    let answer = ask(provider.token, &[("client_id", &id), ("client_secret", &secret), ("grant_type", "refresh_token"), ("refresh_token", refresh)])?;
    let access = answer["access_token"].as_str().unwrap_or_default().to_owned();
    Ok((access, answer["expires_in"].as_u64().unwrap_or(0), answer["refresh_token"].as_str().map(str::to_owned)))
}

/// How mail servers want a token (XOAUTH2).
pub fn for_mail(user: &str, token: &str) -> String {
    crate::mail::imap::base64(format!("user={user}\u{1}auth=Bearer {token}\u{1}\u{1}").as_bytes())
}

/// The servers of a provider that is signed in to on its website.
pub fn servers(provider: &str, address: &str) -> Value {
    let server = |host: &str, port: u16| json!({ "host": host, "port": port, "starttls": port == 587, "user": address });
    match provider {
        "google" => json!({
            "imap": server("imap.gmail.com", 993), "smtp": server("smtp.gmail.com", 465),
            "calendar": { "server": format!("https://apidata.googleusercontent.com/caldav/v2/{}/user", encode(address)) },
            "contacts": { "server": "https://www.googleapis.com/" },
        }),
        // Calendars and contacts of Microsoft have no open way like CalDAV and CardDAV.
        _ => json!({ "imap": server("outlook.office365.com", 993), "smtp": server("smtp.office365.com", 587) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_asks_for_a_code_that_only_we_can_use() {
        let visit = Visit::open(provider("google").unwrap()).unwrap();
        let page = visit.page("sam@example.com");
        let challenge = base64(digest(&SHA256, visit.verifier.as_bytes()).as_ref());
        assert!(page.starts_with("https://accounts.google.com/o/oauth2/v2/auth?") && page.contains(&format!("code_challenge={challenge}&code_challenge_method=S256")));
        assert!(page.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A") && page.contains("login_hint=sam%40example.com") && !page.contains(&visit.verifier));
        assert_eq!(visit.verifier.len(), 43);
        // The example of RFC 7636.
        assert_eq!(base64(digest(&SHA256, b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").as_ref()), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn only_the_website_is_heard() {
        assert_eq!(answer_of("GET /?state=s1&code=4%2FabC HTTP/1.1", "s1").unwrap().unwrap(), "4/abC");
        assert!(answer_of("GET /?state=s1&error=access_denied HTTP/1.1", "s1").unwrap().is_err());
        for line in ["GET /favicon.ico HTTP/1.1", "GET /?code=x HTTP/1.1", "GET /?state=s2&code=x HTTP/1.1", "POST /?state=s1&code=x HTTP/1.1", ""] {
            assert!(answer_of(line, "s1").is_none(), "{line}");
        }
    }

    #[test]
    fn the_browser_comes_back() {
        let visit = Visit::open(provider("microsoft").unwrap()).unwrap();
        let (port, state) = (visit.door.local_addr().unwrap().port(), visit.state.clone());
        let browser = std::thread::spawn(move || {
            let mut answers = Vec::new();
            for path in ["/favicon.ico".to_owned(), format!("/?code=abc&state={state}")] {
                let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
                write!(stream, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
                let mut answer = String::new();
                stream.read_to_string(&mut answer).unwrap();
                answers.push(answer);
            }
            answers
        });
        assert_eq!(visit.code(|| true).unwrap(), "abc");
        let answers = browser.join().unwrap();
        assert!(answers[0].starts_with("HTTP/1.1 404") && answers[1].contains("You are signed in"));
        assert!(Visit::open(provider("google").unwrap()).unwrap().code(|| false).is_err());
    }

    #[test]
    fn the_address_comes_from_the_provider() {
        let token = format!("x.{}.y", base64(br#"{"email":"sam@example.com"}"#));
        let good = signed(&json!({ "id_token": token, "refresh_token": "r", "access_token": "a", "expires_in": 3599 })).unwrap();
        assert_eq!((good.address.as_str(), good.life), ("sam@example.com", 3599));
        assert!(signed(&json!({ "id_token": token, "access_token": "a" })).is_err());
        // The example of Microsoft.
        assert_eq!(for_mail("test@contoso.onmicrosoft.com", "EwBAAl3BAAUFFpUAo7J3Ve0bjLBWZWCclRC3EoAA"), "dXNlcj10ZXN0QGNvbnRvc28ub25taWNyb3NvZnQuY29tAWF1dGg9QmVhcmVyIEV3QkFBbDNCQUFVRkZwVUFvN0ozVmUwYmpMQldaV0NjbFJDM0VvQUEBAQ==");
    }

    #[test]
    fn without_a_number_the_way_is_not_offered() {
        for (id, is_known) in known().as_object().unwrap() {
            assert_eq!(Visit::new(provider(id).unwrap()).is_ok(), is_known == true);
        }
    }
}
