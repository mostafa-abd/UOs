//! Finds words that are spelled wrong. Hunspell and its dictionaries from Debian know the words of
//! many languages. What they lack, such as names, new words and the Arabic of every day, is in
//! shell/words, see scripts/words.py. A language that this computer has no dictionary for is not
//! checked, and the user can get its dictionary, see extras.rs.

use crate::correct::Words;
use crate::extras::{self, Extra};
use crate::files::home;
use crate::run::Answer;
use crate::{store, traces};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SYSTEM: &str = "/usr/share/hunspell";
const MOST_WORDS: usize = 600;
const LONGEST: usize = 60;
const MOST_SUGGESTED: usize = 5;
/// A dictionary needs up to 40 MB, so it goes soon after the last question.
const KEPT: Duration = Duration::from_secs(120);
/// On an old computer the Arabic one needs some seconds to start.
const SLOWEST: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Script {
    Arabic,
    Cyrillic,
    Greek,
    Hebrew,
    Latin,
}

struct Language {
    id: &'static str,
    script: Script,
    /// The name of its dictionary.
    file: &'static str,
    /// Where it comes from when the system does not have it.
    extra: Option<Extra>,
}

const fn own(id: &'static str, script: Script, file: &'static str) -> Language {
    Language { id, script, file, extra: None }
}

macro_rules! more {
    ($id:literal, $script:ident, $file:literal, $package:literal) => {
        Language {
            id: $id,
            script: Script::$script,
            file: $file,
            extra: Some(Extra {
                name: concat!("spelling-", $id),
                packages: &[$package],
                parts: &["share/hunspell", concat!("share/doc/", $package, "/copyright")],
                sign: concat!("share/hunspell/", $file, ".dic"),
            }),
        }
    };
}

static LANGUAGES: [Language; 18] = [
    own("ar", Script::Arabic, "ar"),
    own("en", Script::Latin, "en_US"),
    more!("en-gb", Latin, "en_GB", "hunspell-en-gb"),
    more!("fr", Latin, "fr", "hunspell-fr-classical"),
    more!("de", Latin, "de_DE", "hunspell-de-de"),
    more!("es", Latin, "es_ES", "hunspell-es"),
    more!("it", Latin, "it_IT", "hunspell-it"),
    more!("pt", Latin, "pt_PT", "hunspell-pt-pt"),
    more!("pt-br", Latin, "pt_BR", "hunspell-pt-br"),
    more!("nl", Latin, "nl", "hunspell-nl"),
    more!("pl", Latin, "pl_PL", "hunspell-pl"),
    more!("cs", Latin, "cs_CZ", "hunspell-cs"),
    more!("ro", Latin, "ro_RO", "hunspell-ro"),
    more!("sv", Latin, "sv_SE", "hunspell-sv"),
    more!("ru", Cyrillic, "ru_RU", "hunspell-ru"),
    more!("uk", Cyrillic, "uk_UA", "hunspell-uk"),
    more!("el", Greek, "el_GR", "hunspell-el"),
    more!("he", Hebrew, "he_IL", "hunspell-he"),
];

impl Language {
    /// The path of the dictionary without its ending, or nothing when it is not there.
    fn place(&self) -> Option<PathBuf> {
        let system = Path::new(SYSTEM).join(self.file);
        if system.with_extension("dic").is_file() {
            return Some(system);
        }
        let extra = self.extra.as_ref().filter(|extra| extras::is_there(extra))?;
        Some(extras::folder(extra).join("share/hunspell").join(self.file))
    }
}

fn script_of(word: &str) -> Option<Script> {
    word.chars().find_map(|letter| match letter {
        '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}' => Some(Script::Greek),
        '\u{400}'..='\u{52f}' => Some(Script::Cyrillic),
        '\u{590}'..='\u{5ff}' => Some(Script::Hebrew),
        '\u{600}'..='\u{6ff}' => Some(Script::Arabic),
        _ if letter.is_alphabetic() => Some(Script::Latin),
        _ => None,
    })
}

/// Only letters, with a sign between them. hunspell reads other signs as commands.
fn is_word(word: &str) -> bool {
    let is_sign = |letter: char| letter == '\'' || letter == '-';
    word.chars().count() <= LONGEST
        && word.starts_with(char::is_alphabetic)
        && word.ends_with(char::is_alphabetic)
        && word.chars().all(|letter| letter.is_alphabetic() || is_sign(letter))
}

