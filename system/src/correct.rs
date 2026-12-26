//! Puts a wrong word right when it ends, for replace.rs. Only a word that is one small step away
//! from a frequent one is changed. The lists in shell/words know which of these must stay, see
//! scripts/words.py. The same rules are in shell/src/data/correction.js.

use crate::run::Answer;
use std::collections::HashSet;

const FOLDER: &str = "/usr/share/universal-os/words";
const LANGUAGES: [&str; 2] = ["ar", "en"];
const SHORTEST_SLIP: usize = 5;
/// People write these twice to stretch a word: "كبيير".
const STRETCHED: &str = "اويى";
const SIGNS: &str = ".,!?;:…)]}»\"”'’،؛؟";
const OPENING: &str = "([{«\"'“‘";

/// A word in the text of the file: where it begins and how long it is.
type Place = (u32, u16);

struct List {
    text: String,
    /// Sorted, each with its rank: 0 is the most frequent one.
    words: Vec<(Place, u32)>,
    /// So many of the first words are frequent enough for missed keys.
    slips: u32,
    /// Sorted by what `fold` makes of them.
    folds: Vec<Place>,
    leave: Vec<Place>,
    pairs: Vec<(Place, Place)>,
    keys: [&'static str; 3],
}

#[derive(Default)]
pub struct Words {
    arabic: Option<List>,
    english: Option<List>,
    learned: HashSet<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    pub word: String,
    /// What goes away before the cursor, and what comes instead.
    pub gone: String,
    pub text: String,
}

pub fn file(language: &str) -> Answer<String> {
    if !LANGUAGES.contains(&language) {
        return Err("Unknown request".into());
    }
    std::fs::read_to_string(format!("{FOLDER}/{language}.txt")).map_err(|_| "The dictionary of this language is missing".into())
}

/// Words that people write often and that the dictionaries of Debian lack, see spelling.rs.
pub fn more(language: &str) -> Answer<String> {
    if !LANGUAGES.contains(&language) {
        return Err("Unknown request".into());
    }
    std::fs::read_to_string(format!("{FOLDER}/{language}-more.txt")).map_err(|_| "The dictionary of this language is missing".into())
}

/// What is the same for people in a hurry: every alef, and ه with ة, ى with ي at the end.
fn fold(word: &str) -> impl Iterator<Item = char> + '_ {
    let mut letters = word.chars().peekable();
    std::iter::from_fn(move || {
        let letter = letters.next()?;
        Some(match (letter, letters.peek()) {
            ('أ' | 'إ' | 'آ', _) => 'ا',
            ('ى', None) => 'ي',
            ('ة', None) => 'ه',
            _ => letter,
        })
    })
}

/// The keys beside one, also in the rows above and below, which begin further right.
fn keys_beside(rows: &[&str; 3], key: char) -> Vec<char> {
    let mut places = Vec::new();
    for (row, keys) in rows.iter().enumerate() {
        places.extend(keys.chars().enumerate().map(|(at, key)| (key, row as f32, at as f32 + row as f32 * 0.4)));
    }
    let Some(&(_, row, x)) = places.iter().find(|(other, ..)| *other == key) else { return Vec::new() };
    let is_beside = |(other, row2, x2): &&(char, f32, f32)| {
        let (rows, x) = ((row - row2).abs(), (x - x2).abs());
        *other != key && ((rows == 0.0 && x < 1.5) || (rows == 1.0 && x < 0.7))
    };
    places.iter().filter(is_beside).map(|(other, ..)| *other).collect()
}

impl List {
    fn read(text: String, language: &str) -> Self {
        let keys = if language == "ar" { ["ذضصثقفغعهخحجد", "شسيبلاتنمكط", "ئءؤرىةوزظ"] } else { ["qwertyuiop", "asdfghjkl", "zxcvbnm"] };
        let place = |word: &str| ((word.as_ptr() as usize - text.as_ptr() as usize) as u32, word.len() as u16);
        let mut lines = text.split('\n');
        let (mut words, mut folds, mut slips) = (Vec::new(), Vec::new(), 0);
        for word in lines.next().unwrap_or_default().split(' ') {
            if word == "|" {
                slips = words.len() as u32;
                continue;
            }
            let name = word.trim_start_matches('~');
            if name.len() == word.len() && language == "ar" {
                folds.push(place(name));
            }
            words.push((place(name), words.len() as u32));
        }
        let mut leave: Vec<Place> = lines.next().unwrap_or_default().split(' ').map(place).collect();
        let pairs = lines.next().unwrap_or_default().split('\t').filter_map(|pair| pair.split_once('=')).map(|(from, to)| (place(from), place(to))).collect();
        let at = |(start, length): Place| &text[start as usize..start as usize + length as usize];
        words.sort_unstable_by(|(one, _), (other, _)| at(*one).cmp(at(*other)));
        folds.sort_unstable_by(|one, other| fold(at(*one)).cmp(fold(at(*other))));
        leave.sort_unstable_by(|one, other| at(*one).cmp(at(*other)));
        List { words, slips, folds, leave, pairs, keys, text }
    }

