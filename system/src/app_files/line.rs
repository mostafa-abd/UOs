//! The line that starts a program, as it is in the entries of apps and of D-Bus.

/// The words of a line, by the rules for entries. Nothing when it is broken.
pub fn words(line: &str) -> Option<Vec<String>> {
    let mut plain = String::new();
    let mut letters = line.chars();
    // First the rules for every value in an entry, then those for quotes.
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next()? {
                's' => plain.push(' '),
                't' => plain.push('\t'),
                'n' | 'r' => plain.push('\n'),
                '\\' => plain.push('\\'),
                other => plain.extend(['\\', other]),
            },
            other => plain.push(other),
        }
    }
    let (mut all, mut word, mut quote) = (Vec::new(), None::<String>, None);
    let mut letters = plain.chars();
    while let Some(letter) = letters.next() {
        match (quote, letter) {
            (Some(end), letter) if letter == end => quote = None,
            (Some('"') | None, '\\') => word.get_or_insert_default().push(letters.next()?),
            (Some(_), letter) => word.get_or_insert_default().push(letter),
            (None, '"' | '\'') => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (None, letter) if letter.is_whitespace() => all.extend(word.take()),
            (None, letter) => word.get_or_insert_default().push(letter),
        }
    }
    all.extend(word);
    (quote.is_none() && !all.is_empty()).then_some(all)
}

/// Codes such as %U, where files are put in.
fn is_code(word: &str) -> bool {
    word.len() == 2 && word.starts_with('%') && word != "%%"
}

/// How many words come before the first file.
pub fn fixed(words: &[String]) -> usize {
    words.iter().position(|word| is_code(word)).unwrap_or(words.len())
}

/// The program itself, also behind "env NAME=value".
pub fn program(words: &[String]) -> Option<&str> {
    let mut words = words.iter().map(String::as_str);
    let first = words.next()?;
    if first != "env" && first != "/usr/bin/env" {
        return Some(first);
    }
    words.find(|word| !word.starts_with('-') && !word.contains('='))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_read_as_other_desktops_read_it() {
        let read = |line: &str| words(line).unwrap_or_default();
        assert_eq!(read("gimp-3.0 %U"), ["gimp-3.0", "%U"]);
        assert_eq!(read(r#""/home/me/My Apps/a.AppImage" --name "a \\"b\\"" %f"#), ["/home/me/My Apps/a.AppImage", "--name", "a \"b\"", "%f"]);
        assert_eq!(read(r"sh -c 'echo x' \s"), ["sh", "-c", "echo x"]);
        assert_eq!(words("\"open"), None);
        assert_eq!(words("  "), None);
    }

    #[test]
    fn the_program_and_its_own_words_are_known() {
        let read = |line: &str| words(line).unwrap();
        assert_eq!(program(&read("env A=1 /opt/x/x --y %F")), Some("/opt/x/x"));
        assert_eq!((fixed(&read("python3 /home/me/a.py %F -x")), fixed(&read("a -b"))), (2, 2));
        assert_eq!(program(&read("env A=1")), None);
    }
}
