//! Replaces short words while typing in other apps, such as "omw" with "on my way". The bridge is an
//! input method for that: the app says what stands around its cursor, and takes text in return. The
//! keys themselves stay with the app, and nothing that is typed is kept or written down anywhere.
//! It runs only while the user wants it. Fields for passwords, addresses and terminals are left
//! alone, and apps that do not tell their text are not changed.

use crate::run::Answer;
use crate::wayland::Arg::{New, Number, Text};
use crate::wayland::{number, read_text, Wayland, REGISTRY};
use serde_json::Value;
use std::net::Shutdown;
use std::sync::{Arc, Mutex};

const MOST: usize = 200;
const LONGEST_WORD: usize = 40;
const LONGEST_TEXT: usize = 500;
/// So many letters may have come since the app told its text the last time.
const FAST: usize = 3;

#[derive(Clone, Debug, PartialEq)]
struct Rule {
    from: String,
    to: String,
}

fn read_rules(value: &Value) -> Answer<Vec<Rule>> {
    let list = value.as_array().filter(|list| list.len() <= MOST).ok_or("Unknown request")?;
    let rule = |value: &Value| {
        let text = |key: &str| value[key].as_str().map(str::to_owned);
        let (from, to) = (text("from")?, text("to")?);
        let is_word = !from.is_empty() && from.chars().count() <= LONGEST_WORD && !from.contains(char::is_whitespace);
        let is_text = !to.is_empty() && to.chars().count() <= LONGEST_TEXT && !to.contains(|letter: char| letter.is_control());
        (is_word && is_text).then_some(Rule { from, to })
    };
    list.iter().map(rule).collect::<Option<_>>().ok_or_else(|| "Unknown request".into())
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn with_capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

/// What to do after the text before the cursor went from `old` to `now`: how many bytes go away, and
/// what comes instead. Nothing when the cursor only moved. The same rules are in
/// shell/src/data/replacements.js.
fn replacement(old: &str, now: &str, rules: &[Rule]) -> Option<(usize, String)> {
    let end = now.chars().next_back().filter(|letter| !is_word(*letter))?;
    let typed = (1..=FAST).filter_map(|count| now.char_indices().nth_back(count - 1)).any(|(at, _)| {
        // A long text is told in part, and the part moves along with the cursor.
        let before = &now[..at];
        before == old || (old.len() > 200 && before.len() > 200 && old.ends_with(tail(before)))
    });
    if !typed {
        return None;
    }
    let rest = &now[..now.len() - end.len_utf8()];
    rules.iter().find_map(|Rule { from, to }| {
        let place = rest.len().checked_sub(from.len()).filter(|place| rest.is_char_boundary(*place))?;
        let word = &rest[place..];
        let has_capital = word != from && word == with_capital(from);
        let stands_alone = !from.starts_with(is_word) || !rest[..place].ends_with(is_word);
        if !(word == from || has_capital) || !stands_alone {
            return None;
        }
        let text = if has_capital { with_capital(to) } else { to.clone() };
        Some((from.len() + end.len_utf8(), format!("{text}{end}")))
    })
}

fn tail(text: &str) -> &str {
    text.char_indices().nth_back(60).map_or(text, |(at, _)| &text[at..])
}

/// Passwords, PINs, addresses of pages, commands, and what the app calls hidden or private.
fn is_private(hint: u32, purpose: u32) -> bool {
    hint & 0xc0 != 0 || matches!(purpose, 5 | 8 | 9 | 13)
}

#[derive(Default)]
struct Field {
    seat: u32,
    manager: u32,
    method: u32,
    /// How often the app has said that all is told. The answer names it.
    count: u32,
    active: bool,
    private: bool,
    /// The text before the cursor, or nothing when the app did not tell it yet.
    before: Option<String>,
    next: Option<String>,
}

struct Typist {
    wayland: Wayland,
    rules: Mutex<Vec<Rule>>,
}

static NOW: Mutex<Option<Arc<Typist>>> = Mutex::new(None);

/// An empty list stops it.
pub fn set(rules: &Value) -> Answer<Value> {
    let rules = read_rules(rules)?;
    let mut now = NOW.lock().unwrap();
    if rules.is_empty() {
        if let Some(typist) = now.take() {
            let _ = typist.wayland.socket().and_then(|socket| socket.shutdown(Shutdown::Both));
        }
        return Ok(Value::Null);
    }
    if let Some(typist) = &*now {
        *typist.rules.lock().unwrap() = rules;
        return Ok(Value::Null);
    }
    let wayland = Wayland::connect().map_err(|_| "Text cannot be replaced in other apps here")?;
    let typist = Arc::new(Typist { wayland, rules: Mutex::new(rules) });
    *now = Some(Arc::clone(&typist));
    std::thread::spawn(move || {
        let mut field = Field::default();
        typist.wayland.listen(|object, opcode, args| typist.hear(&mut field, object, opcode, args));
    });
    Ok(Value::Null)
}

impl Typist {
    fn hear(&self, field: &mut Field, object: u32, opcode: u16, args: &[u8]) {
        if (object, opcode) == (REGISTRY, 0) {
            let (name, interface) = (number(args, 0), read_text(args, 4));
            match interface.as_str() {
                "wl_seat" if field.seat == 0 => field.seat = self.wayland.bind(name, &interface, 1),
                "zwp_input_method_manager_v2" => field.manager = self.wayland.bind(name, &interface, 1),
                _ => {}
            }
            if field.method == 0 && field.seat != 0 && field.manager != 0 {
                field.method = self.wayland.send(field.manager, 0, &[Number(field.seat), New]);
            }
            return;
        }
        if field.method == 0 || object != field.method {
            return;
        }
        match opcode {
            0 => (field.active, field.private, field.before, field.next) = (true, false, None, None),
            1 => field.active = false,
            2 => {
                let text = read_text(args, 0);
                let at = 4 + (number(args, 0) as usize).next_multiple_of(4);
                let (cursor, anchor) = (number(args, at) as usize, number(args, at + 4) as usize);
                // Something is selected, or the numbers do not fit.
                field.next = text.get(..cursor).filter(|_| cursor == anchor).map(str::to_owned);
            }
            4 => field.private = is_private(number(args, 0), number(args, 4)),
            5 => self.look(field),
            6 => eprintln!("Text is not replaced in other apps: another input method runs"),
            _ => {}
        }
    }

    fn look(&self, field: &mut Field) {
        field.count += 1;
        let (old, now) = (field.before.take(), field.next.take());
        field.before = now.or(old.clone());
        if !field.active || field.private {
            return;
        }
        let (Some(old), Some(now)) = (old, &field.before) else { return };
        let Some((bytes, text)) = replacement(&old, now, &self.rules.lock().unwrap()) else { return };
        self.wayland.send(field.method, 2, &[Number(bytes as u32), Number(0)]);
        self.wayland.send(field.method, 0, &[Text(&text)]);
        self.wayland.send(field.method, 3, &[Number(field.count)]);
        // What the app tells next is our own text.
        field.before = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rules() -> Vec<Rule> {
        read_rules(&json!([{ "from": "omw", "to": "on my way" }, { "from": "(c)", "to": "©" }, { "from": "عل", "to": "على" }])).unwrap()
    }

    #[test]
    fn a_word_is_replaced_when_it_is_finished() {
        let rules = rules();
        let change = |old: &str, now: &str| replacement(old, now, &rules);
        assert_eq!(change("I am omw", "I am omw "), Some((4, "on my way ".into())));
        assert_eq!(change("Omw", "Omw,"), Some((4, "On my way,".into())));
        assert_eq!(change("a(c", "a(c) "), Some((4, "© ".into())));
        assert_eq!(change("عل", "عل "), Some(("عل ".len(), "على ".into())));
        assert_eq!(change("I am om", "I am omw"), None);
        assert_eq!(change("tomomw", "tomomw "), None);
        assert_eq!(change("I am omw", "I am omwx "), None);
    }

    #[test]
    fn a_cursor_that_moves_changes_nothing() {
        let rules = rules();
        assert_eq!(replacement("I am omw and more", "I am omw ", &rules), None);
        assert_eq!(replacement("", "I am omw ", &rules), None);
        let long = "word ".repeat(80);
        let (old, now) = (format!("{long}omw"), format!("{}omw ", &long[1..]));
        assert_eq!(replacement(&old, &now, &rules), Some((4, "on my way ".into())));
    }

    #[test]
    fn private_fields_and_odd_rules_are_left_alone() {
        assert!(is_private(0x80, 0) && is_private(0x40, 0) && is_private(0, 8) && is_private(0, 13));
        assert!(!is_private(0x202, 0));
        for odd in [json!([{ "from": "a b", "to": "c" }]), json!([{ "from": "", "to": "c" }]), json!([{ "from": "a", "to": "b\nc" }]), json!("a")] {
            assert!(read_rules(&odd).is_err(), "{odd}");
        }
    }
}
