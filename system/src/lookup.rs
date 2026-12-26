//! What a word means, without the internet: WordNet for English, an English-Arabic list of words,
//! and Arabic words that mean the same. All three are packages of Debian.
//!
//! The first two are files of dictd: a list of words with places in letters, and a text that is
//! packed in pieces, so that one entry does not need all of it.

use crate::run::Answer;
use miniz_oxide::inflate::decompress_to_vec_with_limit;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const FOLDER: &str = "/usr/share/dictd";
const SAME: &str = "/usr/share/mythes/th_ar_EG_v2.dat";
const LONGEST: usize = 60;
const MOST_MEANINGS: usize = 12;
const MOST_WORDS: usize = 16;

/// `{ word, parts: [{ kind, meanings: [{ text, examples }] }], same, arabic, english }`
pub fn look(text: &str) -> Answer<Value> {
    let word = text.trim();
    if word.is_empty() || word.chars().count() > LONGEST || word.chars().any(char::is_control) {
        return Err("Unknown request".into());
    }
    if word.chars().any(|letter| ('\u{621}'..='\u{64a}').contains(&letter)) {
        let word = plain(word);
        return Ok(json!({ "word": word, "parts": [], "same": same_in_arabic(&word), "arabic": [], "english": in_english(&word) }));
    }
    let mut answer = json!({ "word": word, "parts": [], "same": [], "arabic": [], "english": [] });
    let small = word.to_lowercase().replace('’', "'");
    // WordNet has only the words themselves, and the other list also has many of their forms.
    let first = |name: &str| forms(&small).into_iter().find_map(|form| Some(entries(name, &form)).filter(|found| !found.is_empty()).map(|found| (form, found)));
    if let Some((form, found)) = first("freedict-eng-ara") {
        answer["arabic"] = found.iter().flat_map(|entry| translations(entry)).collect::<Vec<_>>().into();
        if form != small {
            answer["word"] = form.into();
        }
    }
    if let Some((form, found)) = first("wn") {
        let (parts, same) = read_wordnet(&found.join("\n"), &form);
        answer["parts"] = parts;
        answer["same"] = same.into();
        answer["word"] = if form == small { word.into() } else { form.into() };
    }
    Ok(answer)
}

/// The word itself, and what it can be without its ending. A form that is no word finds nothing.
fn forms(word: &str) -> Vec<String> {
    let mut all = vec![word.to_owned()];
    let mut add = |end: &str, others: &[&str]| {
        let Some(stem) = word.strip_suffix(end).filter(|stem| stem.len() > 1 && stem.is_ascii()) else { return };
        all.extend(others.iter().map(|other| format!("{stem}{other}")));
        let twice = stem.as_bytes()[stem.len() - 1] == stem.as_bytes()[stem.len() - 2];
        if twice && ["ed", "ing", "er", "est"].contains(&end) {
            all.push(stem[..stem.len() - 1].to_owned());
        }
    };
    add("'s", &[""]);
    add("ies", &["y"]);
    add("es", &["", "e"]);
    add("s", &[""]);
    add("ied", &["y"]);
    add("ed", &["", "e"]);
    add("ing", &["", "e"]);
    add("er", &["", "e"]);
    add("est", &["", "e"]);
    all
}

/* ---------- The files of dictd ---------- */

/// Places are numbers with these as digits.
fn number(text: &str) -> Option<usize> {
    text.bytes().try_fold(0usize, |sum, digit| {
        let value = match digit {
            b'A'..=b'Z' => digit - b'A',
            b'a'..=b'z' => digit - b'a' + 26,
            b'0'..=b'9' => digit - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        sum.checked_mul(64)?.checked_add(usize::from(value))
    })
}

/// Where the entries of a word are: from, length. The order of the lines is not the one of their
/// letters, so all are looked at.
fn places(index: &str, word: &str) -> Vec<(usize, usize)> {
    let start = format!("{word}\t");
    let lines = index.match_indices(&start).filter(|(at, _)| *at == 0 || index.as_bytes()[at - 1] == b'\n');
    let read = |(at, _): (usize, &str)| {
        let mut parts = index[at + start.len()..].lines().next()?.split('\t').map(number);
        Some((parts.next()??, parts.next()??))
    };
    lines.filter_map(read).collect()
}

fn entries(name: &str, word: &str) -> Vec<String> {
    let folder = Path::new(FOLDER);
    let Ok(index) = fs::read_to_string(folder.join(format!("{name}.index"))) else { return Vec::new() };
    let places = places(&index, word);
    let read = |&(from, length): &(usize, usize)| read_part(&folder.join(format!("{name}.dict.dz")), from, length);
    places.iter().take(4).filter_map(read).collect()
}

/// A dictzip file is a gzip file that says in its head how long each of its pieces is.
struct Pieces {
    /// So many letters are in each one.
    size: usize,
    /// Where each one begins in the file, and at the end where the last one ends.
    starts: Vec<u64>,
}

fn read_head(file: &mut impl Read) -> Option<Pieces> {
    let mut head = [0; 12];
    file.read_exact(&mut head).ok()?;
    let short = |bytes: &[u8], at: usize| Some(usize::from(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?])));
    // It has more in its head, which begins with "RA" and the size of that.
    if head[..3] != [0x1f, 0x8b, 8] || head[3] & 4 == 0 {
        return None;
    }
    let mut extra = vec![0; short(&head, 10)?];
    file.read_exact(&mut extra).ok()?;
    if extra.get(..2)? != b"RA" {
        return None;
    }
    let (size, count) = (short(&extra, 6)?, short(&extra, 8)?);
    let mut at = 12 + extra.len() as u64;
    // The name and a note, each up to a zero.
    for bit in [8, 16] {
        if head[3] & bit != 0 {
            let mut letter = [1];
            while letter[0] != 0 {
                file.read_exact(&mut letter).ok()?;
                at += 1;
            }
        }
    }
    at += if head[3] & 2 != 0 { 2 } else { 0 };
    let mut starts = vec![at];
    for piece in 0..count {
        at += short(&extra, 10 + piece * 2)? as u64;
        starts.push(at);
    }
    (size > 0).then_some(Pieces { size, starts })
}

