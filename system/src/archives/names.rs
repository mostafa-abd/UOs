//! Names in old archives. ZIP kept names in the code page of the computer that made it and did not
//! say which one, so "تقرير" from an Arabic Windows looks like "╩▐╤φ╤". The page of the names is
//! guessed from their letters, and the user can choose another one.

use encoding_rs::{
    Encoding, BIG5_INIT, EUC_KR_INIT, GBK_INIT, IBM866_INIT, SHIFT_JIS_INIT, WINDOWS_1250_INIT, WINDOWS_1251_INIT, WINDOWS_1252_INIT,
    WINDOWS_1253_INIT, WINDOWS_1254_INIT, WINDOWS_1255_INIT, WINDOWS_1256_INIT, WINDOWS_874_INIT,
};

enum Table {
    /// The upper half of a page of MS-DOS. Nobody else has these in a table.
    Dos(&'static str),
    Known(&'static Encoding),
}

/// Which letters a page is made for.
#[derive(Clone, Copy, PartialEq)]
enum Script {
    Latin,
    Greek,
    Cyrillic,
    Hebrew,
    Arabic,
    Thai,
    /// Chinese, Japanese and Korean, with two bytes for a letter.
    Wide,
}

pub struct Page {
    pub id: &'static str,
    pub name: &'static str,
    table: Table,
    script: Script,
    /// The letters that are used most, or for Latin those with accents.
    usual: &'static str,
    languages: &'static str,
}

const WESTERN: &str = "éèàêçôîûñáíóúãõäöüåøæß";
const CENTRAL: &str = "ąćęłńśźżčšžřěýůúáéíóôäöüőűđţşťď";
const TURKISH: &str = "ıİğşçöü";
const ARABIC: &str = "المينرتوبةدسهحعفقك";
const CYRILLIC: &str = "оеаинтсрвлкмдпуяыьз";
const GREEK: &str = "αοιετσνηυρπκμλάέίόήύώς";
const HEBREW: &str = "אבגדהוזחטיךכלםמןנסעףפץצקרשת";
const THAI: &str = "านรอกเงมยลวดทสต่ปบคห้";

const fn page(id: &'static str, name: &'static str, table: Table, script: Script, usual: &'static str, languages: &'static str) -> Page {
    Page { id, name, table, script, usual, languages }
}

/// When two pages fit equally well, the first one is taken.
pub static PAGES: [Page; 20] = [
    page("cp1252", "Western European", Table::Known(&WINDOWS_1252_INIT), Script::Latin, WESTERN, "en fr de es it pt nl sv da nb fi"),
    page("cp850", "Western European (DOS)", Table::Dos(CP850), Script::Latin, WESTERN, "en fr de es it pt nl sv da nb fi"),
    page("cp437", "American (DOS)", Table::Dos(CP437), Script::Latin, WESTERN, "en"),
    page("cp1254", "Turkish", Table::Known(&WINDOWS_1254_INIT), Script::Latin, TURKISH, "tr"),
    page("cp857", "Turkish (DOS)", Table::Dos(CP857), Script::Latin, TURKISH, "tr"),
    page("cp1250", "Central European", Table::Known(&WINDOWS_1250_INIT), Script::Latin, CENTRAL, "pl cs sk hu ro hr sl"),
    page("cp852", "Central European (DOS)", Table::Dos(CP852), Script::Latin, CENTRAL, "pl cs sk hu ro hr sl"),
    page("cp1256", "Arabic", Table::Known(&WINDOWS_1256_INIT), Script::Arabic, ARABIC, "ar fa ur"),
    page("cp720", "Arabic (DOS)", Table::Dos(CP720), Script::Arabic, ARABIC, "ar"),
    page("cp936", "Chinese, simplified", Table::Known(&GBK_INIT), Script::Wide, "", "zh"),
    page("cp932", "Japanese", Table::Known(&SHIFT_JIS_INIT), Script::Wide, "", "ja"),
    page("cp949", "Korean", Table::Known(&EUC_KR_INIT), Script::Wide, "", "ko"),
    page("cp950", "Chinese, traditional", Table::Known(&BIG5_INIT), Script::Wide, "", "zh"),
    page("cp1251", "Cyrillic", Table::Known(&WINDOWS_1251_INIT), Script::Cyrillic, CYRILLIC, "ru uk bg sr be"),
    page("cp866", "Cyrillic (DOS)", Table::Known(&IBM866_INIT), Script::Cyrillic, CYRILLIC, "ru uk bg be"),
    page("cp1253", "Greek", Table::Known(&WINDOWS_1253_INIT), Script::Greek, GREEK, "el"),
    page("cp737", "Greek (DOS)", Table::Dos(CP737), Script::Greek, GREEK, "el"),
    page("cp1255", "Hebrew", Table::Known(&WINDOWS_1255_INIT), Script::Hebrew, HEBREW, "he"),
    page("cp862", "Hebrew (DOS)", Table::Dos(CP862), Script::Hebrew, HEBREW, "he"),
    page("cp874", "Thai", Table::Known(&WINDOWS_874_INIT), Script::Thai, THAI, "th"),
];

impl Page {
    pub fn decode(&self, bytes: &[u8]) -> String {
        match self.table {
            Table::Known(encoding) => encoding.decode_without_bom_handling(bytes).0.into_owned(),
            Table::Dos(upper) => {
                let upper: Vec<char> = upper.chars().collect();
                bytes.iter().map(|byte| if byte.is_ascii() { *byte as char } else { upper[usize::from(byte - 128)] }).collect()
            }
        }
    }

    /// Whether this is one of the letters that people really write. The pages sort them like that.
    fn is_usual_wide(&self, letter: char) -> Option<bool> {
        let Table::Known(encoding) = self.table else { return None };
        let mut text = [0; 4];
        let (bytes, _, _) = encoding.encode(letter.encode_utf8(&mut text));
        let [lead, trail] = *bytes else { return None };
        Some(match self.id {
            "cp936" => (0xb0..=0xd7).contains(&lead) && trail >= 0xa1,
            "cp949" => (0xb0..=0xc8).contains(&lead) && trail >= 0xa1,
            "cp950" => (0xa4..=0xc6).contains(&lead),
            _ => (0x82..=0x83).contains(&lead) || (0x88..=0x97).contains(&lead),
        })
    }

    /// How much the names look like names when they are read with this page.
    fn score(&self, bytes: &[u8]) -> f64 {
        let mut score = 0.0;
        let mut before = ' ';
        for letter in self.decode(bytes).chars() {
            score += self.weigh(before, letter);
            before = letter;
        }
        score
    }

    fn weigh(&self, before: char, letter: char) -> f64 {
        if letter.is_ascii() {
            let mixes = letter.is_ascii_alphabetic() && !before.is_ascii() && before.is_alphabetic() && script(before) != Script::Latin;
            return if mixes { -1.0 } else { 0.0 };
        }
        if letter == char::REPLACEMENT_CHARACTER || letter.is_control() || ('\u{e000}'..='\u{f8ff}').contains(&letter) {
            return -8.0;
        }
        if self.script == Script::Wide {
            return match self.is_usual_wide(letter) {
                // The syllables of Japanese are in no other language.
                Some(true) if ('\u{3040}'..='\u{30ff}').contains(&letter) => 4.0,
                Some(true) => 2.0,
                Some(false) => -4.0,
                None => -1.0,
            };
        }
        if "–—’‘“”…«»°ـ،؛؟№".contains(letter) {
            return 0.0;
        }
        // Signs above and below the letters are not letters for Rust.
        let is_sign = matches!(letter, '\u{5b0}'..='\u{5bd}' | '\u{64b}'..='\u{652}' | '\u{e31}' | '\u{e34}'..='\u{e3a}' | '\u{e47}'..='\u{e4e}');
        if !letter.is_alphabetic() && !is_sign {
            return -4.0;
        }
        let mut score = if script(letter) != self.script {
            -1.0
        } else if self.usual.contains(letter) {
            3.0
        } else if letter.to_lowercase().all(|small| self.usual.contains(small)) {
            1.5
        } else {
            0.0
        };
        if self.script == Script::Latin && !before.is_ascii() && before.is_alphabetic() {
            score -= 1.5; // Two accents next to each other are rare.
        }
        if self.script != Script::Latin && before.is_ascii_alphabetic() {
            score -= 2.0;
        }
        if "ךםןףץ".contains(before) {
            score -= 4.0; // These stand only at the end of a word.
        }
        if before.is_lowercase() && letter.is_uppercase() {
            score -= 3.0;
        }
        score
    }
}

fn script(letter: char) -> Script {
    match letter as u32 {
        0..=0x24f | 0x1e00..=0x1eff => Script::Latin,
        0x370..=0x3ff => Script::Greek,
        0x400..=0x4ff => Script::Cyrillic,
        0x590..=0x5ff => Script::Hebrew,
        0x600..=0x6ff => Script::Arabic,
        0xe00..=0xe7f => Script::Thai,
        _ => Script::Wide,
    }
}

/// The page that the names were most likely written with. `languages` are those of the user, such
/// as "ar": they decide when several pages make sense.
pub fn guess(names: &[u8], languages: &[&str]) -> &'static Page {
    let count = names.iter().filter(|byte| !byte.is_ascii()).count() as f64;
    let mut best = (&PAGES[0], f64::MIN);
    for page in &PAGES {
        let is_known = page.languages.split(' ').any(|language| languages.contains(&language));
        let score = page.score(names) + if is_known { count } else { 0.0 };
        if score > best.1 {
            best = (page, score);
        }
    }
    best.0
}

pub fn find(id: &str) -> Option<&'static Page> {
    PAGES.iter().find(|page| page.id == id)
}

