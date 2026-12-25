//! Takes out of a text what says who somebody is or what they have: names, folders and files,
//! networks, addresses, numbers of devices, and secrets. It is for reports of problems, which
//! others will read. When in doubt, a word goes: a report with too little in it is only less
//! useful.

/// Files of a person. What ends otherwise and has a point in it counts as the name of a computer.
const FILES: &str = " 3gp 7z aac apk avi bak bin blend bmp c cc cfg conf cpp crt css csv db deb djvu doc docx dwg eml epub exe flac flv gif go gz h heic heif htm html ics ini iso java jpeg jpg js json key kdbx log m3u m4a md mjs mkv mobi mov mp3 mp4 mpeg mpg msg msi odp ods odt ogg opus pdf pem png ppt pptx ps psd py rar raw rs rtf sh sql srt svg swf tar tex tif tiff toml torrent ts tsv ttf txt vcf wav webm webp wma wmv xls xlsx xml xz yaml yml zip zst ";
/// The last part of words with a point that belong to the system.
const PARTS: &str = " service socket timer target mount scope slice device path swap ";
/// Files of the system say much about a problem and nothing about a person.
const SYSTEM: [&str; 11] = ["/usr/", "/etc/", "/var/", "/lib/", "/lib64/", "/bin/", "/sbin/", "/run/", "/proc/", "/sys/", "/dev/"];
const SOURCES: [&str; 4] = ["src/", "crates/", "library/", "system/src/"];
/// Where people have their files.
const PLACES: [&str; 8] = ["/home/", "/root/", "/media/", "/mnt/", "/run/media/", "/tmp/", "/srv/", "~/"];
/// Folders of devices, which are named after their serial numbers.
const DEVICES: [&str; 3] = ["/dev/disk/by-", "/dev/mapper/", "/dev/input/by-"];
const SECRETS: [&str; 24] = [
    "password", "passwd", "passphrase", "secret", "token", "key", "psk", "ssid", "bssid", "serial", "serialnumber", "pin", "passkey", "cookie", "authorization", "bearer",
    "credential", "credentials", "login", "username", "user", "hostname", "apikey", "otp",
];
/// Words in the messages of Rust that are code and no names.
const CODE: [&str; 9] = ["Err", "Ok", "Some", "None", "Option", "Result", "left == right", "left != right", "self"];

/// What is known to be a name on this computer.
#[derive(Default)]
pub struct Known {
    names: Vec<(Vec<char>, &'static str)>,
}

impl Known {
    /// `kind` is what stands there instead, as "[user]".
    pub fn add(&mut self, name: &str, kind: &'static str) {
        let name: Vec<char> = name.trim().to_lowercase().chars().collect();
        if name.len() > 1 && !self.names.iter().any(|(old, _)| *old == name) {
            self.names.push((name, kind));
            // "Mona Adel" before "Mona".
            self.names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        }
    }

