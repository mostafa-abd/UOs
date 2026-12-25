//! Reads one table out of a file of SQLite, as the format is described on sqlite.org/fileformat2.html.
//! Only what the list of saved passwords of Brave needs: it reads a copy in memory, and says where
//! in the file a value lies, so that one of the same length can take its place.

use std::ops::Range;

/// More than this no list of passwords has.
const LARGEST: usize = 256 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    pub bytes: Vec<u8>,
    pub number: i64,
    /// Where the bytes are in the file, part after part.
    pub places: Vec<Range<usize>>,
}

impl Cell {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

pub struct Table {
    pub columns: Vec<String>,
    /// The number of each row, and its cells. A row from before a column was added has fewer of them.
    pub rows: Vec<(i64, Vec<Cell>)>,
}

impl Table {
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|column| column == name)
    }
}

struct Pages<'a> {
    file: &'a [u8],
    size: usize,
    /// Of each page without the end that is kept free.
    usable: usize,
}

fn number(bytes: &[u8], at: usize, size: usize) -> Option<usize> {
    Some(bytes.get(at..at.checked_add(size)?)?.iter().fold(0, |all, byte| all << 8 | usize::from(*byte)))
}

/// A number of one to nine bytes, and where the next thing begins.
fn varint(bytes: &[u8], at: usize) -> Option<(i64, usize)> {
    let mut value: u64 = 0;
    for step in 0..9 {
        let byte = *bytes.get(at + step)?;
        if step == 8 {
            return Some(((value << 8 | u64::from(byte)) as i64, at + 9));
        }
        value = value << 7 | u64::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some((value as i64, at + step + 1));
        }
    }
    None
}

impl<'a> Pages<'a> {
    fn new(file: &'a [u8]) -> Option<Self> {
        // Versions 2 keep new rows in another file. Texts are UTF-8 with 1.
        let is_known = file.starts_with(b"SQLite format 3\0") && file.len() <= LARGEST && file.get(18..20)? == [1, 1] && number(file, 56, 4)? <= 1;
        let size = match number(file, 16, 2)? { 1 => 65536, size => size };
        let usable = size.checked_sub(usize::from(*file.get(20)?))?;
        (is_known && size.is_power_of_two() && size >= 512 && usable >= 480).then_some(Self { file, size, usable })
    }

    /// Where a page begins. The first one has the number 1.
    fn start(&self, page: usize) -> Option<usize> {
        let start = page.checked_sub(1)?.checked_mul(self.size)?;
        (start + self.size <= self.file.len()).then_some(start)
    }

    /// Where the content of a row lies: in its page, and what has no room there in a chain of others.
    fn places(&self, mut at: usize, length: usize) -> Option<Vec<Range<usize>>> {
        let most = self.usable - 35;
        if length <= most {
            return Some(vec![at..at + length]);
        }
        let least = (self.usable - 12) * 32 / 255 - 23;
        let here = least + (length - least) % (self.usable - 4);
        let here = if here <= most { here } else { least };
        let mut places = vec![at..at + here];
        let mut rest = length - here;
        at += here;
        while rest > 0 {
            // Each page takes something away from the rest, so this ends also in a circle.
            let start = self.start(number(self.file, at, 4)?)?;
            let part = rest.min(self.usable - 4);
            places.push(start + 4..start + 4 + part);
            rest -= part;
            at = start;
        }
        Some(places)
    }

    fn cells(&self, places: &[Range<usize>]) -> Option<Vec<Cell>> {
        let mut all = Vec::new();
        for place in places {
            all.extend(self.file.get(place.clone())?);
        }
        let (head, mut at) = varint(&all, 0)?;
        let mut content = usize::try_from(head).ok()?;
        let mut cells = Vec::new();
        while at < head as usize {
            let (kind, next) = varint(&all, at)?;
            at = next;
            let size = match kind {
                0 | 8 | 9 => 0,
                1..=4 => kind as usize,
                5 => 6,
                6 | 7 => 8,
                12.. => (kind as usize - 12) / 2,
                _ => return None,
            };
            let bytes = all.get(content..content.checked_add(size)?)?;
            let is_number = (1..=6).contains(&kind);
            let start = if is_number && bytes[0] & 0x80 != 0 { -1 } else { 0 };
            cells.push(Cell {
                number: if kind == 9 { 1 } else if is_number { bytes.iter().fold(start, |all, byte| all << 8 | i64::from(*byte)) } else { 0 },
                bytes: if kind >= 12 { bytes.to_vec() } else { Vec::new() },
                places: part_of(places, content..content + size),
            });
            content += size;
        }
        Some(cells)
    }