/// 7-Zip shows names from old ZIP files as if they were American. This gives the bytes back, or
/// nothing when the name cannot come from there.
pub fn bytes_of(shown: &str) -> Option<Vec<u8>> {
    shown.chars().map(|letter| {
        if letter.is_ascii() {
            return Some(letter as u8);
        }
        CP437.chars().position(|other| other == letter).map(|at| at as u8 + 128)
    }).collect()
}

const CP437: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";
const CP720: &str = "éâàçêëèïî\u{651}\u{652}ô¤\u{640}ûù\u{621}\u{622}\u{623}\u{624}£\u{625}\u{626}\u{627}\u{628}\u{629}\u{62a}\u{62b}\u{62c}\u{62d}\u{62e}\u{62f}\u{630}\u{631}\u{632}\u{633}\u{634}\u{635}«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀\u{636}\u{637}\u{638}\u{639}\u{63a}\u{641}µ\u{642}\u{643}\u{644}\u{645}\u{646}\u{647}\u{648}\u{649}\u{64a}≡\u{64b}\u{64c}\u{64d}\u{64e}\u{64f}\u{650}≈°∙·√ⁿ²■\u{a0}";
const CP737: &str = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩαβγδεζηθικλμνξοπρσςτυφχψ░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀ωάέήϊίόύϋώΆΈΉΊΌΎΏ±≥≤ΪΫ÷≈°∙·√ⁿ²■\u{a0}";
const CP850: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}";
const CP852: &str = "ÇüéâäůćçłëŐőîŹÄĆÉĹĺôöĽľŚśÖÜŤťŁ×čáíóúĄąŽžĘę¬źČş«»░▒▓│┤ÁÂĚŞ╣║╗╝Żż┐└┴┬├─┼Ăă╚╔╩╦╠═╬¤đĐĎËďŇÍÎě┘┌█▄ŢŮ▀ÓßÔŃńňŠšŔÚŕŰýÝţ´\u{ad}˝˛ˇ˘§÷¸°¨˙űŘř■\u{a0}";
const CP857: &str = "ÇüéâäàåçêëèïîıÄÅÉæÆôöòûùİÖÜø£ØŞşáíóúñÑĞğ¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ºªÊËÈ\u{fffd}ÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµ\u{fffd}×ÚÛÙìÿ¯´\u{ad}±\u{fffd}¾¶§÷¸°¨·¹³²■\u{a0}";
const CP862: &str = "\u{5d0}\u{5d1}\u{5d2}\u{5d3}\u{5d4}\u{5d5}\u{5d6}\u{5d7}\u{5d8}\u{5d9}\u{5da}\u{5db}\u{5dc}\u{5dd}\u{5de}\u{5df}\u{5e0}\u{5e1}\u{5e2}\u{5e3}\u{5e4}\u{5e5}\u{5e6}\u{5e7}\u{5e8}\u{5e9}\u{5ea}¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