    fn hide(&self, line: &str) -> String {
        let letters: Vec<char> = line.chars().collect();
        // One letter for one letter, so that places in both are the same.
        let small: Vec<char> = letters.iter().map(|letter| letter.to_lowercase().next().unwrap_or(*letter)).collect();
        let is_word = |at: Option<&char>| at.is_some_and(|letter| letter.is_alphanumeric());
        let mut out = String::new();
        let mut at = 0;
        while at < letters.len() {
            let starts = at == 0 || !is_word(small.get(at - 1));
            let found = self.names.iter().find(|(name, _)| starts && small[at..].starts_with(name) && !is_word(small.get(at + name.len())));
            match found {
                Some((name, kind)) => {
                    out.push_str(kind);
                    at += name.len();
                }
                None => {
                    out.push(letters[at]);
                    at += 1;
                }
            }
        }
        out
    }
}

/// One line without anything private in it.
pub fn clean(line: &str, known: &Known) -> String {
    let line: String = line.chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
    // Whole things first: a name in the middle of a path or an address would cut it in two.
    let line = mails(&paths(&quotes(&secrets(&line))));
    files(&words(&numbers(&known.hide(&line))))
}

/* ---------- What follows a word such as "password" ---------- */

fn secrets(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    let mut follows = false;
    loop {
        let start = rest.find(|letter: char| letter.is_ascii_alphabetic()).unwrap_or(rest.len());
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        if rest.is_empty() {
            return out;
        }
        let end = rest.find(|letter: char| !letter.is_ascii_alphabetic()).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        out.push_str(word);
        rest = after;
        // "wifi_password", "userToken" and "TOKEN" too.
        let small = word.to_ascii_lowercase();
        let is_secret = SECRETS.contains(&small.as_str()) || ["password", "passwd", "token", "secret", "serial"].iter().any(|end| small.ends_with(end));
        // "Serial Number: …"
        let is_secret = is_secret || (follows && ["number", "no", "nr", "id", "code"].contains(&small.as_str()));
        follows = is_secret && after.starts_with([' ', '_', '-']);
        if !is_secret {
            continue;
        }
        let value = after.trim_start_matches(['"', '\'', ' ']);
        let is_option = out[..out.len() - word.len()].ends_with("--");
        let gap = after.len() - value.len();
        if value.starts_with([':', '=']) && !value.starts_with("::") && !value.starts_with("==") {
            // A secret can have spaces and quotes in it, so nothing after it is kept.
            if value[1..].trim().is_empty() {
                continue;
            }
            out.push_str(&after[..=gap]);
            out.push_str(" [hidden]");
            return out;
        }
        let next = value.split(' ').next().unwrap_or_default();
        let is_number = next.trim_end_matches(['.', ',', ';', ')']).chars().all(|letter| letter.is_ascii_digit());
        if gap > 0 && !next.is_empty() && !next.starts_with('[') && (is_option || small == "bearer" || is_number) {
            out.push_str(" [hidden]");
            rest = &value[next.len()..];
        }
    }
}

/* ---------- What stands in quotes ---------- */

fn is_code(text: &str) -> bool {
    CODE.contains(&text) || (text.contains("::") && text.chars().all(|letter| letter.is_ascii_alphanumeric() || ":_()<>&!".contains(letter)))
}

fn quotes(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find(['"', '“', '”', '„', '«', '`', '\'', '‘']) {
        let open = rest[start..].chars().next().unwrap_or('"');
        let close = match open {
            '“' | '„' | '”' => &['”', '“'][..],
            '«' => &['»'][..],
            '‘' => &['’'][..],
            '"' => &['"'][..],
            '`' => &['`'][..],
            _ => &['\''][..],
        };
        let inside = &rest[start + open.len_utf8()..];
        let before = rest[..start].chars().next_back();
        // The sign in "it's" is no quote.
        if open == '\'' && before.or(out.chars().next_back().filter(|_| start == 0)).is_some_and(char::is_alphanumeric) {
            out.push_str(&rest[..=start]);
            rest = inside;
            continue;
        }
        out.push_str(&rest[..start]);
        // Without an end the text was cut, and all of it is inside.
        let end = if open == '"' { end_of_text(inside) } else { inside.find(close) }.unwrap_or(inside.len());
        let text = &inside[..end];
        // The words of the system for an error: Os { code: 2, message: "No such file" }.
        if out.ends_with("message: ") {
            out.push('"');
            out.push_str(text);
            out.push('"');
        } else if is_code(text) {
            out.push_str(&format!("{open}{text}{open}"));
        } else {
            out.push_str("[text]");
        }
        rest = inside[end..].chars().next().map_or("", |last| &inside[end + last.len_utf8()..]);
    }
    out + rest
}

/// The place of the quote that ends a text, where \" belongs to the text.
fn end_of_text(text: &str) -> Option<usize> {
    let mut is_marked = false;
    text.char_indices().find_map(|(at, letter)| {
        let is_end = letter == '"' && !is_marked;
        is_marked = letter == '\\' && !is_marked;
        is_end.then_some(at)
    })
}

/* ---------- Folders and pages ---------- */

fn paths(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    'line: while !rest.is_empty() {
        // Where the code of a library lies on the computer that built the system.
        if let Some((_, inside)) = rest.strip_prefix("/root/.cargo/registry/src/").or_else(|| rest.strip_prefix("/home/runner/.cargo/registry/src/")).and_then(|inside| inside.split_once('/')) {
            out.push_str("crates/");
            rest = inside;
            continue;
        }
        let ends_word = |out: &str| !out.ends_with(|letter: char| letter.is_alphanumeric() || letter == '.' || letter == '_');
        if ends_word(&out) || rest.starts_with("/home/") {
            let is_drive = rest.as_bytes().get(1) == Some(&b':') && rest.as_bytes()[0].is_ascii_alphabetic() && matches!(rest.as_bytes().get(2), Some(b'\\' | b'/')) && !rest[1..].starts_with("://");
            if is_drive || rest.starts_with("\\\\") || PLACES.iter().chain(&DEVICES).any(|place| rest.starts_with(place)) || PLACES.iter().any(|place| rest.strip_prefix(place.trim_end_matches('/')).is_some_and(|after| place.len() > 2 && (after.is_empty() || after.starts_with([' ', ':', ','])))) {
                // A name can have spaces in it, so the path goes on until something ends it.
                let skip = if is_drive { 2 } else { 0 };
                let end = rest[skip..].find(": ").map_or(rest.len(), |end| end + skip);
                let end = rest[..end].find(')').filter(|close| !rest[..*close].contains('(')).unwrap_or(end);
                out.push_str("[path]");
                rest = &rest[end..];
                continue 'line;
            }
        }
        if rest.starts_with(|letter: char| letter.is_ascii_alphabetic()) && ends_word(&out) {
            let scheme = rest.find(|letter: char| !(letter.is_ascii_alphanumeric() || "+-.".contains(letter))).unwrap_or(rest.len());
            if rest[scheme..].starts_with("://") {
                let is_file = rest.starts_with("file:");
                let end = rest.find(|letter: char| letter.is_whitespace() || ")>],;".contains(letter)).unwrap_or(rest.len());
                out.push_str(if is_file { "[path]" } else { "[address]" });
                rest = &rest[end..];
                continue;
            }
        }
        let next = rest.chars().next().map_or(0, char::len_utf8);
        out.push_str(&rest[..next]);
        rest = &rest[next..];
    }
    out
}

