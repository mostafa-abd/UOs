//! Turns the computer on by itself, by the small clock on its board, which also runs while the
//! computer is off. It knows only one moment, so the next one is set at every start and shutdown.

use crate::choices;
use crate::run::Answer;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

const ALARM: &str = "/sys/class/rtc/rtc0/wakealarm";
/// What the clock on the board shows. It runs in local time where Windows wants it so.
const CLOCK: &str = "/sys/class/rtc/rtc0/since_epoch";
const DAY: i64 = 86_400;

/// "07:30" as minutes after midnight.
fn minutes(time: &str) -> Option<i64> {
    let (hour, minute) = time.split_once(':')?;
    let (hour, minute): (i64, i64) = (hour.parse().ok()?, minute.parse().ok()?);
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some(hour * 60 + minute)
}

/// Days of the week, where 0 is Sunday. No day means every day.
fn days(list: &Value) -> Vec<i32> {
    let mut days: Vec<i32> = list.as_array().into_iter().flatten().filter_map(Value::as_i64).filter(|day| (0..7).contains(day)).map(|day| day as i32).collect();
    days.sort_unstable();
    days.dedup();
    if days.is_empty() { (0..7).collect() } else { days }
}

/// The next moment with this time, on one of these days, in the time of this place.
fn next(minutes: i64, days: &[i32], now: i64) -> Option<i64> {
    (0..8).find_map(|ahead| {
        let day = now + ahead * DAY;
        let mut parts = unsafe { std::mem::zeroed::<libc::tm>() };
        unsafe { libc::localtime_r(&day, &mut parts) };
        (parts.tm_hour, parts.tm_min, parts.tm_sec) = ((minutes / 60) as i32, (minutes % 60) as i32, 0);
        // The clocks may change between now and then.
        parts.tm_isdst = -1;
        let moment = unsafe { libc::mktime(&mut parts) };
        (moment > now + 60 && days.contains(&parts.tm_wday)).then_some(moment)
    })
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
}

pub fn state(choices: &Value) -> Value {
    let wake = &choices["wake"];
    let at = wake["time"].as_str().and_then(minutes).and_then(|minutes| next(minutes, &days(&wake["days"]), now()));
    // Some clocks only take a moment within the next day. Then the shutdown before that sets it.
    let is_set = fs::read_to_string(ALARM).is_ok_and(|text| !text.trim().is_empty());
    json!({ "can": Path::new(ALARM).exists(), "time": wake["time"], "days": wake["days"], "next": at, "set": is_set })
}

/// Null in the file means no alarm, and a new one is only taken when the old one is gone.
fn write(alarm: i64) -> std::io::Result<()> {
    fs::write(ALARM, "0")?;
    if alarm > 0 { fs::write(ALARM, alarm.to_string()) } else { Ok(()) }
}

pub fn arm(choices: &Value) {
    let wake = &choices["wake"];
    let Some(moment) = wake["time"].as_str().and_then(minutes).and_then(|minutes| next(minutes, &days(&wake["days"]), now())) else { return };
    let clock = fs::read_to_string(CLOCK).ok().and_then(|text| text.trim().parse::<i64>().ok()).unwrap_or_else(now);
    if let Err(error) = write(clock + moment - now()) {
        eprintln!("The computer will not turn on by itself: {error}");
    }
}

pub fn set(time: &str, list: &Value) -> Answer<()> {
    if !Path::new(ALARM).exists() {
        return Err("The clock of this computer cannot turn it on".into());
    }
    if time.is_empty() {
        let _ = write(0);
        return choices::keep("wake", Value::Null);
    }
    minutes(time).ok_or("This is not a valid time")?;
    choices::keep("wake", json!({ "time": time, "days": days(list) }))?;
    arm(&choices::read());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_days_are_checked() {
        assert_eq!(minutes("07:30"), Some(450));
        assert!(minutes("24:00").is_none() && minutes("7").is_none() && minutes("-1:10").is_none());
        assert_eq!(days(&json!([5, 1, 1, 9])), [1, 5]);
        assert_eq!(days(&Value::Null).len(), 7);
    }

    #[test]
    fn the_next_moment_is_found() {
        let now = 1_790_000_000;
        let every = next(450, &days(&Value::Null), now).unwrap();
        assert!(every > now && every - now <= DAY + 7200);
        let mut parts = unsafe { std::mem::zeroed::<libc::tm>() };
        unsafe { libc::localtime_r(&every, &mut parts) };
        assert_eq!((parts.tm_hour, parts.tm_min), (7, 30));
        let day = (parts.tm_wday + 3) % 7;
        let later = next(450, &[day], now).unwrap();
        unsafe { libc::localtime_r(&later, &mut parts) };
        assert_eq!(parts.tm_wday, day);
        assert!(later - now <= 8 * DAY);
    }
}
