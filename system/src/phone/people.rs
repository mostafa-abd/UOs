//! The contacts of a phone. They come as vCards, over Wi-Fi or over Bluetooth, and stay in memory.

use crate::mail::letter::clean;
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub name: String,
    pub numbers: Vec<String>,
    /// For the list of calls: when it was, and in which direction.
    pub time: Option<String>,
    pub way: Option<&'static str>,
}

impl Person {
    pub fn view(&self) -> Value {
        json!({ "name": self.name, "numbers": self.numbers })
    }
}

/// Digits and a plus. Other signs in a number are only there for the eye.
pub fn plain_number(number: &str) -> String {
    number.chars().filter(|letter| letter.is_ascii_digit() || matches!(letter, '+' | '*' | '#')).take(40).collect()
}

/// The same person can be written as 0171 234567, 0049171234567 and +49171234567.
pub fn is_same_number(one: &str, two: &str) -> bool {
    let (one, two) = (plain_number(one), plain_number(two));
    let end = |number: &str| number[number.len().saturating_sub(9)..].to_owned();
    if one.len() < 7 || two.len() < 7 { !one.is_empty() && one == two } else { end(&one) == end(&two) }
}

pub fn name_of<'a>(people: &'a [Person], number: &str) -> Option<&'a str> {
    people.iter().find(|person| person.numbers.iter().any(|other| is_same_number(other, number))).map(|person| person.name.as_str()).filter(|name| !name.is_empty())
}

/// "=D9=85" becomes one letter again.
fn unquote(text: &str) -> String {
    let (mut bytes, mut rest) = (Vec::new(), text.as_bytes());
    while let [first, after @ ..] = rest {
        let value = after.get(..2).filter(|_| *first == b'=').and_then(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok());
        bytes.push(value.unwrap_or(*first));
        rest = if value.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn unescape(text: &str) -> String {
    let mut plain = String::new();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('n' | 'N') => plain.push(' '),
                Some(other) => plain.push(other),
                None => {}
            },
            _ => plain.push(letter),
        }
    }
    plain
}

/// Reads any number of vCards of the versions 2.1, 3.0 and 4.0.
pub fn read(text: &str) -> Vec<Person> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        match lines.last_mut() {
            // A long line goes on in the next one, after a space or after "=".
            Some(last) if line.starts_with([' ', '\t']) => last.push_str(&line[1..]),
            Some(last) if last.ends_with('=') && last.to_ascii_uppercase().contains("QUOTED-PRINTABLE") => {
                last.pop();
                last.push_str(line);
            }
            _ => lines.push(line.to_owned()),
        }
    }
    let (mut people, mut person, mut parts) = (Vec::new(), Person::default(), String::new());
    for line in lines {
        let Some((head, value)) = line.split_once(':') else { continue };
        let head = head.to_ascii_uppercase();
        let mut details = head.split(';');
        let key = details.next().unwrap_or_default().rsplit('.').next().unwrap_or_default().to_owned();
        let value = if details.any(|detail| detail.contains("QUOTED-PRINTABLE")) { unquote(value) } else { value.to_owned() };
        match key.as_str() {
            "BEGIN" => (person, parts) = (Person::default(), String::new()),
            "FN" => person.name = clean(&unescape(&value), 120),
            // Family name, first name, more names, title.
            "N" => {
                let names: Vec<&str> = value.split(';').collect();
                let order = [3, 1, 2, 0].map(|at| names.get(at).copied().unwrap_or_default());
                parts = clean(&unescape(&order.join(" ")), 120);
            }
            "TEL" => {
                let number = value.trim_start_matches("tel:");
                if person.numbers.len() < 20 && !plain_number(number).is_empty() {
                    person.numbers.push(clean(number, 40));
                }
            }
            "X-IRMC-CALL-DATETIME" => {
                person.time = Some(clean(&value, 20));
                person.way = ["MISSED", "RECEIVED", "DIALED"].iter().zip(["missed", "in", "out"]).find(|(name, _)| head.contains(**name)).map(|(_, way)| way);
            }
            "END" => {
                let mut done = std::mem::take(&mut person);
                if done.name.is_empty() {
                    done.name = std::mem::take(&mut parts);
                }
                if !done.numbers.is_empty() || done.time.is_some() {
                    people.push(done);
                }
            }
            _ => {}
        }
        if people.len() >= 10_000 {
            break;
        }
    }
    people
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contacts_of_all_versions_are_read() {
        let text = "BEGIN:VCARD\r\nVERSION:2.1\r\nN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:=D8=B9=D9=84=D9=8A;=\r\n;;;\r\nTEL;CELL:0171 234567\r\nPHOTO;ENCODING=BASE64;JPEG:/9j/4AAQ\r\n SkZJRg\r\n\r\nEND:VCARD\r\n\
                    BEGIN:VCARD\nVERSION:3.0\nN:Diaz;Ana;;Dr.;\nFN:Dr. Ana Diaz\\, Berlin\nitem1.TEL;TYPE=CELL:+49 30 1234567\nTEL:tel:+4917\n 1999\nEND:VCARD\n\
                    BEGIN:VCARD\nFN:Nobody\nEND:VCARD\n";
        let people = read(text);
        assert_eq!(people.len(), 2);
        assert_eq!((people[0].name.as_str(), people[0].numbers.as_slice()), ("علي", ["0171 234567".to_owned()].as_slice()));
        assert_eq!(people[1].name, "Dr. Ana Diaz, Berlin");
        assert_eq!(people[1].numbers, ["+49 30 1234567", "+49171999"]);
        assert_eq!(name_of(&people, "0049171234567"), Some("علي"));
        assert_eq!(name_of(&people, "110"), None);
    }

    #[test]
    fn calls_have_a_time_and_a_direction() {
        let text = "BEGIN:VCARD\nVERSION:2.1\nN:;Ana\nTEL:123\nX-IRMC-CALL-DATETIME;MISSED:20261224T101500\nEND:VCARD\n";
        let calls = read(text);
        assert_eq!((calls[0].name.as_str(), calls[0].time.as_deref(), calls[0].way), ("Ana", Some("20261224T101500"), Some("missed")));
    }

    #[test]
    fn numbers_are_compared_by_their_end() {
        assert!(is_same_number("+49 171 234567", "0171/234567"));
        assert!(!is_same_number("0171234567", "0171234568"));
        assert!(is_same_number("110", "110") && !is_same_number("110", "+49110") && !is_same_number("", ""));
    }
}