fn languages(value: Option<&Value>) -> Answer<Vec<&'static Language>> {
    let list = value.and_then(Value::as_array).ok_or("Unknown request")?;
    list.iter()
        .map(|id| LANGUAGES.iter().find(|language| Some(language.id) == id.as_str()).ok_or_else(|| "Unknown request".to_owned()))
        .collect()
}

fn words(value: Option<&Value>, most: usize) -> Answer<Vec<&str>> {
    let list = value.and_then(Value::as_array).filter(|list| list.len() <= most).ok_or("Unknown request")?;
    list.iter().map(|word| word.as_str().filter(|word| is_word(word)).ok_or_else(|| "Unknown request".to_owned())).collect()
}

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    match name {
        "spell.state" => Ok(languages(args.first())?.iter().map(|one| (one.id.to_owned(), one.place().is_some().into())).collect::<serde_json::Map<_, _>>().into()),
        "spell.check" => check(&languages(args.first())?, &words(args.get(1), MOST_WORDS)?).map(|wrong| json!(wrong)),
        "spell.suggest" => suggest(&languages(args.first())?, words(args.get(1), 1)?.first().ok_or("Unknown request")?).map(|list| json!(list)),
        "spell.follow" => {
            let languages = languages(args.first())?;
            for language in &languages {
                share(language);
            }
            store::add_languages(languages.iter().filter_map(|one| one.id.split('-').next()).map(str::to_owned).collect());
            Ok(Value::Null)
        }
        "spell.get" => {
            let wanted = languages(args.first())?;
            for language in wanted.iter().filter(|language| language.place().is_none()) {
                if let Some(extra) = &language.extra {
                    extras::get(extra)?;
                    share(language);
                }
            }
            Ok(Value::Null)
        }
        "spell.own" => {
            keep_own(&words(args.first(), 4000)?, &words(args.get(1), 4000)?);
            Ok(Value::Null)
        }
        _ => Err("Unknown request".into()),
    }
}

/* ---------- Hunspell ---------- */

/// Hunspell that waits for words. `-l` tells the wrong ones and is fast, `-a` has suggestions.
struct Helper {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    used: Instant,
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type Key = (&'static str, bool);
static HELPERS: Mutex<Vec<(Key, Helper)>> = Mutex::new(Vec::new());
static LISTS: Mutex<Option<Lists>> = Mutex::new(None);
static IS_WATCHED: AtomicBool = AtomicBool::new(false);

/// Ends what nobody has asked for a while. It only runs as long as there is something to end.
fn watch() {
    if IS_WATCHED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| loop {
        std::thread::sleep(KEPT / 4);
        let mut helpers = HELPERS.lock().unwrap();
        helpers.retain(|(_, helper)| helper.used.elapsed() < KEPT);
        if helpers.is_empty() {
            *LISTS.lock().unwrap() = None;
            IS_WATCHED.store(false, Ordering::SeqCst);
            return;
        }
    });
}

impl Helper {
    fn start(dictionary: &Path, suggests: bool) -> Answer<Self> {
        // Its answers would wait in a buffer until it ends.
        let mut child = Command::new("stdbuf")
            .args(["-oL", "hunspell", "-i", "UTF-8", "-d"])
            .arg(dictionary)
            .arg(if suggests { "-a" } else { "-l" })
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("The spelling cannot be checked: {error}"))?;
        let (input, output) = (child.stdin.take().ok_or("No input")?, child.stdout.take().ok_or("No output")?);
        let (tell, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if tell.send(line).is_err() {
                    return;
                }
            }
        });
        Ok(Helper { child, input, lines, used: Instant::now() })
    }

    /// Sends lines and reads the answer up to `end`.
    fn ask(&mut self, text: &str, end: &str) -> Answer<Vec<String>> {
        let failed = |_| "The spelling checker does not respond".to_owned();
        self.input.write_all(text.as_bytes()).and_then(|()| self.input.flush()).map_err(|error| error.to_string())?;
        let mut answer = Vec::new();
        loop {
            let line = self.lines.recv_timeout(SLOWEST).map_err(failed)?;
            if line == end {
                self.used = Instant::now();
                return Ok(answer);
            }
            answer.push(line);
        }
    }
}

