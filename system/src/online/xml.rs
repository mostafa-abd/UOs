//! Reads the XML that calendar and address servers send. Only elements and their text, with a limit
//! for everything. What a document says about itself (DOCTYPE) is refused, because honest servers
//! send none and it can grow without end.

use crate::run::Answer;

const DEEPEST: usize = 40;
const MOST: usize = 400_000;

/// The vocabularies that matter here. Everybody writes them with other short names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Space {
    Dav,
    Calendar,
    Contacts,
    Server,
    Apple,
    Other,
}

fn space(name: &str) -> Space {
    match name {
        "DAV:" => Space::Dav,
        "urn:ietf:params:xml:ns:caldav" => Space::Calendar,
        "urn:ietf:params:xml:ns:carddav" => Space::Contacts,
        "http://calendarserver.org/ns/" => Space::Server,
        "http://apple.com/ns/ical/" => Space::Apple,
        _ => Space::Other,
    }
}

#[derive(Debug)]
pub struct Node {
    pub space: Space,
    pub name: String,
    /// The text directly in it, without the spaces around.
    pub text: String,
    /// Only the attribute "name", which says what a calendar can hold.
    pub label: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn is(&self, space: Space, name: &str) -> bool {
        self.space == space && self.name == name
    }

    pub fn all<'a>(&'a self, space: Space, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |node| node.is(space, name))
    }

    pub fn get(&self, space: Space, name: &str) -> Option<&Node> {
        self.children.iter().find(|node| node.is(space, name))
    }
}

/// Text for a document of ours.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(12).position(|letter| letter == b';');
        let word = end.map(|end| &rest[1..end]);
        let letter = match word {
            Some("lt") => Some('<'),
            Some("gt") => Some('>'),
            Some("amp") => Some('&'),
            Some("quot") => Some('"'),
            Some("apos") => Some('\''),
            Some(word) => word.strip_prefix('#').and_then(|number| match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok(),
                None => number.parse().ok(),
            }).and_then(char::from_u32),
            None => None,
        };
        match (letter, end) {
            (Some(letter), Some(end)) => {
                out.push(letter);
                rest = &rest[end + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The name of a tag and its attributes.
fn tag(inside: &str) -> (&str, Vec<(&str, String)>) {
    let inside = inside.trim();
    let end = inside.find(|letter: char| letter.is_whitespace()).unwrap_or(inside.len());
    let (name, mut rest) = inside.split_at(end);
    let mut found = Vec::new();
    while let Some((key, after)) = rest.split_once('=') {
        let after = after.trim_start();
        let Some(mark) = after.chars().next().filter(|mark| ['"', '\''].contains(mark)) else { break };
        let Some((value, next)) = after[1..].split_once(mark) else { break };
        found.push((key.trim(), plain(value)));
        rest = next;
    }
    (name, found)
}

/// Where a tag ends. A ">" can stand in quotes.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    text.bytes().position(|letter| {
        match quote {
            Some(mark) if mark == letter => quote = None,
            None if letter == b'"' || letter == b'\'' => quote = Some(letter),
            None if letter == b'>' => return true,
            _ => {}
        }
        false
    })
}

