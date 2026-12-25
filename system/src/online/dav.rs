//! What calendars (CalDAV, RFC 4791) and address books (CardDAV, RFC 6352) of a server are asked:
//! where they are, what changed in them since the last time (RFC 6578), and the changes from here.

use super::http::{canon, Client, Reply, Url, REFUSED};
use super::xml::{escape, Node, Space};
use crate::run::Answer;
use serde_json::{json, Value};

/// So many things are read with one request.
const PART: usize = 50;
const MOST_COLLECTIONS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Calendar,
    Contacts,
}

impl What {
    pub const BOTH: [What; 2] = [What::Calendar, What::Contacts];

    pub fn name(self) -> &'static str {
        match self {
            What::Calendar => "calendar",
            What::Contacts => "contacts",
        }
    }

    pub fn from(name: &str) -> Answer<What> {
        What::BOTH.into_iter().find(|what| what.name() == name).ok_or("Unknown kind".into())
    }

    fn space(self) -> Space {
        if self == What::Calendar { Space::Calendar } else { Space::Contacts }
    }

    /// The names of the same thing in the two worlds.
    fn words(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            What::Calendar => ("calendar-home-set", "calendar", "calendar-multiget", "calendar-data"),
            What::Contacts => ("addressbook-home-set", "addressbook", "addressbook-multiget", "address-data"),
        }
    }

    pub fn end(self) -> &'static str {
        if self == What::Calendar { "ics" } else { "vcf" }
    }
}

const SPACES: &str = r#"xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:r="urn:ietf:params:xml:ns:carddav" xmlns:s="http://calendarserver.org/ns/" xmlns:i="http://apple.com/ns/ical/""#;
const XML: (&str, &str) = ("Content-Type", "application/xml; charset=utf-8");