/// Uses the helper of a language, which starts now if there is none. One that failed is not kept.
fn with_helper<T>(language: &Language, suggests: bool, work: impl FnOnce(&mut Helper) -> Answer<T>) -> Answer<T> {
    let place = language.place().ok_or("This language has no dictionary here")?;
    let key = (language.file, suggests);
    let old = {
        let mut helpers = HELPERS.lock().unwrap();
        helpers.iter().position(|(other, _)| *other == key).map(|at| helpers.swap_remove(at).1)
    };
    let mut helper = old.map_or_else(|| Helper::start(&place, suggests), Ok)?;
    let result = work(&mut helper);
    if result.is_ok() {
        HELPERS.lock().unwrap().push((key, helper));
        watch();
    }
    result
}

/// A word that no language has, so that its answer is the last one.
const fn end_mark(script: Script) -> &'static str {
    match script {
        Script::Arabic => "ظظغظظغظظ",
        Script::Cyrillic => "щщъщщъщщ",
        Script::Greek => "ξξψξξψξξ",
        Script::Hebrew => "צצטצצטצצ",
        Script::Latin => "qzxqqzxqqzx",
    }
}

fn unknown_to(language: &Language, words: &[&str]) -> Answer<HashSet<String>> {
    let end = end_mark(language.script);
    let text = format!("{}\n{end}\n", words.join("\n"));
    let told = with_helper(language, false, |helper| helper.ask(&text, end))?;
    Ok(those_told(words, &told))
}

/// Some dictionaries tell only the wrong part of a word such as "rock-n-rol".
fn those_told(words: &[&str], told: &[String]) -> HashSet<String> {
    let told: HashSet<&str> = told.iter().map(String::as_str).collect();
    let is_told = |word: &str| told.contains(word) || (word.contains(['-', '\'']) && word.split(['-', '\'']).any(|part| part.chars().count() > 1 && told.contains(part)));
    words.iter().filter(|word| is_told(word)).map(|word| (*word).to_owned()).collect()
}

/* ---------- Which words are wrong ---------- */

/// What the desktop knows by itself, for Arabic and English.
#[derive(Default)]
struct Lists {
    /// The words with the mistakes that are clear.
    words: Words,
    more: HashMap<&'static str, HashSet<String>>,
}

impl Lists {
    fn read(languages: &[&Language]) -> Self {
        let ids: Vec<&str> = languages.iter().map(|language| language.id).filter(|id| ["ar", "en"].contains(id)).collect();
        let mut lists = Lists::default();
        // Without them there are only more words with a line.
        let _ = lists.words.change(&ids, HashSet::new());
        for id in ["ar", "en"].into_iter().filter(|id| ids.contains(id)) {
            let text = crate::correct::more(id).unwrap_or_default();
            lists.more.insert(id, text.split_whitespace().map(str::to_owned).collect());
        }
        lists
    }

    fn has(&self, id: &str, word: &str) -> bool {
        self.more.get(id).is_some_and(|more| more.contains(word) || (id == "en" && more.contains(word.to_lowercase().trim_end_matches("'s"))))
    }
}

fn with_lists<T>(languages: &[&Language], work: impl FnOnce(&Lists) -> T) -> T {
    let mut lists = LISTS.lock().unwrap();
    let wants = |id: &str| languages.iter().any(|language| language.id == id);
    if lists.as_ref().is_none_or(|lists| ["ar", "en"].iter().any(|id| wants(id) && !lists.more.contains_key(id))) {
        *lists = Some(Lists::read(languages));
    }
    work(lists.as_ref().unwrap_or(&Lists::default()))
}