/* ---------- Numbers that people have ---------- */

/// "+20 100 123 4567", also in groups.
fn numbers(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find('+') {
        let (before, number) = rest.split_at(start);
        out.push_str(before);
        let end = number[1..].find(|letter: char| !(letter.is_ascii_digit() || " -()".contains(letter))).map_or(number.len(), |end| end + 1);
        let digits = number[..end].chars().filter(char::is_ascii_digit).count();
        let is_number = digits >= 8 && !before.ends_with(|letter: char| letter.is_alphanumeric());
        out.push_str(if is_number { "[number]" } else { "+" });
        rest = if !is_number {
            &number[1..]
        } else if number[..end].ends_with(' ') {
            &number[end - 1..]
        } else {
            &number[end..]
        };
    }
    out + rest
}

/* ---------- Single words ---------- */

fn words(line: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for word in line.split(' ') {
        let is_edge = |letter: char| "\"'()[]{}<>,;!?|`".contains(letter);
        // Without the brackets of what was taken out before.
        if word.contains('[') && word.contains(']') {
            out.push(word.split_inclusive(']').map(|part| if part.contains('[') { part.to_owned() } else { word_of(part) }).collect());
            continue;
        }
        let inner = word.trim_matches(is_edge);
        let Some(start) = word.find(inner).filter(|_| !inner.is_empty()) else {
            out.push(word.to_owned());
            continue;
        };
        let (before, rest) = word.split_at(start);
        out.push(format!("{before}{}{}", word_of(inner), &rest[inner.len()..]));
    }
    out.join(" ")
}

