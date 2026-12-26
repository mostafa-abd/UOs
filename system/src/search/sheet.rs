//! The cells of an Excel file. Its words lie in a list of their own, and a cell only has the
//! number of its words there.

/// Every entry of the list, as it is written there. `plain` leaves out the tags.
pub fn strings(list: &str, plain: impl Fn(&str, &mut String)) -> Vec<String> {
    let read = |entry: &str| {
        let mut text = String::new();
        plain(entry.split("</si>").next().unwrap_or_default(), &mut text);
        text
    };
    list.split("<si>").skip(1).map(read).collect()
}

/// Adds the cells of one sheet: a row is a line, and a tab parts two cells.
pub fn add(sheet: &str, strings: &[String], text: &mut String) {
    let mut rest = sheet;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let Some(end) = rest.find('>') else { return };
        let tag = &rest[..end];
        if tag == "/row" {
            text.push('\n');
        }
        if !(tag == "c" || tag.starts_with("c ")) || tag.ends_with('/') {
            continue;
        }
        // The end of the cell is only looked for behind its tag. In a damaged file it can stand in it.
        rest = &rest[end + 1..];
        let Some(close) = rest.find("</c>") else { return };
        let body = &rest[..close];
        let value = ["<v>", "<t>"].iter().find_map(|open| body.split_once(open)).and_then(|(_, value)| value.split('<').next()).unwrap_or_default();
        if tag.contains(" t=\"s\"") {
            text.push_str(value.parse::<usize>().ok().and_then(|number| strings.get(number)).map_or("", String::as_str));
        } else {
            text.push_str(value);
        }
        text.push('\t');
        rest = &rest[close..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_a_line() {
        let list = r#"<sst><si><t>Name</t></si><si><r><t>Gir</t></r><r><t>affe</t></r></si></sst>"#;
        let words = strings(list, |entry, text| text.extend(entry.split('<').filter_map(|part| part.strip_prefix("t>"))));
        assert_eq!(words, ["Name", "Giraffe"]);
        let sheet = r#"<sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1"/><c r="C1" t="inlineStr"><is><t>In it</t></is></c></row>
            <row r="2"><c r="A2" s="1" t="s"><v>1</v></c><c r="B2"><f>6*2</f><v>12</v></c><c t="s"><v>99</v></c></row></sheetData>"#;
        let mut text = String::new();
        add(sheet, &words, &mut text);
        assert_eq!(text, "Name\tIn it\t\nGiraffe\t12\t\t\n");
        add("<c", &words, &mut text);
        add("<c>broken", &words, &mut text);
    }

    #[test]
    fn a_damaged_sheet_is_read_as_far_as_it_goes() {
        let read = |sheet: &str| {
            let mut text = String::new();
            add(sheet, &["word".into()], &mut text);
            text
        };
        assert_eq!(read("<row><c </c></row>"), "");
        assert_eq!(read("<row><c </c><v>1</v></c><c><v>2</v></c></row>"), "1\t2\t\n");
        let good = "<row><c r=\"A1\" t=\"s\"><v>0</v></c><c><v>مرحبا</v></c></row>";
        assert_eq!(read(good), "word\tمرحبا\t\n");
        // Cut at any letter, and with any part of it missing.
        let places: Vec<usize> = good.char_indices().map(|(at, _)| at).collect();
        for (number, from) in places.iter().enumerate() {
            read(&good[..*from]);
            for to in &places[number..] {
                read(&format!("{}{}", &good[..*from], &good[*to..]));
            }
        }
    }
}
