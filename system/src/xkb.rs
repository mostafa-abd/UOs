//! Keymaps: what each key of the keyboard gives. libxkbcommon, which the compositor uses too, puts
//! them together. Keys with another meaning are changed in the finished text, and the compositor
//! finds the result under ~/.config/xkb as rules of our own. Nothing is used before it was read
//! back without a mistake.

use crate::run::{run_with, Answer};
use serde_json::Value;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;

/// The name of our rules, and of each of their files.
pub const OWN_RULES: &str = "universal_os";
/// The parts of a keymap: the folder of its file, and its name in the text.
const PARTS: [(&str, &str); 4] =
    [("keycodes", "xkb_keycodes"), ("types", "xkb_types"), ("compat", "xkb_compatibility"), ("symbols", "xkb_symbols")];

#[repr(C)]
struct RuleNames {
    rules: *const c_char,
    model: *const c_char,
    layout: *const c_char,
    variant: *const c_char,
    options: *const c_char,
}

struct Library {
    context_new: unsafe extern "C" fn(c_int) -> *mut c_void,
    from_names: unsafe extern "C" fn(*mut c_void, *const RuleNames, c_int) -> *mut c_void,
    from_text: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, c_int) -> *mut c_void,
    to_text: unsafe extern "C" fn(*mut c_void, c_int) -> *mut c_char,
    layouts: unsafe extern "C" fn(*mut c_void) -> u32,
    state_new: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    set_state: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, u32) -> c_int,
    sign: unsafe extern "C" fn(*mut c_void, u32) -> u32,
    letter: unsafe extern "C" fn(*mut c_void, u32) -> u32,
}

/// The library comes with the compositor. Opened when it is needed, the bridge also starts without it.
fn library() -> Answer<&'static Library> {
    static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
    let open = || unsafe {
        let file = libc::dlopen(c"libxkbcommon.so.0".as_ptr(), libc::RTLD_NOW);
        if file.is_null() {
            return None;
        }
        let find = |name: &CStr| Some(libc::dlsym(file, name.as_ptr())).filter(|place| !place.is_null());
        // The types are those of xkbcommon.h, which never change within "so.0".
        Some(Library {
            context_new: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(c_int) -> *mut c_void>(find(c"xkb_context_new")?),
            from_names: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, *const RuleNames, c_int) -> *mut c_void>(
                find(c"xkb_keymap_new_from_names")?,
            ),
            from_text: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, *const c_char, c_int, c_int) -> *mut c_void>(
                find(c"xkb_keymap_new_from_string")?,
            ),
            to_text: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, c_int) -> *mut c_char>(
                find(c"xkb_keymap_get_as_string")?,
            ),
            layouts: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> u32>(find(c"xkb_keymap_num_layouts")?),
            state_new: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> *mut c_void>(find(c"xkb_state_new")?),
            set_state: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, u32) -> c_int>(
                find(c"xkb_state_update_mask")?,
            ),
            sign: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, u32) -> u32>(find(c"xkb_state_key_get_one_sym")?),
            letter: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, u32) -> u32>(find(c"xkb_state_key_get_utf32")?),
        })
    };
    LIBRARY.get_or_init(open).as_ref().ok_or_else(|| "The keyboard cannot be changed here".into())
}

/// What a keymap is made from: the names of its parts, or a whole text.
enum Source {
    Names([CString; 5]),
    Text(CString),
}

/// Makes a keymap and returns its text. The bridge of the image is linked statically and the
/// library brings a C library of its own, so nothing here may free what the other one has made.
/// The few kilobytes go away with the process, see `ask`.
fn make(source: &Source) -> Answer<String> {
    const TEXT_V1: c_int = 1;
    let library = library()?;
    unsafe {
        let context = (library.context_new)(0);
        if context.is_null() {
            return Err(BROKEN.into());
        }
        let keymap = match source {
            Source::Names([rules, model, layout, variant, options]) => {
                let names = RuleNames {
                    rules: rules.as_ptr(), model: model.as_ptr(), layout: layout.as_ptr(), variant: variant.as_ptr(), options: options.as_ptr(),
                };
                (library.from_names)(context, &names, 0)
            }
            Source::Text(text) => (library.from_text)(context, text.as_ptr(), TEXT_V1, 0),
        };
        let text = if keymap.is_null() { std::ptr::null_mut() } else { (library.to_text)(keymap, TEXT_V1) };
        if text.is_null() { Err(BROKEN.into()) } else { Ok(CStr::from_ptr(text).to_string_lossy().into_owned()) }
    }
}

