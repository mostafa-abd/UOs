//! Letters as a search compares them: small, without accents and Arabic vowel signs, and with the
//! letters that people write in more than one way as one. shell/src/data/searches.js does the same.

/// Rows of letters that follow each other, beginning at a number, and what each one counts as.
const ROWS: [(u32, &str); 6] = [
    (0xc0, "aaaaaaæceeeeiiiiðnooooo×øuuuuyþßaaaaaaæceeeeiiiiðnooooo÷øuuuuyþyaaaaaaccccccccddđđeeeeeeeeeegggggggghhħħiiiiiiiiiıiijjkkĸllllllllłłnnnnnnʼŋŋooooooœœrrrrrrssssssssttttŧŧuuuuuuuuuuuuwwyyyzzzzzzsƀɓƃƃƅƅɔƈƈɖɗƌƌƍǝəɛƒƒɠɣƕɩɨƙƙƚƛɯɲƞɵooƣƣƥƥʀƨƨʃƪƫƭƭʈuuʊʋƴƴƶƶʒƹƹƺƻƽƽƾƿǀǁǂǃdddlllnnnaaiioouuuuuuuuuuǝaaaaææǥǥggkkooooʒʒjdddggƕƿnnaaææøøaaaaeeeeiiiioooorrrruuuussttȝȝhhƞȡȣȣȥȥaaeeooooooooyyȴȵȶȷȸȹⱥȼȼƚⱦȿɀɂɂƀʉʌɇɇɉɉɋɋɍɍɏɏ"),
    (0x386, "α·εηι΋ο΍υωιαβγδεζηθικλμνξοπρ΢στυφχψωιυαεηιυαβγδεζηθικλμνξοπρςστυφχψωιυουω"),
    (0x400, "ееђгєѕііјљњћкиуџабвгдежзииклмнопрстуфхцчшщъыьэюяабвгдежзииклмнопрстуфхцчшщъыьэюяееђгєѕііјљњћкиуџ"),
    (0x622, "ااوايابهتثجحخدذرزسشصضطظعغػؼؽؾؿـفقكلمنهويي"),
    (0x1e00, "aabbbbbbccddddddddddeeeeeeeeeeffgghhhhhhhhhhiiiikkkkkkllllllllmmmmmmnnnnnnnnoooooooopppprrrrrrrrssssssssssttttttttuuuuuuuuuuvvvvwwwwwwwwwwxxxxyyzzzzzzhtwyasẜẝßẟaaaaaaaaaaaaaaaaaaaaaaaaeeeeeeeeeeeeeeeeiiiioooooooooooooooooooooooouuuuuuuuuuuuuuyyyyyyyyỻỻỽỽỿỿ"),
    (0xfe80, "ءااااووااييييااببببههتتتتثثثثججججححححخخخخددذذررززسسسسششششصصصصضضضضططططظظظظععععغغغغففففققققككككللللممممننننههههوويييييي"),
];

/// Signs over and under letters, and the line that makes an Arabic word longer.
fn is_mark(letter: u32) -> bool {
    matches!(letter, 0x300..=0x36f | 0x591..=0x5bd | 0x5bf | 0x5c1 | 0x5c2 | 0x5c4 | 0x5c5 | 0x5c7 | 0x610..=0x61a | 0x640
        | 0x64b..=0x65f | 0x670 | 0x6d6..=0x6dc | 0x6df..=0x6e4 | 0x6e7 | 0x6e8 | 0x6ea..=0x6ed | 0x1ab0..=0x1aff | 0x1dc0..=0x1dff
        | 0x20d0..=0x20ff | 0xfe20..=0xfe2f)
}

/// The rows as letters, so that one is found at once.
pub struct Fold(Vec<(u32, Vec<char>)>);

impl Fold {
    pub fn new() -> Self {
        Fold(ROWS.iter().map(|(first, letters)| (*first, letters.chars().collect())).collect())
    }

    fn add(&self, letter: char, text: &mut String) {
        if letter.is_ascii() {
            return text.push(letter.to_ascii_lowercase());
        }
        let number = letter as u32;
        match number {
            _ if is_mark(number) => {}
            // Letters that are printed as one.
            0xfb00..=0xfb06 => text.push_str(["ff", "fi", "fl", "ffi", "ffl", "st", "st"][(number - 0xfb00) as usize]),
            0xfef5..=0xfefc => text.push_str("\u{644}\u{627}"),
            _ => {
                let row = self.0.iter().find(|(first, letters)| (*first..*first + letters.len() as u32).contains(&number));
                match row {
                    Some((first, letters)) => text.push(letters[(number - first) as usize]),
                    None => text.extend(letter.to_lowercase()),
                }
            }
        }
    }

    pub fn text(&self, text: &str) -> String {
        if text.is_ascii() {
            return text.to_ascii_lowercase();
        }
        let mut folded = String::with_capacity(text.len());
        text.chars().for_each(|letter| self.add(letter, &mut folded));
        folded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_that_mean_the_same_are_the_same() {
        let fold = Fold::new();
        assert_eq!(fold.text("R\u{c9}SUM\u{c9} Ma\u{f1}ana"), "resume manana");
        assert_eq!(fold.text("re\u{301}sume\u{301}"), "resume");
        assert_eq!(fold.text("\u{41f}\u{440}\u{438}\u{432}\u{415}\u{442} \u{439}"), "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{438}");
        // "أَحْمَد" and "احمد", "مدرسة" and "مدرسه", "على" and "علي".
        assert_eq!(fold.text("أَحْمَد"), "احمد");
        assert_eq!(fold.text("مدرســة"), fold.text("مدرسه"));
        assert_eq!(fold.text("على"), fold.text("علي"));
        // The forms that old documents use.
        assert_eq!(fold.text("\u{fee1}\u{fef6}\u{fe8e}"), "م\u{644}\u{627}ا");
        assert_eq!(fold.text("o\u{fb03}ce"), "office");
        assert_eq!(fold.text("漢字 1٢"), "漢字 1٢");
    }

    #[test]
    fn every_row_begins_where_it_says() {
        for (first, letters) in ROWS {
            assert!(char::from_u32(first).is_some() && letters.chars().count() > 40, "{first:x}");
        }
        let fold = Fold::new();
        assert_eq!(fold.text("\u{1e00}\u{1ef9}\u{24f}\u{3ce}\u{fe8d}"), "ay\u{24f}ωا");
    }
}