fn word_of(word: &str) -> String {
    let bare = word.trim_end_matches(['.', ':']);
    let end = &word[bare.len()..];
    if is_network_number(bare) || is_mail(bare) {
        return format!("[address]{end}");
    }
    // key=value and a/b,c are several words.
    if let Some(at) = bare.find(['=', ',', ';', '(', '{', '"']) {
        return format!("{}{}{}", word_of(&bare[..at]), &bare[at..=at], word_of(&word[at + 1..]));
    }
    if bare.chars().any(|letter| letter.is_alphabetic() && !letter.is_ascii()) {
        return format!("[text]{end}");
    }
    let is_system = SYSTEM.iter().chain(&SOURCES).any(|place| bare.starts_with(place)) || bare.starts_with("/rustc/") || bare.starts_with("org.freedesktop.") || bare.starts_with("org.bluez");
    if !is_system {
        if let Some((name, last)) = bare.split(':').next().unwrap_or(bare).rsplit_once('.') {
            let small = format!(" {} ", last.to_ascii_lowercase());
            let is_name = !name.is_empty() && last.starts_with(|letter: char| letter.is_ascii_alphabetic()) && last.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'-');
            if is_name && !PARTS.contains(&small) {
                if FILES.contains(&small) {
                    return format!("[file]{end}");
                }
                if last.len() > 1 && last.bytes().all(|letter| letter.is_ascii_alphabetic() || letter == b'-') {
                    return format!("[address]{end}");
                }
            }
        }
    }
    format!("{}{end}", codes(bare))
}

fn mails(line: &str) -> String {
    let hide = |word: &str| {
        let inner = word.trim_matches(|letter: char| !letter.is_alphanumeric());
        if is_mail(inner) { word.replacen(inner, "[address]", 1) } else { word.to_owned() }
    };
    line.split(' ').map(hide).collect::<Vec<_>>().join(" ")
}

fn is_mail(word: &str) -> bool {
    let Some((name, place)) = word.split_once('@') else { return false };
    let last = place.rsplit('.').next().unwrap_or_default();
    !name.is_empty() && place.contains(char::is_alphabetic) && !PARTS.contains(&format!(" {last} "))
}

/// Of a network: 192.168.1.7, fe80::1, 00:11:22:33:44:55, with a port or a size behind it.
fn is_network_number(word: &str) -> bool {
    let word = word.split(['/', '%']).next().unwrap_or(word);
    let four = word.split(':').next().unwrap_or(word);
    let parts: Vec<&str> = four.split('.').collect();
    let is_four = parts.len() == 4 && parts.iter().all(|part| part.parse::<u8>().is_ok());
    let colons = word.matches(':').count();
    let dashes = word.matches('-').count();
    let is_hex = |sign: char| word.chars().all(|letter| letter.is_ascii_hexdigit() || letter == sign || letter == '.');
    let has_digits = word.chars().any(|letter| letter.is_ascii_hexdigit());
    is_four || (has_digits && is_hex(':') && (colons >= 5 || (word.contains("::") && colons >= 2))) || (dashes == 5 && word.len() == 17 && is_hex('-'))
}

/// Long runs of letters and digits: serial numbers, keys, numbers of accounts and of devices.
fn codes(word: &str) -> String {
    let mut out = String::new();
    let mut rest = word;
    while !rest.is_empty() {
        let end = rest.find(|letter: char| !letter.is_ascii_alphanumeric()).unwrap_or(rest.len());
        let run = &rest[..end];
        let digits = run.bytes().filter(u8::is_ascii_digit).count();
        let is_hex = run.bytes().all(|letter| letter.is_ascii_hexdigit());
        // The date in a version, as in 0.9.2+git202512251010.
        let date = run.trim_start_matches("git").trim_start_matches("local");
        let is_date = date.starts_with("20") && date.bytes().all(|letter| letter.is_ascii_digit()) && out.strip_suffix('+').is_some_and(|before| before.ends_with(|letter: char| letter.is_ascii_digit()));
        let is_code = !is_date && ((digits == run.len() && digits >= 7) || (run.len() >= 12 && (digits >= 4 || (is_hex && digits > 0))) || run.len() >= 32 || (is_hex && run.len() == 8 && digits > 0 && digits < 8 && rest[end..].starts_with('-')));
        if is_code {
            // The other parts of a UUID, or of a key with signs in it, go with it.
            let whole = rest.find(|letter: char| !(letter.is_ascii_alphanumeric() || "-_+/".contains(letter))).unwrap_or(rest.len());
            let last = if rest[end..whole].contains('/') && !rest[end..whole].contains(['+', '-']) { end } else { whole };
            out.push_str("[code]");
            rest = &rest[last..];
            continue;
        }
        out.push_str(run);
        rest = &rest[end..];
        let sign = rest.chars().next().map_or(0, char::len_utf8);
        out.push_str(&rest[..sign]);
        rest = &rest[sign..];
    }
    out
}