fn find(props: &str) -> String {
    format!(r#"<?xml version="1.0" encoding="utf-8"?><d:propfind {SPACES}><d:prop>{props}</d:prop></d:propfind>"#)
}

/// The properties of one thing that the server has, and none that it says it has not.
struct Found {
    href: String,
    status: u16,
    props: Vec<Node>,
}

impl Found {
    fn get(&self, space: Space, name: &str) -> Option<&Node> {
        self.props.iter().find(|node| node.is(space, name))
    }

    fn text(&self, space: Space, name: &str) -> Option<String> {
        self.get(space, name).map(|node| node.text.clone()).filter(|text| !text.is_empty())
    }

    /// Where a property points to.
    fn link(&self, space: Space, name: &str) -> Option<String> {
        self.get(space, name)?.get(Space::Dav, "href").map(|node| node.text.clone()).filter(|text| !text.is_empty())
    }
}

/// "HTTP/1.1 404 Not Found" as 404.
fn code(node: Option<&Node>) -> Option<u16> {
    node?.text.split_whitespace().nth(1)?.parse().ok()
}

fn read(top: Node) -> Answer<(Vec<Found>, Option<String>)> {
    if !top.is(Space::Dav, "multistatus") {
        return Err("The server was not understood".into());
    }
    let mut token = None;
    let mut list = Vec::new();
    for part in top.children {
        if part.is(Space::Dav, "sync-token") {
            token = Some(part.text).filter(|text| !text.is_empty());
        } else if part.is(Space::Dav, "response") {
            let status = code(part.get(Space::Dav, "status")).unwrap_or(200);
            let href = part.get(Space::Dav, "href").map(|node| node.text.clone()).unwrap_or_default();
            let good = part.children.into_iter().filter(|node| node.is(Space::Dav, "propstat") && code(node.get(Space::Dav, "status")).is_none_or(|code| code < 300));
            let props = good.flat_map(|node| node.children).filter(|node| node.is(Space::Dav, "prop")).flat_map(|node| node.children).collect();
            list.push(Found { href, status, props });
        }
    }
    Ok((list, token))
}

fn several(reply: Reply) -> Answer<(Vec<Found>, Option<String>)> {
    if reply.status == 207 { read(reply.xml()?) } else { Err(reply.trouble()) }
}

fn look(client: &mut Client, url: &Url, depth: &str, props: &str) -> Answer<Vec<Found>> {
    let reply = client.ask("PROPFIND", url, &[("Depth", depth), XML], &find(props))?;
    several(reply).map(|(list, _)| list)
}

/* ---------- Finding the place ---------- */

/// Asks without a password first. Only an address where such a server answers gets one, and only
/// when it is in the same house as the one that the person has seen.
fn door(client: &mut Client, seen: &Url, start: Url, props: &str) -> Answer<Option<(Url, Vec<Found>)>> {
    let mut url = start;
    for _ in 0..5 {
        let mut reply = client.ask_openly("PROPFIND", &url, &[("Depth", "0"), XML], &find(props))?;
        if matches!(reply.status, 401 | 403 | 207) {
            if !seen.is_near(&url) {
                return Err(format!("{} sends to another server, {}. Enter that one as the server if you trust it", seen.host, url.host));
            }
            reply = client.ask("PROPFIND", &url, &[("Depth", "0"), XML], &find(props))?;
        }
        match reply.status {
            207 => return Ok(Some((url, several(reply)?.0))),
            301 | 302 | 303 | 307 | 308 => {
                let place = reply.header("location").ok_or("The server was not understood")?;
                // Behind some gates the server does not know that it is encrypted.
                let place = place.strip_prefix(&format!("http://{}/", url.host)).map_or(place.to_owned(), |path| format!("/{path}"));
                url = url.join(&place)?;
            }
            401 => return Err(REFUSED.into()),
            _ => return Ok(None),
        }
    }
    Ok(None)
}

/// Whether a server has calendars or contacts at all. Nobody is named for that.
pub fn is_there(client: &mut Client, server: &Url, what: What) -> bool {
    let known = format!("/.well-known/{}", if what == What::Calendar { "caldav" } else { "carddav" });
    let Ok(mut url) = server.join(&known) else { return false };
    for _ in 0..4 {
        let Ok(reply) = client.ask_openly("PROPFIND", &url, &[("Depth", "0"), XML], &find("<d:current-user-principal/>")) else { return false };
        let next = reply.header("location").filter(|_| (300..400).contains(&reply.status)).and_then(|place| url.join(place).ok());
        match next.filter(|next| server.is_near(next)) {
            Some(next) => url = next,
            // Any website can ask for a password. Only these servers say what they are.
            None => return reply.status == 207 || (reply.status == 401 && (url.path != known || reply.header("dav").is_some())),
        }
    }
    false
}

/// The folders where the calendars or address books of a person are, as whole addresses.
/// `server` is what the person has seen and agreed to.
pub fn homes(client: &mut Client, server: &Url, what: What) -> Answer<Vec<String>> {
    let (home, ..) = what.words();
    let short = if what == What::Calendar { "c" } else { "r" };
    let props = format!("<d:current-user-principal/><d:principal-URL/><d:resourcetype/><{short}:{home}/>");
    let known = format!("/.well-known/{}", if what == What::Calendar { "caldav" } else { "carddav" });
    let below = format!("{}/remote.php/dav/", server.path.trim_end_matches('/'));
    let mut starts = vec![known, "/".to_owned(), below];
    if server.path != "/" {
        starts.insert(0, server.path.clone());
    }
    let mut trouble = None;
    for start in starts {
        let found = match door(client, server, server.join(&start)?, &props) {
            Ok(Some(found)) => found,
            Ok(None) => continue,
            // Another path would only give the wrong password again.
            Err(reason) if reason == REFUSED => return Err(reason),
            Err(reason) => {
                trouble = Some(reason);
                continue;
            }
        };
        if let Some(list) = homes_from(client, server, &found, what, &props)? {
            return Ok(list);
        }
    }
    let kind = if what == What::Calendar { "calendars" } else { "contacts" };
    Err(trouble.unwrap_or_else(|| format!("No {kind} were found on {}", server.host)))
}

fn homes_from(client: &mut Client, server: &Url, (url, list): &(Url, Vec<Found>), what: What, props: &str) -> Answer<Option<Vec<String>>> {
    let (home, kind, ..) = what.words();
    let all = |url: &Url, list: &[Found]| -> Answer<Vec<String>> {
        let sets = list.iter().filter_map(|found| found.get(what.space(), home));
        let links = sets.flat_map(|set| set.all(Space::Dav, "href")).filter(|node| !node.text.is_empty());
        let mut out = Vec::new();
        for link in links {
            let place = url.join(&link.text)?;
            if !server.is_near(&place) {
                return Err(format!("{} sends to another server, {}", server.host, place.host));
            }
            out.push(place.show());
        }
        Ok(out)
    };
    let direct = all(url, list)?;
    if !direct.is_empty() {
        return Ok(Some(direct));
    }
    let person = list.iter().find_map(|found| found.link(Space::Dav, "current-user-principal").or_else(|| found.link(Space::Dav, "principal-URL")));
    if let Some(person) = person {
        let place = url.join(&person)?;
        if !server.is_near(&place) {
            return Err(format!("{} sends to another server, {}", server.host, place.host));
        }
        let homes = all(&place, &look(client, &place, "0", props)?)?;
        if !homes.is_empty() {
            return Ok(Some(homes));
        }
    }
    // The person gave the address of one calendar.
    let is_one = list.iter().any(|found| found.get(Space::Dav, "resourcetype").is_some_and(|node| node.get(what.space(), kind).is_some()));
    Ok(is_one.then(|| vec![url.show()]))
}

/* ---------- Calendars and address books ---------- */

#[derive(Clone, Debug, PartialEq)]
pub struct Collection {
    pub url: String,
    pub name: String,
    pub color: String,
    /// Both change with everything in it. Not every server has both.
    pub token: Option<String>,
    pub ctag: Option<String>,
    pub read_only: bool,
    /// The server itself tells the guests of an event.
    pub invites: bool,
}

impl Collection {
    pub fn show(&self) -> Value {
        json!({ "url": self.url, "name": self.name, "color": self.color, "readOnly": self.read_only, "invites": self.invites })
    }
}

/// "#RRGGBBAA" and "#RRGGBB" as "#rrggbb".
fn color(text: Option<String>) -> String {
    let text = text.unwrap_or_default().to_ascii_lowercase();
    let good = matches!(text.len(), 7 | 9) && text.starts_with('#') && text[1..].bytes().all(|letter| letter.is_ascii_hexdigit());
    if good { text[..7].to_owned() } else { String::new() }
}

fn clean(text: &str, longest: usize) -> String {
    text.chars().filter(|letter| !letter.is_control()).take(longest).collect::<String>().trim().to_owned()
}

pub fn collections(client: &mut Client, home: &str, what: What) -> Answer<Vec<Collection>> {
    let home = Url::parse(home)?;
    let props = "<d:resourcetype/><d:displayname/><d:sync-token/><s:getctag/><i:calendar-color/><c:supported-calendar-component-set/><d:current-user-privilege-set/>";
    let reply = client.ask("PROPFIND", &home, &[("Depth", "1"), XML], &find(props))?;
    let invites = reply.header("dav").is_some_and(|abilities| abilities.contains("calendar-auto-schedule"));
    let (found, _) = several(reply)?;
    let (_, kind, ..) = what.words();
    let mut list = Vec::new();
    for one in found {
        let is_ours = one.get(Space::Dav, "resourcetype").is_some_and(|node| node.get(what.space(), kind).is_some());
        // Lists of tasks look like calendars too.
        let events = one.get(Space::Calendar, "supported-calendar-component-set").is_none_or(|set| set.children.is_empty() || set.children.iter().any(|comp| comp.label.eq_ignore_ascii_case("VEVENT")));
        if !is_ours || (what == What::Calendar && !events) || list.len() >= MOST_COLLECTIONS {
            continue;
        }
        let url = home.join(&one.href)?;
        if !home.is_near(&url) {
            continue;
        }
        let read_only = one.get(Space::Dav, "current-user-privilege-set").is_some_and(|set| {
            let rights = set.all(Space::Dav, "privilege").flat_map(|node| &node.children);
            !set.children.is_empty() && !rights.into_iter().any(|right| ["all", "write", "write-content", "bind"].iter().any(|name| right.is(Space::Dav, name)))
        });
        let last = canon(url.path.trim_end_matches('/').rsplit('/').next().unwrap_or_default());
        let name = clean(&one.text(Space::Dav, "displayname").unwrap_or(last), 100);
        list.push(Collection {
            url: Url { path: canon(&url.path), ..url }.show(),
            name: if name.is_empty() { "Calendar".into() } else { name },
            color: color(one.text(Space::Apple, "calendar-color")),
            token: one.text(Space::Dav, "sync-token"),
            ctag: one.text(Space::Server, "getctag"),
            read_only,
            invites: invites && what == What::Calendar,
        });
    }
    Ok(list)
}

/* ---------- What is in one ---------- */

/// A thing in a collection: where it is, and the sign of how it is now.
pub type Mark = (String, String);

fn marks(url: &Url, found: &[Found]) -> Vec<Mark> {
    let own = canon(&url.path);
    let place = |href: &str| url.join(href).ok().filter(|place| place.host == url.host).map(|place| canon(&place.path));
    found.iter().filter(|one| one.status < 300)
        .filter(|one| one.get(Space::Dav, "resourcetype").is_none_or(|node| node.get(Space::Dav, "collection").is_none()))
        .filter_map(|one| Some((place(&one.href)?, one.text(Space::Dav, "getetag")?)))
        .filter(|(place, _)| *place != own)
        .collect()
}

pub fn list(client: &mut Client, url: &str) -> Answer<Vec<Mark>> {
    let url = Url::parse(url)?;
    Ok(marks(&url, &look(client, &url, "1", "<d:getetag/><d:resourcetype/>")?))
}

#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub there: Vec<Mark>,
    pub gone: Vec<String>,
    pub token: String,
}