#[cfg(test)]
mod tests {
    use super::*;
    use encoding_rs::{BIG5, EUC_KR, GBK, SHIFT_JIS};

    const NAMES: [(&str, &[&str]); 11] = [
        ("تقرير السنة.txt الصور/خطة 1.txt", &["cp1256", "cp720"]),
        ("محمد.doc", &["cp1256", "cp720"]),
        ("Prüfung Größe.txt", &["cp1252", "cp850"]),
        ("Résumé.doc", &["cp1252", "cp850", "cp437"]),
        ("Žluťoučký kůň.txt", &["cp1250", "cp852"]),
        ("Привет мир.txt", &["cp1251", "cp866"]),
        ("ДОКУМЕНТЫ.txt", &["cp1251", "cp866"]),
        ("שלום עולם.txt", &["cp1255", "cp862"]),
        ("Καλημέρα κόσμε.txt", &["cp1253", "cp737"]),
        ("İstanbul ğüzel şey.txt", &["cp1254", "cp857"]),
        ("สวัสดีครับ.txt", &["cp874"]),
    ];

    /// The bytes of a name in a page, by trying all of them.
    fn encode(page: &Page, name: &str) -> Vec<u8> {
        let of = |letter: char| (0..=255u8).find(|byte| page.decode(&[*byte]) == letter.to_string()).unwrap();
        name.chars().map(of).collect()
    }

