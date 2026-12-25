//! AES, the way in which Brave and rclone close what they save. ring only has the kinds that
//! also notice changes, and both programs use older ones. Checked with the examples of its makers.

const fn double(value: u8) -> u8 {
    (value << 1) ^ (if value & 0x80 != 0 { 0x1b } else { 0 })
}

const fn times(mut value: u8, mut factor: u8) -> u8 {
    let mut sum = 0;
    while factor != 0 {
        if factor & 1 != 0 {
            sum ^= value;
        }
        value = double(value);
        factor >>= 1;
    }
    sum
}

/// The table in which every byte becomes another one, and the way back.
const TABLES: ([u8; 256], [u8; 256]) = {
    let (mut there, mut back) = ([0; 256], [0; 256]);
    // `p` goes through all bytes but 0, and `q` is always its inverse.
    let (mut p, mut q) = (1u8, 1u8);
    loop {
        p = p ^ double(p);
        q ^= q << 1;
        q ^= q << 2;
        q ^= q << 4;
        if q & 0x80 != 0 {
            q ^= 0x09;
        }
        let new = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4) ^ 0x63;
        there[p as usize] = new;
        back[new as usize] = p;
        if p == 1 {
            break;
        }
    }
    there[0] = 0x63;
    back[0x63] = 0;
    (there, back)
};

pub type Block = [u8; 16];

pub struct Aes(Vec<Block>);

impl Aes {
    /// A key of 16 or 32 bytes.
    pub fn new(key: &[u8]) -> Self {
        let size = key.len() / 4;
        let mut words: Vec<[u8; 4]> = key.chunks_exact(4).map(|word| [word[0], word[1], word[2], word[3]]).collect();
        let mut round = 1;
        for at in size..4 * (size + 7) {
            let mut word = words[at - 1];
            if at % size == 0 {
                word.rotate_left(1);
                word = word.map(|byte| TABLES.0[byte as usize]);
                word[0] ^= round;
                round = double(round);
            } else if size > 6 && at % size == 4 {
                word = word.map(|byte| TABLES.0[byte as usize]);
            }
            let before = words[at - size];
            words.push(std::array::from_fn(|index| word[index] ^ before[index]));
        }
        Self(words.chunks_exact(4).map(|four| std::array::from_fn(|index| four[index / 4][index % 4])).collect())
    }

    fn add(&self, block: &mut Block, round: usize) {
        block.iter_mut().zip(self.0[round]).for_each(|(byte, key)| *byte ^= key);
    }

    fn mix(block: &mut Block, factors: [u8; 4]) {
        for column in block.chunks_exact_mut(4) {
            let old = [column[0], column[1], column[2], column[3]];
            for (row, byte) in column.iter_mut().enumerate() {
                *byte = (0..4).fold(0, |sum, at| sum ^ times(old[at], factors[(at + 4 - row) % 4]));
            }
        }
    }

    pub fn close(&self, block: &mut Block) {
        let last = self.0.len() - 1;
        self.add(block, 0);
        for round in 1..=last {
            let old = block.map(|byte| TABLES.0[byte as usize]);
            *block = std::array::from_fn(|at| old[(at + 4 * (at % 4)) % 16]);
            if round < last {
                Self::mix(block, [2, 3, 1, 1]);
            }
            self.add(block, round);
        }
    }

    pub fn open(&self, block: &mut Block) {
        let last = self.0.len() - 1;
        for round in (1..=last).rev() {
            self.add(block, round);
            if round < last {
                Self::mix(block, [14, 11, 13, 9]);
            }
            let old = *block;
            *block = std::array::from_fn(|at| TABLES.1[old[(at + 12 * (at % 4)) % 16] as usize]);
        }
        self.add(block, 0);
    }

    /// Block after block, each one mixed with the one before (CBC). The last one is filled up.
    pub fn close_text(&self, start: Block, text: &[u8]) -> Vec<u8> {
        let missing = 16 - text.len() % 16;
        let mut all = text.to_vec();
        all.resize(text.len() + missing, missing as u8);
        let mut before = start;
        for part in all.chunks_exact_mut(16) {
            let mut block: Block = std::array::from_fn(|at| part[at] ^ before[at]);
            self.close(&mut block);
            part.copy_from_slice(&block);
            before = block;
        }
        all
    }

    /// Nothing when it was closed with another key.
    pub fn open_text(&self, start: Block, closed: &[u8]) -> Option<Vec<u8>> {
        if closed.is_empty() || closed.len() % 16 != 0 {
            return None;
        }
        let (mut all, mut before) = (Vec::with_capacity(closed.len()), start);
        for part in closed.chunks_exact(16) {
            let now: Block = part.try_into().ok()?;
            let mut block = now;
            self.open(&mut block);
            all.extend(block.iter().zip(before).map(|(byte, old)| byte ^ old));
            before = now;
        }
        let filled = usize::from(*all.last()?);
        let text = all.len().checked_sub(filled).filter(|_| (1..=16).contains(&filled))?;
        all[text..].iter().all(|byte| usize::from(*byte) == filled).then(|| all[..text].to_vec())
    }

    /// A stream made of a number that counts up (CTR). It closes and opens.
    pub fn stream(&self, start: Block, text: &[u8]) -> Vec<u8> {
        let mut count = u128::from_be_bytes(start);
        let mut all = Vec::with_capacity(text.len());
        for part in text.chunks(16) {
            let mut block = count.to_be_bytes();
            self.close(&mut block);
            all.extend(part.iter().zip(block).map(|(byte, key)| byte ^ key));
            count = count.wrapping_add(1);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_does_what_the_standard_says() {
        // FIPS 197, C.1 and C.3.
        let text: Block = std::array::from_fn(|at| (at * 0x11) as u8);
        let key: Vec<u8> = (0..32).collect();
        for (size, closed) in [(16, 0x69c4e0d86a7b0430d8cdb78070b4c55a_u128), (32, 0x8ea2b7ca516745bfeafc49904b496089)] {
            let aes = Aes::new(&key[..size]);
            let mut block = text;
            aes.close(&mut block);
            assert_eq!(u128::from_be_bytes(block), closed);
            aes.open(&mut block);
            assert_eq!(block, text);
        }
    }

    #[test]
    fn texts_of_every_length_come_back() {
        let aes = Aes::new(b"0123456789abcdef");
        for length in 0..50 {
            let text: Vec<u8> = (0..length).collect();
            let closed = aes.close_text([b' '; 16], &text);
            assert_eq!(aes.open_text([b' '; 16], &closed).unwrap(), text);
            assert_eq!(aes.stream([7; 16], &aes.stream([7; 16], &text)), text);
        }
        assert!(aes.open_text([0; 16], &[1; 15]).is_none() && aes.open_text([0; 16], &[]).is_none());
        assert!(Aes::new(b"another key 1234").open_text([b' '; 16], &aes.close_text([b' '; 16], b"text")).is_none());
    }
}