const BROKEN: &str = "This keyboard layout does not work";

/// The work of `bridge --keymap`: the names come as arguments. Without them the text comes in.
pub fn main(names: &[String]) -> Answer<()> {
    let clean = |text: &str| CString::new(text).map_err(|error| error.to_string());
    let source = match names {
        [rules, model, layout, variant, options] => {
            Source::Names([clean(rules)?, clean(model)?, clean(layout)?, clean(variant)?, clean(options)?])
        }
        [] => Source::Text(clean(&std::io::read_to_string(std::io::stdin()).map_err(|error| error.to_string())?)?),
        _ => return Err("Use: --keymap [rules model layout variant options]".into()),
    };
    let text = make(&source)?;
    std::io::stdout().write_all(text.as_bytes()).map_err(|error| error.to_string())
}

/// Lets a process of its own do it. Whatever goes wrong there, the desktop goes on.
fn ask(names: &[&str], text: Option<&str>) -> Answer<String> {
    let args: Vec<&str> = std::iter::once("--keymap").chain(names.iter().copied()).collect();
    run_with("/proc/self/exe", &args, text, 5).map_err(|_| BROKEN.into())
}

/// Puts the layouts together, as the compositor does it with the same names.
pub fn compile(rules: &str, layout: &str, variant: &str, options: &str) -> Answer<String> {
    let names = [rules, "pc105", layout, variant, options];
    if cfg!(test) {
        return make(&Source::Names(names.map(|text| CString::new(text).unwrap_or_default())));
    }
    ask(&names, None)
}

fn check(text: &str) -> Answer<String> {
    if cfg!(test) {
        return make(&Source::Text(CString::new(text).map_err(|error| error.to_string())?));
    }
    ask(&[], Some(text))
}

/* ---------- What stands on the keys ---------- */

/// The signs of accents that wait for the next letter, from "dead_grave" on.
const ACCENTS: &str = "`´^~¯˘˙¨˚˝ˇ¸˛";
/// The keys that write something, by their numbers in Linux.
const WRITING: [std::ops::RangeInclusive<u32>; 5] = [2..=13, 16..=27, 30..=41, 43..=53, 86..=86];

/// For each layout of a keymap what its keys write: alone, with Shift, with AltGr, and with both.
/// Only for a process that ends after it, see `make`.
pub fn labels(text: &str) -> Answer<Value> {
    const LEVELS: [u32; 4] = [0, 1, 1 << 7, 1 | 1 << 7];
    let library = library()?;
    let text = CString::new(text).map_err(|error| error.to_string())?;
    unsafe {
        let context = (library.context_new)(0);
        let keymap = if context.is_null() { context } else { (library.from_text)(context, text.as_ptr(), 1, 0) };
        let state = if keymap.is_null() { keymap } else { (library.state_new)(keymap) };
        if state.is_null() {
            return Err(BROKEN.into());
        }
        // The compositor counts keys from 8 on.
        let sign = |code: u32| match char::from_u32((library.letter)(state, code + 8)) {
            Some(letter) if !letter.is_control() => letter.to_string(),
            _ => {
                let accent = (library.sign)(state, code + 8).checked_sub(0xfe50);
                accent.and_then(|at| ACCENTS.chars().nth(at as usize)).map(String::from).unwrap_or_default()
            }
        };
        let layout = |at: u32| {
            let mut keys = serde_json::Map::new();
            for code in WRITING.into_iter().flatten() {
                let mut signs = LEVELS.map(|mods| {
                    (library.set_state)(state, mods, 0, 0, 0, 0, at);
                    sign(code)
                });
                // Without a third level, AltGr changes nothing.
                for level in [2, 3] {
                    if signs[level] == signs[level - 2] {
                        signs[level].clear();
                    }
                }
                if signs.iter().any(|sign| !sign.is_empty()) {
                    keys.insert(code.to_string(), signs.to_vec().into());
                }
            }
            Value::Object(keys)
        };
        Ok((0..(library.layouts)(keymap)).map(layout).collect())
    }
}