fn read_part(path: &Path, from: usize, length: usize) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let pieces = read_head(&mut std::io::BufReader::new(&file))?;
    let (first, last) = (from / pieces.size, from.checked_add(length.max(1) - 1)? / pieces.size);
    if length > 200_000 || last + 1 >= pieces.starts.len() {
        return None;
    }
    let mut text = Vec::new();
    for piece in first..=last {
        let mut packed = vec![0; (pieces.starts[piece + 1] - pieces.starts[piece]) as usize];
        file.seek(SeekFrom::Start(pieces.starts[piece])).ok()?;
        file.read_exact(&mut packed).ok()?;
        // Each piece ends in the middle of the stream, and this ends it.
        packed.extend([3, 0]);
        text.extend(decompress_to_vec_with_limit(&packed, pieces.size + 1024).ok()?);
    }
    let start = from - first * pieces.size;
    Some(String::from_utf8_lossy(text.get(start..start + length)?).into_owned())
}

/* ---------- WordNet ---------- */

const KINDS: [(&str, &str); 4] = [("n", "Noun"), ("v", "Verb"), ("adj", "Adjective"), ("adv", "Adverb")];

/// "adj 1: text" or "2: text" begins a meaning. All other lines belong to the one before.
fn begins(line: &str) -> Option<(Option<&'static str>, &str)> {
    let (head, text) = line.split_once(':')?;
    let mut parts = head.split(' ');
    let (first, second) = (parts.next()?, parts.next());
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|digit| digit.is_ascii_digit());
    let kind = KINDS.iter().find(|(short, _)| *short == first).map(|(_, name)| *name);
    let is_head = parts.next().is_none() && if kind.is_some() { second.is_none_or(is_number) } else { second.is_none() && is_number(first) };
    is_head.then(|| (kind, text.trim()))
}

/// The parts of speech with their meanings, and the words that mean the same.
fn read_wordnet(entry: &str, word: &str) -> (Value, Vec<String>) {
    let mut found: Vec<(&str, Vec<String>)> = Vec::new();
    for line in entry.lines().map(str::trim) {
        match begins(line) {
            Some((kind, text)) => {
                if let Some(kind) = kind {
                    found.push((kind, Vec::new()));
                }
                if let Some((_, meanings)) = found.last_mut() {
                    meanings.push(text.to_owned());
                }
            }
            None => {
                if let Some(text) = found.last_mut().and_then(|(_, meanings)| meanings.last_mut()) {
                    text.push(' ');
                    text.push_str(line);
                }
            }
        }
    }
    let (mut same, mut seen) = (Vec::new(), HashSet::from([word.to_lowercase()]));
    let mut parts = Vec::new();
    for (kind, meanings) in found {
        let mut list = Vec::new();
        for meaning in meanings.iter().take(MOST_MEANINGS) {
            let (text, more) = meaning.split_once('[').unwrap_or((meaning, ""));
            if let Some((words, _)) = more.strip_prefix("syn:").and_then(|words| words.split_once(']')) {
                let words = words.split(['{', '}']).skip(1).step_by(2);
                same.extend(words.filter(|other| seen.insert(other.to_lowercase())).map(str::to_owned));
            }
            // Examples are in quotes at the end. In the middle of a text quotes are a part of it.
            let (text, examples) = text.split_once("; \"").unwrap_or((text, ""));
            let examples: Vec<&str> = examples.split("\"; \"").map(|one| one.trim().trim_end_matches('"')).filter(|one| !one.is_empty()).take(2).collect();
            list.push(json!({ "text": text.trim(), "examples": examples }));
        }
        parts.push(json!({ "kind": kind, "meanings": list }));
    }
    same.truncate(MOST_WORDS);
    (parts.into(), same)
}

