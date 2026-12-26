//! Reads DER, the way in which certificates and signatures are written: a type, a length, and what
//! is inside. Everything here comes from files of anybody, so each length is checked, nothing is
//! copied, and whoever reads goes only as deep as the format does.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<'a> {
    pub tag: u8,
    pub whole: &'a [u8],
    pub body: &'a [u8],
}

#[derive(Clone, Copy)]
pub struct Reader<'a>(pub &'a [u8]);

pub const NUMBER: u8 = 0x02;
pub const BITS: u8 = 0x03;
pub const BYTES: u8 = 0x04;
pub const OID: u8 = 0x06;
pub const SHORT_TIME: u8 = 0x17;
pub const TIME: u8 = 0x18;
pub const LIST: u8 = 0x30;
pub const SET: u8 = 0x31;

/// The types that are named by their number and not by their kind: [0] and so on.
pub const fn part(number: u8) -> u8 {
    0xA0 | number
}

impl<'a> Iterator for Reader<'a> {
    type Item = Item<'a>;

    /// The next item. Ends at the first one that makes no sense.
    fn next(&mut self) -> Option<Item<'a>> {
        let all = self.0;
        let (tag, first) = (*all.first()?, usize::from(*all.get(1)?));
        // Types with longer names do not occur in what is read here.
        if tag & 0x1F == 0x1F {
            return None;
        }
        let (start, size) = if first < 0x80 {
            (2, first)
        } else {
            let count = first & 0x7F;
            if !(1..=4).contains(&count) {
                return None;
            }
            (2 + count, all.get(2..2 + count)?.iter().fold(0, |size, byte| size << 8 | usize::from(*byte)))
        };
        let end = start.checked_add(size)?;
        let item = Item { tag, whole: all.get(..end)?, body: &all[start..end] };
        self.0 = &all[end..];
        Some(item)
    }
}

impl<'a> Reader<'a> {
    /// The next item, when it has this type. Another one stays where it is.
    pub fn one(&mut self, tag: u8) -> Option<Item<'a>> {
        let mut ahead = *self;
        let item = ahead.next().filter(|item| item.tag == tag)?;
        *self = ahead;
        Some(item)
    }
}

impl<'a> Item<'a> {
    pub fn inside(&self) -> Reader<'a> {
        Reader(self.body)
    }
}

/// The only item in here, and it is a list.
pub fn list(bytes: &[u8]) -> Option<Reader<'_>> {
    Reader(bytes).one(LIST).map(|item| item.inside())
}

/// Writes an item, for the tests and for what has to be looked at in another way than it came.
pub fn write(tag: u8, body: &[u8]) -> Vec<u8> {
    let size = body.len();
    let mut out = vec![tag];
    if size < 0x80 {
        out.push(size as u8);
    } else {
        let bytes = (size as u32).to_be_bytes();
        let from = bytes.iter().position(|byte| *byte != 0).unwrap_or(3);
        out.push(0x80 | (4 - from) as u8);
        out.extend(&bytes[from..]);
    }
    out.extend(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_read_and_written() {
        for size in [0, 5, 127, 128, 255, 256, 70_000] {
            let bytes = write(LIST, &vec![7; size]);
            let item = Reader(&bytes).next().unwrap();
            assert_eq!((item.tag, item.body.len(), item.whole.len()), (LIST, size, bytes.len()));
            assert_eq!(Reader(&bytes[..bytes.len() - 1]).next(), None);
        }
    }

    #[test]
    fn odd_lengths_are_refused() {
        for bytes in [&[][..], &[0x30], &[0x30, 0x80, 0, 0], &[0x30, 0x85, 1, 1, 1, 1, 1], &[0x30, 0x84, 0xFF, 0xFF, 0xFF, 0xFF], &[0x1F, 1, 1]] {
            assert_eq!(Reader(bytes).next(), None, "{bytes:?}");
        }
        let mut two = Reader(&[2, 1, 9, 4, 0]);
        assert_eq!(two.one(BYTES), None);
        assert_eq!((two.one(NUMBER).unwrap().body, two.one(BYTES).unwrap().body.len(), two.next()), (&[9u8][..], 0, None));
    }
}