/* ---------- Changing keys ---------- */

/// What a key gives instead. All are names of XKB, and none comes from the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Gives {
    /// The same as another key.
    Key(&'static str),
    /// One sign, such as "ISO_Next_Group".
    Sign(String),
    Nothing,
}

/// From the name of a part to the end of its last bracket, without the name.
fn section<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let start = text.find(name)?;
    let start = start + text[start..].find('{')?;
    let mut depth = 0;
    for (at, letter) in text[start..].char_indices() {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(&text[start..=start + at]);
        }
    }
    None
}

/// The place of `{ … }` behind "key <NAME>" in the text.
fn body(symbols: &str, name: &str) -> Option<std::ops::Range<usize>> {
    let start = symbols.find(&format!("key <{name}>"))?;
    let open = start + symbols[start..].find('{')?;
    let end = open + symbols[open..].find("};")?;
    Some(open..end + 1)
}

/// The text of a keymap in which some keys give something else. Two keys can change places.
pub fn change(text: &str, changes: &[(&'static str, Gives)]) -> Answer<String> {
    let missing = || "This key cannot be changed".to_owned();
    let symbols = section(text, "xkb_symbols").ok_or_else(missing)?;
    let mut new = symbols.to_owned();
    for (key, gives) in changes {
        let what = match gives {
            Gives::Key(other) => symbols[body(symbols, other).ok_or_else(missing)?].to_owned(),
            Gives::Sign(sign) => format!("{{ [ {sign} ] }}"),
            Gives::Nothing => "{ [ NoSymbol ] }".into(),
        };
        match body(&new, key) {
            Some(place) => new.replace_range(place, &what),
            // A key that gives nothing in this keymap is not in the text.
            None => {
                let end = new.rfind('}').ok_or_else(missing)?;
                new.insert_str(end, &format!("\tkey <{key}> {what};\n"));
            }
        }
    }
    let lines = new.lines().map(|line| if line.trim_start().starts_with("modifier_map ") { modifiers(line, changes) } else { line.to_owned() });
    let new = lines.collect::<Vec<_>>().join("\n");
    check(&text.replace(symbols, &new))
}

/// The same keymap, but ⇧, ⌃, ⌥ and ⌘ also hold for the key that is pressed after them. Pressed
/// twice they stay, until they are pressed once more.
pub fn one_by_one(text: &str) -> Answer<String> {
    let rules = section(text, "xkb_compatibility").ok_or("This keyboard layout does not work")?;
    let change = |line: &str| match line.split_once("SetMods(") {
        Some((start, rest)) if !rest.contains("latchToLock") => format!("{start}LatchMods({}", rest.replacen(')', ",latchToLock)", 1)),
        _ => line.to_owned(),
    };
    check(&text.replace(rules, &rules.lines().map(change).collect::<Vec<_>>().join("\n")))
}

/// "modifier_map Control { <LCTL>, <RCTL> };" with the keys that do this now.
fn modifiers(line: &str, changes: &[(&'static str, Gives)]) -> String {
    let (Some(open), Some(close)) = (line.find('{'), line.rfind('}')) else { return line.to_owned() };
    let before: Vec<&str> = line[open + 1..close].split(',').map(|key| key.trim().trim_matches(['<', '>'])).collect();
    let is_changed = |key: &str| changes.iter().any(|(other, _)| *other == key);
    let mut keys: Vec<&str> = before.iter().copied().filter(|key| !is_changed(key)).collect();
    keys.extend(changes.iter().filter(|(_, gives)| matches!(gives, Gives::Key(other) if before.contains(other))).map(|(key, _)| *key));
    if keys.is_empty() {
        return String::new();
    }
    let keys: Vec<String> = keys.iter().map(|key| format!("<{key}>")).collect();
    format!("{}{{ {} }};", &line[..open], keys.join(", "))
}

/// Writes a keymap where the compositor looks for `OWN_RULES`, and returns it as the compositor
/// will see it.
pub fn write_own(folder: &Path, text: &str) -> Answer<()> {
    let mut rules = String::from("// Written by Settings, Keyboard. Every change there writes it again.\n");
    for (place, name) in PARTS {
        let part = section(text, name).ok_or("This keyboard layout does not work")?;
        write(&folder.join(place), &format!("default {name} \"all\" {part};\n"))?;
        rules += &format!("\n! model = {}\n  * = {OWN_RULES}\n", if place == "compat" { "compat" } else { place });
    }
    write(&folder.join("rules"), &rules)
}

fn write(folder: &Path, text: &str) -> Answer<()> {
    let failed = |error: std::io::Error| format!("The keyboard was not changed: {error}");
    fs::create_dir_all(folder).map_err(failed)?;
    // The compositor must never find half a file.
    let new = folder.join(format!(".{OWN_RULES}.new"));
    fs::write(&new, text).map_err(failed)?;
    fs::rename(&new, folder.join(OWN_RULES)).map_err(failed)
}

/// Whether the first layout has the letters of English, which shortcuts and passwords need.
pub fn has_english_letters(text: &str) -> bool {
    let Some(symbols) = section(text, "xkb_symbols") else { return false };
    let first_of = |key: &str| {
        let part = &symbols[body(symbols, key)?];
        // "symbols[Group1]= [ a, A ]" with several layouts, or only "[ a, A ]".
        let list = part.find("symbols[").and_then(|at| Some(at + part[at..].find('=')?)).unwrap_or(0);
        let start = list + part[list..].find('[')?;
        Some(part[start + 1..].split([',', ']']).next()?.trim().to_owned())
    };
    let rows = ["AD", "AC", "AB"].into_iter().flat_map(|row| (1..=11).map(move |place| format!("{row}{place:02}")));
    // Turkish and others have a few letters of their own, and Dvorak has them in other places.
    // Newer versions of the library write 0x61 for "a".
    let letter = |sign: &str| match sign.strip_prefix("0x") {
        Some(number) => u8::from_str_radix(number, 16).ok(),
        None => sign.bytes().next().filter(|_| sign.len() == 1),
    };
    rows.filter(|key| first_of(key).and_then(|sign| letter(&sign)).is_some_and(|sign| sign.is_ascii_alphabetic())).count() > 20
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SAMPLE: &str = r#"xkb_keymap {
xkb_keycodes "(unnamed)" { <CAPS> = 66; };
xkb_symbols "(unnamed)" {
	name[Group1]="English (US)";
	key <ESC>                {	[          Escape ] };
	key <LCTL>               {	[       Control_L ] };
	key <CAPS>               {	[       Caps_Lock ] };
	key <LALT>               {
		type= "TWO_LEVEL",
		symbols[Group1]= [           Alt_L,  ISO_Next_Group ]
	};
	modifier_map Lock { <CAPS> };
	modifier_map Control { <LCTL>, <RCTL> };
	modifier_map Mod1 { <LALT>, <RALT> };
};

};
"#;

    #[test]
    fn the_keys_of_a_modifier_follow_their_new_meaning() {
        let changes = [("CAPS", Gives::Key("LCTL")), ("LCTL", Gives::Key("LALT")), ("LALT", Gives::Nothing)];
        assert_eq!(modifiers("\tmodifier_map Lock { <CAPS> };", &changes), "");
        assert_eq!(modifiers("\tmodifier_map Control { <LCTL>, <RCTL> };", &changes), "\tmodifier_map Control { <RCTL>, <CAPS> };");
        assert_eq!(modifiers("\tmodifier_map Mod1 { <LALT>, <RALT> };", &changes), "\tmodifier_map Mod1 { <RALT>, <LCTL> };");
    }

    #[test]
    fn a_part_ends_with_its_last_bracket() {
        assert_eq!(section(SAMPLE, "xkb_keycodes"), Some("{ <CAPS> = 66; }"));
        assert!(section(SAMPLE, "xkb_symbols").unwrap().ends_with("<RALT> };\n}"));
        assert_eq!(section("xkb_types { {", "xkb_types"), None);
        let symbols = section(SAMPLE, "xkb_symbols").unwrap();
        assert!(symbols[body(symbols, "LALT").unwrap()].contains("ISO_Next_Group"));
        assert_eq!(&symbols[body(symbols, "ESC").unwrap()], "{	[          Escape ] }");
    }

    /// Where the library is there, as on every desktop, the whole way is tried.
    #[test]
    fn a_changed_keymap_is_read_back() {
        let Ok(plain) = compile("evdev", "us,ara", ",", "grp:alt_shift_toggle") else {
            return eprintln!("skipped: no libxkbcommon or no layouts here");
        };
        assert!(has_english_letters(&plain));
        for (layout, variant, has_them) in [("us", "dvorak", true), ("fr", "", true), ("tr", "", true), ("ara", "", false), ("ru", "", false)] {
            assert_eq!(has_english_letters(&compile("evdev", layout, variant, "").unwrap()), has_them, "{layout}");
        }
        assert!(compile("evdev", "no-such-layout", "", "").is_err());
        let changes = [
            ("CAPS", Gives::Key("ESC")), ("LCTL", Gives::Key("LALT")), ("LALT", Gives::Key("LCTL")),
            ("AC01", Gives::Key("AD01")), ("FK24", Gives::Sign("F25".into())), ("SCLK", Gives::Nothing),
        ];
        let changed = change(&plain, &changes).unwrap();
        let of = |text: &str, key: &str| {
            let symbols = section(text, "xkb_symbols").unwrap();
            body(symbols, key).map_or(String::new(), |place| symbols[place].to_owned())
        };
        for (key, other) in [("CAPS", "ESC"), ("LCTL", "LALT"), ("LALT", "LCTL"), ("AC01", "AD01"), ("AC02", "AC02")] {
            assert_eq!(of(&changed, key), of(&plain, other), "{key}");
        }
        assert!(of(&changed, "FK24").contains("F25") || of(&changed, "FK24").contains("0xffd6"));
        assert!(!of(&changed, "SCLK").contains("Scroll_Lock"));
        let control = changed.lines().find(|line| line.contains("modifier_map Control")).unwrap();
        assert!(control.contains("<LALT>") && !control.contains("<LCTL>"), "{control}");
        assert!(change(&plain, &[("CAPS", Gives::Sign("no such sign".into()))]).is_err());
        assert!(plain.contains("SetMods("), "{}", section(&plain, "xkb_compatibility").unwrap());
        let sticky = one_by_one(&changed).unwrap();
        let rules = section(&sticky, "xkb_compatibility").unwrap();
        assert!(rules.contains("LatchMods(modifiers=modMapMods,clearLocks,latchToLock)") && !rules.contains("SetMods("), "{rules}");
        assert_eq!(section(&sticky, "xkb_symbols"), section(&changed, "xkb_symbols"));

        let keys = labels(&compile("evdev", "us,ara,de", ",,", "").unwrap()).unwrap();
        assert_eq!((&keys[0]["16"], &keys[0]["3"]), (&json!(["q", "Q", "", ""]), &json!(["2", "@", "", ""])));
        assert_eq!((&keys[1]["16"][0], &keys[2]["26"][0], &keys[2]["16"][2]), (&json!("ض"), &json!("ü"), &json!("@")));
        assert_eq!((&keys[2]["41"][0], keys.as_array().unwrap().len()), (&json!("^"), 3));
        assert!(labels("no keymap").is_err());

        let folder = std::env::temp_dir().join(format!("uos-xkb-{}", std::process::id()));
        write_own(&folder.join("xkb"), &changed).unwrap();
        for place in ["keycodes", "types", "compat", "symbols", "rules"] {
            assert!(folder.join("xkb").join(place).join(OWN_RULES).exists());
        }
        let _ = fs::remove_dir_all(folder);
    }
}