pub fn parse(text: &str) -> Answer<Node> {
    let bad = || "The server sent something that was not understood".to_owned();
    let node = |space, name: &str| Node { space, name: name.to_owned(), text: String::new(), label: String::new(), children: Vec::new() };
    let mut open = vec![node(Space::Other, "")];
    // The short names, and how deep the element is that brought them.
    let mut names: Vec<(usize, String, Space)> = Vec::new();
    let mut count = 0;
    let mut rest = text.trim_start_matches('\u{feff}');
    while let Some(at) = rest.find('<') {
        if at > 0 {
            open.last_mut().ok_or_else(bad)?.text.push_str(&plain(&rest[..at]));
        }
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix("<![CDATA[") {
            let (inside, after) = after.split_once("]]>").ok_or_else(bad)?;
            open.last_mut().ok_or_else(bad)?.text.push_str(inside);
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.split_once("-->").ok_or_else(bad)?.1;
            continue;
        }
        if let Some(after) = rest.strip_prefix("<?") {
            rest = after.split_once("?>").ok_or_else(bad)?.1;
            continue;
        }
        if rest.starts_with("<!") {
            return Err(bad());
        }
        let end = tag_end(rest).ok_or_else(bad)?;
        let inside = &rest[1..end];
        rest = &rest[end + 1..];
        if inside.starts_with('/') {
            let mut done = open.pop().ok_or_else(bad)?;
            done.text = done.text.trim().to_owned();
            names.retain(|(depth, ..)| *depth <= open.len());
            open.last_mut().ok_or_else(bad)?.children.push(done);
            continue;
        }
        count += 1;
        if open.len() > DEEPEST || count > MOST {
            return Err(bad());
        }
        let is_empty = inside.ends_with('/');
        let (name, details) = tag(inside.trim_end_matches('/'));
        let depth = open.len() + 1;
        for (key, value) in &details {
            if let Some(short) = key.strip_prefix("xmlns") {
                names.push((depth, short.trim_start_matches(':').to_owned(), space(value)));
            }
        }
        let (short, own) = name.split_once(':').unwrap_or(("", name));
        let place = names.iter().rev().find(|(_, known, _)| known == short).map_or(Space::Other, |(.., space)| *space);
        let mut next = node(place, own);
        if let Some((_, label)) = details.into_iter().find(|(key, _)| *key == "name") {
            next.label = label;
        }
        if is_empty {
            names.retain(|(own, ..)| *own < depth);
            open.last_mut().ok_or_else(bad)?.children.push(next);
        } else {
            open.push(next);
        }
    }
    let mut top = open.pop().filter(|_| open.is_empty()).ok_or_else(bad)?;
    top.children.pop().ok_or_else(bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_belong_to_their_vocabularies() {
        let text = r#"<?xml version="1.0"?><!-- hi --><d:multistatus xmlns:d="DAV:" xmlns:x="urn:ietf:params:xml:ns:caldav">
            <d:response><d:href>/a%20b/&amp;c</d:href><x:calendar-data><![CDATA[BEGIN:VCALENDAR
A<b>]]></x:calendar-data><comp xmlns="urn:ietf:params:xml:ns:caldav" name="VEVENT"/><comp/></d:response></d:multistatus>"#;
        let top = parse(text).unwrap();
        assert!(top.is(Space::Dav, "multistatus"));
        let response = top.get(Space::Dav, "response").unwrap();
        assert_eq!(response.get(Space::Dav, "href").unwrap().text, "/a%20b/&c");
        assert_eq!(response.get(Space::Calendar, "calendar-data").unwrap().text, "BEGIN:VCALENDAR\nA<b>");
        assert_eq!(response.all(Space::Calendar, "comp").count(), 1, "a name without a vocabulary is another one");
        assert_eq!(response.get(Space::Calendar, "comp").unwrap().label, "VEVENT");
    }

    #[test]
    fn letters_can_be_written_as_numbers() {
        assert_eq!(plain("a &#228; &#xE4; &lt;&bad; & &"), "a ä ä <&bad; & &");
        assert_eq!(plain(&escape("<\"&>")), "<\"&>");
        assert_eq!(parse("<a b='>' c=\"x\">t</a>").unwrap().text, "t");
    }

    #[test]
    fn a_strange_document_is_refused() {
        let deep = "<a>".repeat(1000);
        for text in ["", "text", "<a>", "</a>", "<a", "<a></a></a>", "<!DOCTYPE a [<!ENTITY b \"c\">]><a>&b;</a>", deep.as_str()] {
            assert!(parse(text).is_err(), "{text:.40}");
        }
    }
}
