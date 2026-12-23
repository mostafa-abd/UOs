//! Reads shortcuts of Windows (.lnk), as far as they say which program to start. The files come
//! from programs that nobody checked, so every place in them is looked up with its limits.
//!
//! The format: https://learn.microsoft.com/openspecs/windows_protocols/ms-shllink

/// "Shell link", as the number every shortcut starts with.
const CLASS: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];

#[derive(Debug, PartialEq)]
pub struct Shortcut {
    /// "C:\Program Files\Editor\editor.exe"
    pub target: String,
    pub arguments: String,
    pub folder: String,
}

fn short(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(bytes.get(at..at.checked_add(2)?)?.try_into().ok()?).into())
}

fn long(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// Text up to its zero. Wine writes UTF-8 here, and Windows an old set of letters.
fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn wide_text(bytes: &[u8]) -> String {
    let letters = bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
    String::from_utf16_lossy(&letters.take_while(|letter| *letter != 0).collect::<Vec<_>>())
}

impl Shortcut {
    /// Nothing comes back for a shortcut that is damaged or does not lead to a file.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if long(bytes, 0)? != 0x4C || bytes.get(4..20)? != CLASS {
            return None;
        }
        let flags = long(bytes, 20)?;
        let has = |bit: u32| flags >> bit & 1 == 1;
        let mut at = 0x4C;
        if has(0) {
            at += 2 + short(bytes, at)?;
        }
        let mut target = String::new();
        if has(1) {
            let size = long(bytes, at)?;
            target = place(bytes.get(at..at.checked_add(size)?)?)?;
            at += size;
        }
        // Name, relative path, folder, arguments and icon follow in this order.
        let mut texts = [const { String::new() }; 5];
        for (bit, value) in (2..).zip(&mut texts) {
            if has(bit) {
                let count = short(bytes, at)?;
                let size = if has(7) { count * 2 } else { count };
                let part = bytes.get(at + 2..at + 2 + size)?;
                *value = if has(7) { wide_text(part) } else { text(part) };
                at += 2 + size;
            }
        }
        let [_, _, folder, arguments, _] = texts;
        (!target.is_empty()).then_some(Shortcut { target, arguments, folder })
    }
}

/// The part that says where the file is: a first half and a second half of its path.
fn place(info: &[u8]) -> Option<String> {
    if long(info, 8)? & 1 == 0 {
        return None; // On another computer.
    }
    let header = long(info, 4)?;
    let wide = |at| Some(wide_text(info.get(long(info, at)?..)?));
    let plain = |at| Some(text(info.get(long(info, at)?..)?));
    if header >= 0x24 {
        return Some(wide(28)? + &wide(32)?);
    }
    Some(plain(16)? + &plain(24)?)
}

/// Splits arguments the way Windows does, so they can be passed on one by one.
pub fn split_arguments(line: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut now: Option<String> = None;
    let mut quoted = false;
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => {
                let mut count = 1;
                while letters.next_if_eq(&'\\').is_some() {
                    count += 1;
                }
                let word = now.get_or_insert_default();
                // Only in front of a quotation mark does one stand for the next letter.
                if letters.peek() == Some(&'"') {
                    word.extend(std::iter::repeat_n('\\', count / 2));
                    if count % 2 == 1 {
                        word.push('"');
                        letters.next();
                    }
                } else {
                    word.extend(std::iter::repeat_n('\\', count));
                }
            }
            '"' => {
                quoted = !quoted;
                now.get_or_insert_default();
            }
            ' ' | '\t' if !quoted => all.extend(now.take()),
            _ => now.get_or_insert_default().push(letter),
        }
    }
    all.extend(now);
    all.truncate(100);
    all
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A shortcut the way Wine writes it.
    pub fn link(target: &str, arguments: &str, folder: &str) -> Vec<u8> {
        let mut bytes = vec![0x4C, 0, 0, 0];
        bytes.extend(CLASS);
        bytes.extend((1u32 | 2 | 0x10 | 0x20 | 0x80).to_le_bytes());
        bytes.resize(0x4C, 0);
        bytes.extend([4, 0, 9, 9, 0, 0]);
        let end = 0x1C + 0x11 + target.len() as u32 + 1;
        for number in [end + 1, 0x1C, 1, 0x1C, 0x1C + 0x11, 0, end] {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend([0; 0x11]);
        bytes.extend(target.as_bytes());
        bytes.extend([0, 0]);
        for text in [folder, arguments] {
            let letters: Vec<u16> = text.encode_utf16().collect();
            bytes.extend((letters.len() as u16).to_le_bytes());
            bytes.extend(letters.iter().flat_map(|letter| letter.to_le_bytes()));
        }
        bytes
    }

    #[test]
    fn a_shortcut_says_what_it_starts() {
        let read = Shortcut::read(&link("C:\\A b\\c.exe", "-x ملف", "C:\\A b")).unwrap();
        assert_eq!(read, Shortcut { target: "C:\\A b\\c.exe".into(), arguments: "-x ملف".into(), folder: "C:\\A b".into() });
    }

    #[test]
    fn damaged_shortcuts_are_refused() {
        let good = link("C:\\a.exe", "x", "C:\\");
        for size in 0..good.len() {
            assert_eq!(Shortcut::read(&good[..size]), None, "{size}");
        }
        // Any wrong byte may give a wrong answer, but never a crash.
        for at in 0..good.len() {
            for value in [0, 1, 0x7F, 0xFF] {
                let mut bad = good.clone();
                bad[at] = value;
                let _ = Shortcut::read(&bad);
                bad.iter_mut().skip(at).take(4).for_each(|byte| *byte = 0xFF);
                let _ = Shortcut::read(&bad);
            }
        }
    }

    #[test]
    fn arguments_are_split_like_in_windows() {
        let split = |line| split_arguments(line).join("|");
        assert_eq!(split(r#"  -a "b c"  d\e "" "#), r"-a|b c|d\e|");
        assert_eq!(split(r#""C:\x y\\" \"q\" a"b"c"#), r#"C:\x y\|"q"|abc"#);
        assert_eq!(split_arguments(""), Vec::<String>::new());
    }
}
