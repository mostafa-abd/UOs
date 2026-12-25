//! What a PIN may look like. The locked screen says it at once, and the keeper decides it.

const LENGTH: std::ops::RangeInclusive<usize> = 4..=12;

pub fn looks_like_one(text: &str) -> bool {
    LENGTH.contains(&text.len()) && text.bytes().all(|letter| letter.is_ascii_digit())
}

/// The same digit again and again, or digits in their order: what everybody tries first.
fn is_simple(pin: &str) -> bool {
    let steps: Vec<i16> = pin.as_bytes().windows(2).map(|pair| i16::from(pair[1]) - i16::from(pair[0])).collect();
    let is_half_twice = pin.len() % 2 == 0 && pin[..pin.len() / 2] == pin[pin.len() / 2..];
    is_half_twice || [-1, 0, 1].iter().any(|step| steps.iter().all(|other| other == step))
}

/// Why this cannot be a new PIN.
pub fn problem(pin: &str) -> Option<String> {
    if !looks_like_one(pin) {
        return Some("A PIN has 4 to 12 digits".into());
    }
    is_simple(pin).then(|| "This PIN is too easy to guess. Choose another one".into())
}