/// The words that this one can be made of in the Arabic of every day: what people hang on a word
/// when they speak, and the dictionary does not know. "هيبعتلها" is "يبعت", "ماشفتش" is "شفت".
fn stems(word: &str) -> Vec<String> {
    const TO: [&str; 8] = ["لي", "لك", "لكو", "له", "لها", "لهم", "لنا", "لكم"];
    let letters = |text: &str| text.chars().count();
    let mut all = vec![word.to_owned()];
    if let Some(rest) = word.strip_prefix(['و', 'ف']).filter(|rest| letters(rest) > 3) {
        all.push(rest.to_owned());
    }
    for one in all.clone() {
        let Some(middle) = one.strip_prefix('م').and_then(|rest| rest.strip_suffix('ش')).filter(|rest| letters(rest) > 3) else { continue };
        let without = middle.strip_prefix('ا').unwrap_or(middle);
        all.extend([middle.to_owned(), without.to_owned()]);
        if without.ends_with('و') {
            all.push(format!("{without}ا"));
        }
    }
    for one in all.clone() {
        let Some(rest) = one.strip_prefix(['ه', 'ب', 'ح']).filter(|rest| letters(rest) > 2 && rest.starts_with(['ي', 'ت', 'ن', 'ا'])) else { continue };
        all.push(rest.to_owned());
        if let Some(verb) = rest.strip_prefix('ا') {
            all.push(format!("أ{verb}"));
        }
    }
    for one in all.clone() {
        for end in TO {
            all.extend(one.strip_suffix(end).filter(|rest| letters(rest) > 2).map(str::to_owned));
        }
        if letters(&one) > 4 {
            match one.chars().next_back() {
                Some('و') if one.ends_with("كو") => all.push(format!("{}م", one.trim_end_matches('و'))),
                Some('و') => all.push(format!("{one}ا")),
                Some('ي') if one.ends_with("كي") => all.push(one.trim_end_matches('ي').to_owned()),
                _ => {}
            }
        }
    }
    all.remove(0);
    all.retain(|one| letters(one) > 2);
    all
}

/// The words that one language does not have.
fn wrong_in(language: &Language, words: &[&str], languages: &[&Language]) -> Answer<HashSet<String>> {
    let mut wrong = unknown_to(language, words)?;
    if !["ar", "en"].contains(&language.id) {
        return Ok(wrong);
    }
    with_lists(languages, |lists| wrong.retain(|word| !lists.has(language.id, word)));
    if language.id == "ar" && !wrong.is_empty() {
        let hung: HashMap<&String, Vec<String>> = wrong.iter().map(|word| (word, stems(word))).collect();
        let all: Vec<&str> = hung.values().flatten().map(String::as_str).collect::<HashSet<_>>().into_iter().collect();
        let odd = if all.is_empty() { HashSet::new() } else { unknown_to(language, &all)? };
        let known: HashSet<String> = with_lists(languages, |lists| {
            let is_known = |stem: &String| !odd.contains(stem) || lists.has("ar", stem);
            hung.iter().filter(|(_, stems)| stems.iter().any(is_known)).map(|(word, _)| (*word).clone()).collect()
        });
        wrong.retain(|word| !known.contains(word));
    }
    // The dictionaries let some mistakes pass, because they are rare words or names.
    with_lists(languages, |lists| wrong.extend(words.iter().filter(|word| lists.words.right(word).is_some()).map(|word| (*word).to_owned())));
    Ok(wrong)
}