    fn at(&self, (start, length): Place) -> &str {
        &self.text[start as usize..start as usize + length as usize]
    }

    fn rank(&self, word: &str) -> Option<u32> {
        self.words.binary_search_by(|(place, _)| self.at(*place).cmp(word)).ok().map(|at| self.words[at].1)
    }

    fn pair(&self, word: &str) -> Option<&str> {
        self.pairs.iter().find(|(from, _)| self.at(*from) == word).map(|(_, to)| self.at(*to))
    }

    /// The most frequent word that fingers can have missed like this.
    fn after_slip(&self, word: &str) -> Option<String> {
        let mut letters: Vec<char> = word.chars().collect();
        if letters.len() < SHORTEST_SLIP {
            return None;
        }
        let (mut best, mut first) = (None, self.slips);
        let mut look = |letters: &[char]| {
            let other: String = letters.iter().collect();
            if let Some(rank) = self.rank(&other).filter(|rank| *rank < first && letters.len() >= SHORTEST_SLIP) {
                (best, first) = (Some(other), rank);
            }
        };
        for at in 0..letters.len() {
            let (letter, next) = (letters[at], letters.get(at + 1).copied());
            if next == Some(letter) && at + 2 < letters.len() && !STRETCHED.contains(letter) {
                look(&[&letters[..at], &letters[at + 1..]].concat());
            }
            if at == 0 {
                continue;
            }
            if next.is_some_and(|next| next != letter) {
                letters.swap(at, at + 1);
                look(&letters);
                letters.swap(at, at + 1);
            }
            for key in keys_beside(&self.keys, letter) {
                letters[at] = key;
                look(&letters);
            }
            letters[at] = letter;
        }
        best
    }

    fn right(&self, word: &str) -> Option<String> {
        if let Some(right) = self.pair(word) {
            return Some(right.to_owned());
        }
        if self.leave.binary_search_by(|place| self.at(*place).cmp(word)).is_ok() || self.rank(word).is_some() {
            return None;
        }
        let near = self.folds.binary_search_by(|place| fold(self.at(*place)).cmp(fold(word)));
        near.map(|at| self.at(self.folds[at]).to_owned()).ok().or_else(|| self.after_slip(word))
    }
}

fn is_arabic(letter: char) -> bool {
    matches!(letter, 'ء'..='غ' | 'ف'..='ي')
}

/// Where a word ended just now. The signs after it come later. `ends` are the signs that end it
/// at once, and a space always does.
fn end_of_word(text: &str, ends: &str) -> Option<usize> {
    let last = text.chars().next_back().filter(|letter| letter.is_whitespace() || ends.contains(*letter))?;
    Some(text[..text.len() - last.len_utf8()].trim_end_matches(|letter| SIGNS.contains(letter)).len())
}

/// A word stands alone: not in an address, a file name, a number or code.
fn stands_alone(before: &str) -> bool {
    before.chars().next_back().is_none_or(|letter| letter.is_whitespace() || OPENING.contains(letter))
}

fn starts_sentence(before: &str) -> bool {
    let before = before.trim_end_matches(['"', '\'', '“', '‘', '(']);
    let rest = before.trim_end();
    rest.is_empty() || rest.ends_with(['.', '!', '?', '…']) || before[rest.len()..].contains('\n')
}

impl Words {
    /// Reads and drops lists, so that only those that are used are in the memory.
    pub fn change(&mut self, languages: &[&str], learned: HashSet<String>) -> Answer<()> {
        for (language, list) in [("ar", &mut self.arabic), ("en", &mut self.english)] {
            if !languages.contains(&language) {
                *list = None;
            } else if list.is_none() {
                *list = Some(List::read(file(language)?, language));
            }
        }
        self.learned = learned;
        Ok(())
    }

    pub fn learn(&mut self, word: &str) {
        self.learned.insert(word.to_owned());
    }

    fn list_of(&self, word: &str) -> Option<&List> {
        if word.starts_with(is_arabic) { self.arabic.as_ref() } else { self.english.as_ref() }
    }

    /// What a word should be when the mistake is clear. A capital letter makes it a name.
    pub fn right(&self, word: &str) -> Option<String> {
        self.list_of(word)?.right(word).filter(|right| right != word)
    }

    /// How frequent a word is: 0 is the most frequent one.
    pub fn rank(&self, word: &str) -> Option<u32> {
        self.list_of(word)?.rank(word)
    }