/* ---------- Arabic ---------- */

/// Without the signs for vowels and the line that makes a word longer.
fn plain(word: &str) -> String {
    word.chars().filter(|letter| !matches!(letter, '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{640}')).collect()
}

/// An entry is the word with how it is said, and then a line or a numbered list.
fn translations(entry: &str) -> Vec<String> {
    let lines = entry.lines().skip(1).map(|line| line.trim_start_matches(|letter: char| letter.is_ascii_digit() || letter == '.').trim());
    lines.filter(|line| !line.is_empty()).map(str::to_owned).collect()
}

/// The list knows only the other way, so all of it is read. English words that are short come first,
/// because the list also has all their forms.
fn in_english(word: &str) -> Vec<String> {
    let folder = Path::new(FOLDER);
    let Ok(index) = fs::read_to_string(folder.join("freedict-eng-ara.index")) else { return Vec::new() };
    let Some(text) = fs::read(folder.join("freedict-eng-ara.dict.dz")).ok().and_then(|packed| unpack(&packed)) else { return Vec::new() };
    let mut found = english_for(&index, &text, word);
    found.sort_by_key(|(is_exact, english)| (!is_exact, english.len()));
    found.into_iter().map(|(_, english)| english).take(MOST_WORDS / 2).collect()
}

fn unpack(packed: &[u8]) -> Option<Vec<u8>> {
    let pieces = read_head(&mut &packed[..])?;
    let start = usize::try_from(*pieces.starts.first()?).ok()?;
    decompress_to_vec_with_limit(packed.get(start..)?, 20_000_000).ok()
}

/// Whether each one is the word itself, or the word with "the".
fn english_for(index: &str, text: &[u8], word: &str) -> Vec<(bool, String)> {
    let word = word.strip_prefix("ال").filter(|rest| rest.chars().count() > 1).unwrap_or(word);
    let with_the = format!("ال{word}");
    let mut found = Vec::new();
    for line in index.lines().filter(|line| !line.starts_with("00")) {
        let mut parts = line.split('\t');
        let (Some(english), Some(from), Some(length)) = (parts.next(), parts.next().and_then(number), parts.next().and_then(number)) else { continue };
        let entry = from.checked_add(length).and_then(|end| text.get(from..end)).map(String::from_utf8_lossy).unwrap_or_default();
        for other in translations(&entry).iter().map(|other| plain(other)) {
            if other == word || other == with_the {
                found.push((other == with_the, english.to_owned()));
                break;
            }
        }
    }
    found
}

fn same_in_arabic(word: &str) -> Vec<String> {
    fs::read_to_string(SAME).map(|text| read_same(&text, word)).unwrap_or_default()
}

/// Each word has a line "word|count", and then so many lines "(kind)|word|word".
fn read_same(text: &str, word: &str) -> Vec<String> {
    let mut lines = text.lines().skip(1);
    let (mut same, mut seen) = (Vec::new(), HashSet::from([word.to_owned()]));
    while let Some(line) = lines.next() {
        let Some((name, count)) = line.split_once('|') else { continue };
        let count = count.trim().parse().unwrap_or(0);
        let meanings = lines.by_ref().take(count);
        if plain(name) != word {
            meanings.for_each(drop);
            continue;
        }
        same.extend(meanings.flat_map(|line| line.split('|').skip(1)).map(str::trim).filter(|other| !other.is_empty() && seen.insert(plain(other))).map(str::to_owned));
    }
    same.truncate(MOST_WORDS);
    same
}

#[cfg(test)]
mod tests {
    use super::*;
    use miniz_oxide::deflate::compress_to_vec;

    #[test]
    fn places_are_found_by_their_word() {
        let index = "00-info\tA\tB\nbook\tBA\tC\nbook\tBC\tD\nbook club\tBG\tE\nعصا\tCA\tF\n";
        assert_eq!(number("BA"), Some(64));
        assert_eq!(number("B-"), None);
        assert_eq!(places(index, "book"), [(64, 2), (66, 3)]);
        assert_eq!(places(index, "book club"), [(70, 4)]);
        assert_eq!(places(index, "عصا"), [(128, 5)]);
        assert!(places(index, "boo").is_empty() && places(index, "zoo").is_empty() && places("", "a").is_empty());
    }