    /// Every row of the tree that begins at this page.
    fn rows(&self, root: usize) -> Option<Vec<(i64, Vec<Cell>)>> {
        let (mut rows, mut open) = (Vec::new(), vec![root]);
        let mut left = self.file.len() / self.size;
        while let Some(page) = open.pop() {
            // No page belongs to a tree twice.
            left = left.checked_sub(1)?;
            let start = self.start(page)?;
            let head = if page == 1 { start + 100 } else { start };
            let count = number(self.file, head + 3, 2)?;
            let cell = |list: usize, index: usize| number(self.file, list + 2 * index, 2).map(|at| start + at);
            match self.file[head] {
                13 => {
                    for index in 0..count {
                        let (length, at) = varint(self.file, cell(head + 8, index)?)?;
                        let (id, at) = varint(self.file, at)?;
                        let length = usize::try_from(length).ok().filter(|length| *length <= self.file.len())?;
                        rows.push((id, self.cells(&self.places(at, length)?)?));
                    }
                }
                5 => {
                    open.push(number(self.file, head + 8, 4)?);
                    for index in (0..count).rev() {
                        open.push(number(self.file, cell(head + 12, index)?, 4)?);
                    }
                }
                _ => return None,
            }
        }
        Some(rows)
    }
}

/// The places of a part of something that lies in several places.
fn part_of(places: &[Range<usize>], part: Range<usize>) -> Vec<Range<usize>> {
    let mut before = 0;
    let mut found = Vec::new();
    for place in places {
        let (from, to) = (part.start.max(before), part.end.min(before + place.len()));
        if from < to {
            found.push(place.start + from - before..place.start + to - before);
        }
        before += place.len();
    }
    found
}

/// The names of the columns, out of "CREATE TABLE name (…)".
fn columns(sql: &str) -> Option<Vec<String>> {
    let inside = sql.get(sql.find('(')? + 1..sql.rfind(')')?)?;
    let (mut depth, mut parts) = (0, vec![String::new()]);
    for letter in inside.chars() {
        match letter {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        parts.last_mut()?.push(letter);
    }
    let names = parts.iter().filter_map(|part| part.split_whitespace().next()).map(|name| name.trim_matches(['"', '`', '[', ']']));
    Some(names.filter(|name| !["PRIMARY", "UNIQUE", "CHECK", "FOREIGN", "CONSTRAINT"].iter().any(|word| name.starts_with(word))).map(str::to_owned).collect())
}

/// Nothing when the file is of another kind, damaged, or has no such table.
pub fn table(file: &[u8], name: &str) -> Option<Table> {
    let pages = Pages::new(file)?;
    // Each row is: kind, name, table, first page, SQL.
    let all = pages.rows(1)?;
    let (_, about) = all.iter().find(|(_, row)| row.len() == 5 && row[0].bytes == b"table" && row[1].text() == name)?;
    Some(Table { columns: columns(&about[4].text())?, rows: pages.rows(usize::try_from(about[3].number).ok()?)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_of_every_length_are_read() {
        assert_eq!(varint(&[0x05], 0), Some((5, 1)));
        assert_eq!(varint(&[0x81, 0x00], 0), Some((128, 2)));
        assert_eq!(varint(&[0xff; 9], 0), Some((-1, 9)));
        assert_eq!(varint(&[0x81], 0), None);
    }

    #[test]
    fn columns_are_named_as_in_the_file() {
        let sql = "CREATE TABLE logins (origin_url VARCHAR NOT NULL, \"a b\" INTEGER DEFAULT (1, 2), password_value BLOB,id INTEGER PRIMARY KEY AUTOINCREMENT, UNIQUE (origin_url, x))";
        assert_eq!(columns(sql).unwrap(), ["origin_url", "a", "password_value", "id"]);
    }

    #[test]
    fn a_part_can_lie_in_two_places() {
        assert_eq!(part_of(&[10..14, 50..60], 2..7), [12..14, 50..53]);
        assert_eq!(part_of(&[10..14, 50..60], 4..5), [50..51]);
    }

    #[test]
    fn a_damaged_file_is_nothing() {
        let good = include_bytes!("sample.db");
        assert_eq!(table(good, "logins").unwrap().rows.len(), 40);
        assert!(table(good, "others").is_none() && table(b"", "logins").is_none() && table(&good[..5000], "logins").is_none());
        // Whatever is in it, reading ends.
        for at in (0..good.len()).step_by(7) {
            for value in [0, 1, 0x7f, 0xff] {
                let mut bad = good.to_vec();
                bad[at] = value;
                table(&bad, "logins");
            }
        }
    }
}