    /// `before` is the text up to the cursor.
    pub fn fix(&self, before: &str) -> Option<Fix> {
        // Longer than any word with its signs.
        let start = before.char_indices().nth_back(119).map_or(0, |(at, _)| at);
        self.fix_arabic(&before[start..]).or_else(|| self.fix_english(&before[start..]))
    }

    fn fix_arabic(&self, text: &str) -> Option<Fix> {
        let list = self.arabic.as_ref()?;
        let end = end_of_word(text, ".,!?:…،؛؟")?;
        let at = text[..end].trim_end_matches(is_arabic).len();
        let (word, signs) = (&text[at..end], &text[end..]);
        if word.is_empty() || !stands_alone(&text[..at]) {
            return None;
        }
        if let Some(before) = text[..at].strip_suffix(' ') {
            let first = before.trim_end_matches(is_arabic).len();
            let both = &text[first..end];
            if first < before.len() && stands_alone(&text[..first]) && !self.learned.contains(both) {
                if let Some(right) = list.pair(both) {
                    return Some(Fix { word: both.into(), gone: text[first..].into(), text: format!("{right}{signs}") });
                }
            }
        }
        if self.learned.contains(word) {
            return None;
        }
        list.right(word).map(|right| Fix { word: word.into(), gone: text[at..].into(), text: format!("{right}{signs}") })
    }

    fn fix_english(&self, text: &str) -> Option<Fix> {
        let list = self.english.as_ref()?;
        // A dot alone does not end an English word, because "teh.com" has one too.
        let end = end_of_word(text, ",!?")?;
        let is_quote = |letter: char| letter == '\'' || letter == '’';
        let start = text[..end].trim_end_matches(|letter: char| letter.is_ascii_alphabetic() || is_quote(letter)).len();
        let at = end - text[start..end].trim_start_matches(is_quote).len();
        let plain = text[at..end].replace('’', "'");
        if plain.is_empty() || plain.matches('\'').count() > 1 || !stands_alone(&text[..start]) {
            return None;
        }
        // Names have a capital letter, and so has the first word of a sentence. "USA" and "iPhone" stay.
        let small = plain.to_ascii_lowercase();
        let is_capital = plain.as_bytes()[0] != small.as_bytes()[0];
        if plain[1..] != small[1..] || (is_capital && !starts_sentence(&text[..at])) || self.learned.contains(&small) {
            return None;
        }
        let mut right = list.right(&small).filter(|right| *right != small)?;
        if is_capital {
            right[..1].make_ascii_uppercase();
        }
        Some(Fix { word: small, gone: text[at..].into(), text: format!("{right}{}", &text[end..]) })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn words() -> Words {
        let list = |text: &str, language| Some(List::read(text.to_owned(), language));
        Words {
            arabic: list(include_str!("../../shell/words/ar.txt"), "ar"),
            english: list(include_str!("../../shell/words/en.txt"), "en"),
            learned: HashSet::new(),
        }
    }

    /// Writes a text letter by letter, as a person does.
    fn write(words: &Words, text: &str) -> String {
        let mut page = String::new();
        for letter in text.chars() {
            page.push(letter);
            if let Some(fix) = words.fix(&page) {
                page = page.strip_suffix(&fix.gone).unwrap().to_owned() + &fix.text;
            }
        }
        page
    }

    /// The lists are the ones of tests/correction.test.js.
    #[test]
    fn mistakes_are_put_right() {
        let words = words();
        for mistakes in [include_str!("../../tests/words/ar-mistakes.txt"), include_str!("../../tests/words/en-mistakes.txt")] {
            let all: Vec<_> = mistakes.lines().filter_map(|line| line.split_once('=')).collect();
            let missed: Vec<_> = all.iter().filter(|(wrong, right)| write(&words, &format!("{wrong} ")) != format!("{right} ")).collect();
            assert!(missed.len() * 10 <= all.len(), "{missed:?}");
        }
        assert_eq!(write(&words, "«انا، "), "«أنا، ");
        assert_eq!(write(&words, "Well. Dont go"), "Well. Don't go");
    }

    #[test]
    fn right_words_stay() {
        let words = words();
        for text in [include_str!("../../tests/words/ar-right.txt"), include_str!("../../tests/words/en-right.txt")] {
            for line in text.lines() {
                assert_eq!(write(&words, &format!("{line}\n")), format!("{line}\n"));
            }
        }
    }

    #[test]
    fn a_word_that_was_taught_stays() {
        let mut words = words();
        words.learn("انا");
        words.learn("teh");
        words.learn("ان شاء");
        assert_eq!(write(&words, "انا teh الى ان شاء "), "انا teh إلى ان شاء ");
    }

    #[test]
    fn only_known_languages_are_read() {
        assert!(file("../version").is_err() && file("fr").is_err());
    }
}
