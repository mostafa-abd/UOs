//! Sets the clock on the board of the computer, so that it wakes for an alarm.

use crate::run::Answer;
use std::fs;

const CLOCK: &str = "/sys/class/rtc/rtc0/wakealarm";
/// An alarm rings within a week. More makes no sense here.
const MOST: u64 = 8 * 24 * 3600;

/// In seconds from now, because that clock may run in local time. 0 takes the time back.
fn words(seconds: u64) -> Answer<Vec<String>> {
    match seconds {
        0 => Ok(vec!["0".into()]),
        // The kernel refuses a new time while there is an old one.
        1..=MOST => Ok(vec!["0".into(), format!("+{seconds}")]),
        _ => Err("This time is too far in the future".into()),
    }
}

pub fn set(seconds: u64) -> Answer<()> {
    for word in words(seconds)? {
        fs::write(CLOCK, word).map_err(|error| format!("This computer cannot wake automatically: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_times_of_the_next_days_are_set() {
        assert_eq!(words(0).unwrap(), ["0"]);
        assert_eq!(words(90).unwrap(), ["0", "+90"]);
        assert!(words(MOST + 1).is_err());
    }
}