/// What changed since a token. None when the server does not know the token any more, and then
/// everything has to be compared.
pub fn changes(client: &mut Client, url: &str, token: &str) -> Answer<Option<Changes>> {
    let url = Url::parse(url)?;
    let mut all = Changes { token: token.to_owned(), ..Changes::default() };
    for _ in 0..200 {
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><d:sync-collection {SPACES}><d:sync-token>{}</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:getetag/></d:prop></d:sync-collection>"#,
            escape(&all.token)
        );
        let reply = client.ask("REPORT", &url, &[("Depth", "0"), XML], &body)?;
        if matches!(reply.status, 400 | 403 | 405 | 409 | 410 | 412 | 415 | 501) {
            return Ok(None);
        }
        let (found, token) = several(reply)?;
        let Some(token) = token else { return Ok(None) };
        let own = canon(&url.path);
        // Too much for one answer: the rest comes with the new token.
        let more = found.iter().any(|one| one.status == 507 && url.join(&one.href).is_ok_and(|place| canon(&place.path) == own));
        all.gone.extend(found.iter().filter(|one| one.status == 404).filter_map(|one| Some(canon(&url.join(&one.href).ok()?.path))));
        all.there.extend(marks(&url, &found));
        let is_same = token == all.token;
        all.token = token;
        if !more || is_same {
            return Ok(Some(all));
        }
    }
    Ok(None)
}