    /// Two pieces of ten letters, with a name in the head. dictzip does not end the first one.
    #[test]
    fn a_part_is_read_from_two_pieces() {
        let stored = |text: &[u8], is_last: u8| [&[is_last, text.len() as u8, 0, !(text.len() as u8), 0xff], text].concat();
        let pieces = [stored(b"0123456789", 0), stored(b"abcde", 1)];
        let extra = [b"RA".as_slice(), &[10, 0, 1, 0, 10, 0, 2, 0, pieces[0].len() as u8, 0, pieces[1].len() as u8, 0]].concat();
        let head = [&[0x1f, 0x8b, 8, 12, 0, 0, 0, 0, 0, 3, extra.len() as u8, 0], extra.as_slice(), b"name\0"].concat();
        let file = std::env::temp_dir().join(format!("uos-lookup-{}", std::process::id()));
        fs::write(&file, [head, pieces.concat()].concat()).unwrap();
        assert_eq!(read_part(&file, 8, 4).as_deref(), Some("89ab"));
        assert_eq!(read_part(&file, 12, 9), None);
        assert_eq!(unpack(&fs::read(&file).unwrap()).unwrap(), b"0123456789abcde");
        fs::write(&file, compress_to_vec(b"text", 6)).unwrap();
        assert_eq!(read_part(&file, 0, 2), None);
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn an_entry_of_wordnet_is_read() {
        let entry = "happy\n    adj 1: enjoying joy; \"a\n           happy smile\"; \"a happy marriage\" [ant: {unhappy}]\n    2: eagerly disposed: to act [syn: {glad}, {happy}]\n    v 1: (rare) to cheer up [syn: {cheer\n         up}]\n";
        let (parts, same) = read_wordnet(entry, "happy");
        assert_eq!(parts[0]["kind"], "Adjective");
        assert_eq!(parts[0]["meanings"][0], json!({ "text": "enjoying joy", "examples": ["a happy smile", "a happy marriage"] }));
        assert_eq!(parts[0]["meanings"][1]["text"], "eagerly disposed: to act");
        assert_eq!(parts[1]["meanings"][0]["text"], "(rare) to cheer up");
        assert_eq!(same, ["glad", "cheer up"]);
    }

    #[test]
    fn endings_are_taken_off() {
        for (word, plain) in [("running", "run"), ("cities", "city"), ("boxes", "box"), ("loved", "love"), ("bigger", "big"), ("cat's", "cat")] {
            assert!(forms(word).iter().any(|form| form == plain), "{word}");
        }
        assert_eq!(forms("café"), ["café"]);
    }

    #[test]
    fn arabic_words_are_found_the_other_way() {
        let text = "Pen /pen/\nالقلم \nPens /penz/\n1. الأقلام\n2. قلم\n";
        let first = "Pen /pen/\nالقلم \n".len();
        let digit = |number: usize| char::from(b'A' + number as u8 % 26);
        assert!(first < 26 && text.len() - first < 52);
        let rest = text.len() - first;
        let index = format!("00databaseinfo\tA\tB\npen\tA\t{}\npens\t{}\t{}\n", digit(first), digit(first), if rest < 26 { digit(rest) } else { char::from(b'a' + (rest - 26) as u8) });
        assert_eq!(english_for(&index, text.as_bytes(), "قلم"), [(true, "pen".to_owned()), (false, "pens".into())]);
        assert_eq!(english_for(&index, text.as_bytes(), "القلم").len(), 2);
    }

    #[test]
    fn words_that_mean_the_same_are_read() {
        let text = "UTF-8\nبغية|1\n(مصدر)|رَغْبَة|أُمْنِيَة\nغبطة|2\n(مصدر)|سُرُور|فَرَح\n(مصدر)|سُرُور|غِبْطَة\n";
        assert_eq!(read_same(text, "غبطة"), ["سُرُور", "فَرَح"]);
        assert!(read_same(text, "كتاب").is_empty());
        assert_eq!(plain("كِتَــاب"), "كتاب");
    }

    #[test]
    fn odd_questions_are_refused() {
        assert!(look("").is_err() && look(&"a".repeat(80)).is_err() && look("a\nb").is_err());
    }

    /// With the files of Debian, when they are on this computer.
    #[test]
    fn real_words_are_found() {
        if !Path::new(FOLDER).join("wn.index").is_file() {
            return;
        }
        let house = look("Houses").unwrap();
        assert_eq!(house["parts"][0]["kind"], "Noun");
        assert!(house["arabic"].to_string().contains("منزل") || house["arabic"].to_string().contains("بيوت"), "{house}");
        assert!(look("مدرسة").unwrap()["english"].to_string().contains("school"));
        assert!(!look("غبطة").unwrap()["same"].as_array().unwrap().is_empty());
        assert_eq!(look("qzxqzx").unwrap()["parts"], json!([]));
    }
}