    #[test]
    fn the_page_is_guessed_from_the_letters() {
        for (name, ids) in NAMES {
            for id in ids {
                let bytes = encode(find(id).unwrap(), name);
                assert_eq!(guess(&bytes, &[]).decode(&bytes), name, "{id}");
            }
        }
        for (name, encoding) in [("日本語テスト.txt", SHIFT_JIS), ("新建文件夹/照片.jpg", GBK), ("新資料夾/照片.jpg", BIG5)] {
            let bytes = encoding.encode(name).0;
            assert_eq!(guess(&bytes, &[]).decode(&bytes), name);
        }
        // Korean looks like Chinese, and only the language of the user can tell.
        let bytes = EUC_KR.encode("한국어 문서.txt").0;
        assert_eq!(guess(&bytes, &["ko", "en"]).decode(&bytes), "한국어 문서.txt");
    }

    #[test]
    fn nothing_is_lost_on_the_way_through_7_zip() {
        let bytes: Vec<u8> = (32..=255).filter(|byte| *byte != 127).collect();
        assert_eq!(bytes_of(&find("cp437").unwrap().decode(&bytes)).unwrap(), bytes);
        assert_eq!(bytes_of("╩▐╤φ╤").map(|bytes| find("cp1256").unwrap().decode(&bytes)).unwrap(), "تقرير");
        assert_eq!(bytes_of("تقرير"), None);
    }

    #[test]
    fn every_table_is_complete() {
        for page in &PAGES {
            if let Table::Dos(upper) = page.table {
                assert_eq!(upper.chars().count(), 128, "{}", page.id);
            }
        }
    }
}