/// A word is wrong when no language of its letters has it. While one of these languages has no
/// dictionary here, nobody can say that. Only the English of Britain is near enough to the other.
fn check(languages: &[&'static Language], words: &[&str]) -> Answer<Vec<String>> {
    let mut wrong = Vec::new();
    for script in [Script::Arabic, Script::Cyrillic, Script::Greek, Script::Hebrew, Script::Latin] {
        let is_wanted = |language: &&Language| language.script == script && (language.id != "en-gb" || language.place().is_some());
        let of_script: Vec<_> = languages.iter().copied().filter(is_wanted).collect();
        let mut left: Vec<&str> = words.iter().copied().filter(|word| script_of(word) == Some(script)).collect();
        if of_script.is_empty() || of_script.iter().any(|language| language.place().is_none()) {
            continue;
        }
        for language in &of_script {
            if left.is_empty() {
                break;
            }
            let odd = wrong_in(language, &left, languages)?;
            left.retain(|word| odd.contains(*word));
        }
        wrong.extend(left.into_iter().map(str::to_owned));
    }
    Ok(wrong)
}

/* ---------- Suggestions ---------- */

/// "& wrod 5 1: word, rod" tells what the word may be, "# wrod 1" that nobody knows.
fn read_suggestions(lines: &[String]) -> Vec<String> {
    let list = lines.iter().find(|line| line.starts_with('&')).and_then(|line| line.split_once(": "));
    list.map(|(_, words)| words.split(", ").map(str::to_owned).collect()).unwrap_or_default()
}

fn suggest(languages: &[&'static Language], word: &str) -> Answer<Vec<String>> {
    let script = script_of(word);
    let of_script: Vec<_> = languages.iter().copied().filter(|language| Some(language.script) == script && language.place().is_some()).collect();
    let mut found = Vec::new();
    for language in &of_script {
        let lines = with_helper(language, true, |helper| {
            // The first line says which program this is.
            helper.ask(&format!("^{word}\n"), "")
        })?;
        found.extend(read_suggestions(&lines));
    }
    let list = with_lists(languages, |lists| {
        // One that people write often comes first, and two words in the place of one come last.
        found.sort_by_key(|other: &String| (other.contains(' '), lists.words.rank(other).unwrap_or(u32::MAX)));
        let mut list: Vec<String> = of_script.iter().filter(|language| ["ar", "en"].contains(&language.id)).find_map(|_| lists.words.right(word)).into_iter().collect();
        for one in found {
            if one != word && !list.contains(&one) {
                list.push(one);
            }
        }
        list
    });
    Ok(list.into_iter().take(MOST_SUGGESTED).collect())
}

/* ---------- Other apps ---------- */

/// Apps of GTK and Qt and the office programs look here for dictionaries of the user.
fn share(language: &Language) {
    let Some(extra) = language.extra.as_ref().filter(|extra| extras::is_there(extra)) else { return };
    let from = extras::folder(extra).join("share/hunspell");
    let to = [home().join(".local/share/hunspell"), home().join(".config/enchant/hunspell")];
    for file in std::fs::read_dir(from).into_iter().flatten().flatten() {
        for folder in &to {
            let link = folder.join(file.file_name());
            // What the user has put there stays. A link that leads nowhere is an old one of ours.
            if link.exists() {
                continue;
            }
            let _ = std::fs::create_dir_all(folder);
            let _ = std::fs::remove_file(&link);
            let _ = std::os::unix::fs::symlink(file.path(), link);
        }
    }
}

/// The text of a list of words after some came and some went, or nothing when it stays the same.
fn with_words(old: &str, come: &[&str], gone: &[&str]) -> Option<String> {
    let mut lines: Vec<&str> = old.lines().filter(|line| !gone.contains(line)).collect();
    let count = lines.len();
    let there: HashSet<&str> = lines.iter().copied().collect();
    let new: Vec<&str> = come.iter().copied().filter(|word| !there.contains(word)).collect();
    let is_same = new.is_empty() && count == old.lines().count();
    lines.extend(new);
    (!is_same).then(|| lines.iter().map(|line| format!("{line}\n")).collect())
}

/// Writes the words of the user where Enchant (GTK) and Hunspell (Qt) keep theirs. Words that the
/// user has added in one of those apps stay.
fn keep_own(come: &[&str], gone: &[&str]) {
    let mut is_new = false;
    for language in LANGUAGES.iter().filter(|language| language.place().is_some()) {
        let fits = |word: &&&str| script_of(word) == Some(language.script);
        let come: Vec<&str> = come.iter().filter(fits).copied().collect();
        let gone: Vec<&str> = gone.iter().filter(fits).copied().collect();
        for file in [home().join(".config/enchant").join(format!("{}.dic", language.file)), home().join(format!(".hunspell_{}", language.file))] {
            let old = match std::fs::read_to_string(&file) {
                Ok(text) => text,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(_) => continue,
            };
            let Some(new) = with_words(&old, &come, &gone) else { continue };
            let _ = file.parent().map(std::fs::create_dir_all);
            match traces::replace(&file, &new) {
                Ok(()) => is_new = true,
                Err(error) => eprintln!("The own words were not written for other apps: {error}"),
            }
        }
    }
    // Hunspell has read them when it started.
    if is_new {
        HELPERS.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_words_and_known_languages_are_taken() {
        assert!(is_word("don't") && is_word("كتاب") && is_word("arc-en-ciel"));
        for odd in ["", "-d", "a b", "*word", "x\ny", "^a", "a1", "word'"] {
            assert!(!is_word(odd), "{odd}");
        }
        assert!(languages(Some(&json!(["ar", "../x"]))).is_err() && languages(None).is_err());
        assert!(words(Some(&json!(["ok", 3])), 10).is_err() && words(Some(&json!(["a", "b"])), 1).is_err());
    }

    #[test]
    fn letters_tell_the_script() {
        assert_eq!(script_of("كتاب"), Some(Script::Arabic));
        assert_eq!(script_of("Straße"), Some(Script::Latin));
        assert_eq!(script_of("мир"), Some(Script::Cyrillic));
        assert_eq!(script_of("'-"), None);
    }

    #[test]
    fn what_people_hang_on_a_word_is_taken_off() {
        let has = |word: &str, stem: &str| stems(word).iter().any(|one| one == stem);
        assert!(has("هيبعتلها", "يبعت") && has("ماشفتش", "شفت") && has("وبيقولوا", "يقولوا") && has("بيقولو", "يقولوا"));
        assert!(has("كتابكو", "كتابكم") && has("هاكتب", "أكتب"));
        assert!(!has("كتاب", "كتاب") && stems("من").is_empty());
    }

    #[test]
    fn a_wrong_part_makes_the_word_wrong() {
        let told = ["teh".to_owned(), "rol".into(), "t".into()];
        let wrong = those_told(&["teh", "rock-rol", "can't", "roll"], &told);
        assert_eq!(wrong, HashSet::from(["teh".to_owned(), "rock-rol".into()]));
    }

    #[test]
    fn suggestions_are_read() {
        let lines = ["@(#) International Ispell Version 3.2.06 (but really Hunspell 1.7.2)".to_owned(), "& wrod 3 1: word, w rod, rod".into()];
        assert_eq!(read_suggestions(&lines), ["word", "w rod", "rod"]);
        assert!(read_suggestions(&["# xqz 1".to_owned()]).is_empty() && read_suggestions(&["*".to_owned()]).is_empty());
    }

    #[test]
    fn words_of_other_apps_stay() {
        assert_eq!(with_words("one\ntwo", &["three", "one"], &["two"]).as_deref(), Some("one\nthree\n"));
        assert_eq!(with_words("one\n", &["one"], &["four"]), None);
        assert_eq!(with_words("", &[], &["four"]), None);
    }

    #[test]
    fn every_language_can_be_got() {
        let mut names = HashSet::new();
        for language in &LANGUAGES {
            assert!(names.insert(language.id));
            assert_eq!(language.extra.is_none(), ["ar", "en"].contains(&language.id));
        }
    }

    /// With the dictionaries of Debian, when they are on this computer.
    #[test]
    fn mistakes_have_a_line_and_right_words_have_none() {
        let both = [&LANGUAGES[0], &LANGUAGES[1]];
        if both.iter().any(|language| language.place().is_none()) || crate::run::run("which", &["hunspell"], 5).is_err() {
            return;
        }
        *LISTS.lock().unwrap() = Some(Lists {
            words: crate::correct::tests::words(),
            more: HashMap::from([("ar", include_str!("../../shell/words/ar-more.txt")), ("en", include_str!("../../shell/words/en-more.txt"))].map(|(id, text)| (id, text.split_whitespace().map(str::to_owned).collect()))),
        });
        let split = |text: &str| text.split(|letter: char| !letter.is_alphabetic() && letter != '\'').filter(|word| is_word(word)).map(str::to_owned).collect::<Vec<_>>();
        for (mistakes, right, missed, flagged) in [
            (include_str!("../../tests/words/ar-mistakes.txt"), include_str!("../../tests/words/ar-right.txt"), 15, 12),
            (include_str!("../../tests/words/en-mistakes.txt"), include_str!("../../tests/words/en-right.txt"), 5, 12),
        ] {
            let wrong: Vec<&str> = mistakes.lines().filter_map(|line| line.split_once('=')).map(|(wrong, _)| wrong).filter(|word| is_word(word)).collect();
            let found = check(&both, &wrong).unwrap();
            let lost: Vec<_> = wrong.iter().filter(|word| !found.iter().any(|one| one == *word)).collect();
            assert!(lost.len() * 100 <= wrong.len() * missed, "{lost:?}");
            let right: Vec<String> = split(right).into_iter().collect::<HashSet<_>>().into_iter().collect();
            let mut odd = Vec::new();
            for some in right.chunks(500) {
                odd.extend(check(&both, &some.iter().map(String::as_str).collect::<Vec<_>>()).unwrap());
            }
            assert!(odd.len() * 100 <= right.len() * flagged, "{odd:?}");
        }
        assert_eq!(suggest(&both, "teh").unwrap()[0], "the");
        assert!(suggest(&both, "مدرسسة").unwrap().contains(&"مدرسة".to_owned()));
        assert!(suggest(&both, "recieved").unwrap().contains(&"received".to_owned()));
    }
}