/* ---------- Names of files with spaces ---------- */

/// "Could not open My Letter.pdf": nobody knows where the name starts, so what stands before it
/// goes too, back to the last sign that is in no name.
fn files(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("[file]") {
        let before = &rest[..at];
        let from = before.rfind([':', ']', '(', '=', ',', ';', '>', '|']).map_or(0, |at| at + 1);
        out.push_str(&before[..from]);
        if before[from..].starts_with(' ') {
            out.push(' ');
        }
        out.push_str("[file]");
        rest = &rest[at + "[file]".len()..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Known {
        let mut known = Known::default();
        for (name, kind) in [("mona", "[user]"), ("Mona Adel", "[name]"), ("Adel", "[name]"), ("monas-laptop", "[computer]"), ("Café Nile 5G", "[network]"), ("Ali", "[user]")] {
            known.add(name, kind);
        }
        known
    }

    fn check(cases: &[(&str, &str)]) {
        let known = known();
        for (before, after) in cases {
            assert_eq!(clean(before, &known), *after, "{before}");
        }
    }

    #[test]
    fn names_of_people_computers_and_networks_go() {
        check(&[
            ("The desktop of mona did not start", "The desktop of [user] did not start"),
            ("Hello Mona Adel, MONA, and adel!", "Hello [name], [user], and [name]!"),
            ("mona_backup and mona-2 on monas-laptop", "[user]_backup and [user]-2 on [computer]"),
            ("joined Café Nile 5G again", "joined [network] again"),
            // Only whole words.
            ("Alignment of monads is valid", "Alignment of monads is valid"),
            ("The name محمد was wrong", "The name [text] was wrong"),
        ]);
    }

    #[test]
    fn folders_and_files_go() {
        check(&[
            ("/home/mona/Documents/My taxes 2025.pdf: No such file", "[path]: No such file"),
            ("cannot read /home/ali", "cannot read [path]"),
            ("mounted /media/mona/PHOTOS 2024 (ext4)", "mounted [path]"),
            ("copy to ~/Letters failed", "copy to [path]"),
            ("file:///home/mona/a.txt was opened", "[path] was opened"),
            ("C:\\Users\\Mona\\x.exe: not found", "[path]: not found"),
            ("/dev/disk/by-id/ata-Samsung_SSD_860_S3Z9NB0K1: busy", "[path]: busy"),
            ("Error: could not open My Letter to Dad.docx", "Error: [file]"),
            ("budget.xlsx is open", "[file] is open"),
            ("Saved holiday.JPG", "[file]"),
            ("7-Zip said: secret plans.zip", "7-Zip said: [file]"),
        ]);
    }

    #[test]
    fn what_stands_in_quotes_goes() {
        check(&[
            ("The folder “Divorce” was not opened", "The folder [text] was not opened"),
            (r#"Unknown request: {"title":"Doctor on \"Monday\"","id":5}"#, "Unknown request: {[text]:[text],[text]:5}"),
            ("byte index 5 is not a char boundary; it is inside 'é' (bytes 4..6) of `Dear Mr Smith`", "byte index 5 is not a char boundary; it is inside [text] (bytes 4..6) of [text]"),
            ("it's not there", "it's not there"),
            ("the text was cut: \"Dear Mr", "the text was cut: [text]"),
        ]);
    }

    #[test]
    fn addresses_go() {
        check(&[
            ("no answer from 192.168.1.7:445", "no answer from [address]"),
            ("route 10.0.0.0/8 dev wlan0", "route [address] dev wlan0"),
            ("fe80::1c2d:3eff:fe4a:5b6c%wlan0 and ::1", "[address] and [address]"),
            ("device 00:1A:7D:DA:71:13, name=x", "device [address], name=x"),
            ("dev_00_1A_7D_DA_71_13 is far", "dev_00_1A_7D_DA_71_13 is far"),
            ("from mona.adel@example.com to <x@mail.org>", "from [address] to <[address]>"),
            ("imap.example.com:993 did not answer.", "[address] did not answer."),
            ("GET https://example.com/a?q=Dr+Smith failed", "GET [address] failed"),
            ("call +20 100 123 4567 now", "call [number] now"),
        ]);
    }

    #[test]
    fn secrets_and_serial_numbers_go() {
        check(&[
            ("password: correct horse battery", "password: [hidden]"),
            ("wifi_password=abc def", "wifi_password= [hidden]"),
            ("psk=\"12 34\" x", "psk= [hidden]"),
            ("run --token abc.def next", "run --token [hidden] next"),
            ("Authorization: Bearer eyJhbGciOi", "Authorization: [hidden]"),
            ("sent Bearer eyJhbGciOi.abc again", "sent Bearer [hidden] again"),
            ("The PIN 4821 is wrong", "The PIN [hidden] is wrong"),
            ("SSID: Nile Cafe", "SSID: [hidden]"),
            ("Serial Number: PF2ABC", "Serial Number: [hidden]"),
            ("disk S3Z9NB0K123456X failed", "disk [code] failed"),
            ("uuid 93c66db3-cc54-447a-bd1f-3f0b74c642df gone", "uuid [code] gone"),
            ("ghp_16C7e42F292c6912E7710c838347Ae178B4a", "ghp_[code]"),
            ("machine 93c66db3cc54447abd1f3f0b74c642df", "machine [code]"),
            ("card 4111111111111111", "card [code]"),
        ]);
    }

    #[test]
    fn what_helps_to_find_the_problem_stays() {
        for line in [
            "thread 'main' panicked at src/files.rs:120:14:",
            "called `Result::unwrap()` on an `Err` value: Os { code: 2, kind: NotFound, message: \"No such file or directory\" }",
            "assertion `left == right` failed",
            "universal-os-keeper.service: Main process exited, code=killed, status=6/ABRT",
            "Failed to start universal-os-user@1001.service.",
            "The version 0.9.2+git202512251010.3a7d9f1 is the normal one",
            "Linux 6.12.57+deb13-amd64 at 12:30:05",
            "/usr/libexec/universal-os/bridge: cannot open /etc/universal-os/installed.json",
            "org.freedesktop.login1 did not answer (code 1)",
            "Wayland: wl_display@1: error 3",
            "index out of bounds: the len is 3 but the index is 3",
        ] {
            let expected = line.replace("'main'", "[text]");
            assert_eq!(clean(line, &Known::default()), expected);
        }
        assert_eq!(clean("at /root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/serde_json-1.0.140/src/de.rs:5:1", &Known::default()), "at crates/serde_json-1.0.140/src/de.rs:5:1");
        assert_eq!(clean("at /rustc/93c66db3cc54447abd1f3f0b74c642df/library/core/src/x.rs:5:1", &Known::default()), "at /rustc/[code]/library/core/src/x.rs:5:1");
    }

    #[test]
    fn nothing_breaks_on_odd_lines() {
        for line in ["", " ", "\"", "'", "`", "+", "@", ":", "://", "a://", "[", "]", "[]", "=", "password", "password:", "password=", "--token", "é", "“", "\u{7}\u{0}", "a.b.", "::", "/home", "~", "İstanbul", "+(((", ".pdf", "\\\\", "C:\\"] {
            clean(line, &known());
            clean(&format!("{line}{line} {line}"), &known());
        }
    }
}