/// { place, mark, text } of the things at these places. Those that are not there are left out.
pub fn texts(client: &mut Client, url: &str, what: What, places: &[String], add: &mut dyn FnMut(Vec<(String, String, String)>) -> Answer<()>) -> Answer<()> {
    let url = Url::parse(url)?;
    let (_, _, report, data) = what.words();
    let short = if what == What::Calendar { "c" } else { "r" };
    for part in places.chunks(PART) {
        let hrefs: String = part.iter().map(|place| format!("<d:href>{}</d:href>", escape(place))).collect();
        let body = format!(r#"<?xml version="1.0" encoding="utf-8"?><{short}:{report} {SPACES}><d:prop><d:getetag/><{short}:{data}/></d:prop>{hrefs}</{short}:{report}>"#);
        let reply = client.ask("REPORT", &url, &[("Depth", "1"), XML], &body)?;
        let (found, _) = several(reply)?;
        let read = found.iter().filter_map(|one| {
            let place = canon(&url.join(&one.href).ok()?.path);
            Some((place, one.text(Space::Dav, "getetag")?, one.text(what.space(), data)?))
        });
        add(read.collect())?;
    }
    Ok(())
}

pub fn text(client: &mut Client, url: &str, what: What, place: &str) -> Answer<Option<(String, String)>> {
    let mut found = None;
    texts(client, url, what, &[place.to_owned()], &mut |list| {
        found = list.into_iter().find(|(own, ..)| own == place).map(|(_, mark, text)| (mark, text));
        Ok(())
    })?;
    Ok(found)
}

/* ---------- Changes from here ---------- */

#[derive(Debug, PartialEq)]
pub enum Sent {
    /// It is there now, at this place. The mark is missing when the server changed something in it.
    Done { place: String, mark: Option<String> },
    /// Somebody else was faster.
    Conflict,
    /// The server never takes this.
    Refused(String),
}

/// Writes a thing. Without a mark it has to be new, and with one it has to be unchanged.
pub fn put(client: &mut Client, url: &str, what: What, place: &str, mark: Option<&str>, text: &str) -> Answer<Sent> {
    let url = Url::parse(url)?;
    let to = url.join(place)?;
    let kind = if what == What::Calendar { "text/calendar; charset=utf-8" } else { "text/vcard; charset=utf-8" };
    // The contacts of Google get their names from the server.
    let is_named = !(what == What::Contacts && mark.is_none() && url.host == "www.googleapis.com");
    let reply = if is_named {
        let only = mark.map_or(("If-None-Match", "*"), |mark| ("If-Match", mark));
        client.ask("PUT", &to, &[("Content-Type", kind), only], text)?
    } else {
        client.ask("POST", &url, &[("Content-Type", kind)], text)?
    };
    let given = reply.header("location").filter(|_| !is_named).and_then(|place| url.join(place).ok()).map(|place| canon(&place.path));
    Ok(match reply.status {
        200..=299 => Sent::Done { place: given.unwrap_or_else(|| place.to_owned()), mark: reply.header("etag").map(str::to_owned) },
        404 | 410 | 412 => Sent::Conflict,
        400 | 403 | 405 | 409 | 413 | 415 | 422 => Sent::Refused(reply.trouble()),
        _ => return Err(reply.trouble()),
    })
}

pub fn delete(client: &mut Client, url: &str, place: &str, mark: &str) -> Answer<Sent> {
    let to = Url::parse(url)?.join(place)?;
    let reply = client.ask("DELETE", &to, &[("If-Match", mark)], "")?;
    Ok(match reply.status {
        200..=299 | 404 | 410 => Sent::Done { place: place.to_owned(), mark: None },
        412 => Sent::Conflict,
        400 | 403 | 405 | 409 | 422 => Sent::Refused(reply.trouble()),
        _ => return Err(reply.trouble()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::xml::parse;

    /// How iCloud, Google, Nextcloud and Radicale answer, shortened.
    #[test]
    fn answers_of_servers_are_understood() {
        let text = r#"<?xml version='1.0' encoding='UTF-8'?><multistatus xmlns='DAV:'>
            <response><href>/123/calendars/</href><propstat><prop><resourcetype><collection/></resourcetype></prop><status>HTTP/1.1 200 OK</status></propstat></response>
            <response><href>/123/calendars/a%40b/one.ics</href><propstat><prop><getetag>"C=1"</getetag></prop><status>HTTP/1.1 200 OK</status></propstat></response>
            <response><href>/123/calendars/gone.ics</href><status>HTTP/1.1 404 Not Found</status></response>
            <sync-token>https://example.org/7</sync-token></multistatus>"#;
        let (found, token) = read(parse(text).unwrap()).unwrap();
        let url = Url::parse("https://p01-caldav.icloud.com/123/calendars/").unwrap();
        assert_eq!(marks(&url, &found), [("/123/calendars/a%40b/one.ics".to_owned(), "\"C=1\"".to_owned())]);
        assert_eq!((found[2].status, token.as_deref()), (404, Some("https://example.org/7")));
        assert!(read(parse("<html/>").unwrap()).is_err());
    }

    #[test]
    fn colors_have_six_digits() {
        assert_eq!(color(Some("#FF2968FF".into())), "#ff2968");
        assert_eq!(color(Some("#0082c9".into())), "#0082c9");
        assert_eq!(color(Some("red\"".into())), "");
    }
}
