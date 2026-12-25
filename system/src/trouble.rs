//! What the journal knows about the services of the system: which of them stopped by themselves,
//! and what they wrote last. The keeper reads it for those who manage the computer. In the live
//! system everybody may read it.

use crate::run::{run, Answer};
use serde_json::{json, Value};

/// systemd writes this when the process of a service ends. See systemd.catalog, "Unit process exited".
const ENDED: &str = "MESSAGE_ID=98e322203f7a4ed290d09fe03c09fe15";
/// Signals that a program only gets when something in it went wrong. SIGKILL and SIGTERM come
/// from others, for example at shutdown or when the memory is full.
const FALLS: [(&str, &str); 7] =
    [("4", "ILL"), ("5", "TRAP"), ("6", "ABRT"), ("7", "BUS"), ("8", "FPE"), ("11", "SEGV"), ("31", "SYS")];
pub const LINES: usize = 60;

/// Only units of ours, and nothing that could be an option.
pub fn is_unit(name: &str) -> bool {
    name.starts_with("universal-os-") && name.ends_with(".service") && name.len() < 80 && name.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"-.@".contains(&letter))
}

/// [{ program, time, what }] of the last days, the oldest first.
pub fn services(days: u32) -> Answer<Value> {
    let since = format!("--since=-{days}d");
    let text = run("journalctl", &["_PID=1", ENDED, "--output=json", "--lines=200", "--quiet", "--no-pager", &since], 20)?;
    Ok(falls_in(&text).into())
}

fn falls_in(text: &str) -> Vec<Value> {
    let fall = |line: &str| {
        let entry: Value = serde_json::from_str(line).ok()?;
        let word = |key: &str| entry[key].as_str().unwrap_or_default();
        let (_, name) = FALLS.iter().find(|(number, name)| [*number, *name].contains(&word("EXIT_STATUS")))?;
        let is_fall = ["killed", "dumped"].contains(&word("EXIT_CODE")) && is_unit(word("UNIT"));
        let time = word("__REALTIME_TIMESTAMP").parse::<u64>().ok()? / 1_000_000;
        is_fall.then(|| json!({ "program": word("UNIT"), "time": time, "what": format!("The service was stopped by SIG{name}") }))
    };
    text.lines().filter_map(fall).collect()
}

/// What a service wrote last, until a moment when one is given.
pub fn lines(unit: &str, until: Option<u64>) -> Answer<Value> {
    if !is_unit(unit) {
        return Err("Unknown request".into());
    }
    read(&format!("--unit={unit}"), until).map(Value::from)
}

pub fn read(whose: &str, until: Option<u64>) -> Answer<String> {
    // What the program wrote and what systemd says about its end come a moment after each other.
    let until = until.map(|time| format!("--until=@{}", time.saturating_add(5)));
    let count = format!("--lines={LINES}");
    let mut args = vec![whose, "--output=cat", &count, "--quiet", "--no-pager"];
    args.extend(until.as_deref());
    run("journalctl", &args, 20)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_falls_of_our_services_count() {
        // As journalctl writes them, with fewer fields.
        let entry = |unit: &str, code: &str, status: &str| {
            json!({ "UNIT": unit, "EXIT_CODE": code, "EXIT_STATUS": status, "__REALTIME_TIMESTAMP": "1798239375746420", "MESSAGE": "Main process exited" }).to_string()
        };
        let text = [
            entry("universal-os-keeper.service", "killed", "6"),
            entry("universal-os-keeper.service", "killed", "9"),
            entry("universal-os-keeper.service", "exited", "6"),
            entry("cups.service", "dumped", "11"),
            entry("universal-os-user@1001.service", "dumped", "SEGV"),
            "{ half".to_owned(),
        ];
        let falls = falls_in(&text.join("\n"));
        assert_eq!(falls.len(), 2);
        assert_eq!(falls[0], json!({ "program": "universal-os-keeper.service", "time": 1798239375, "what": "The service was stopped by SIGABRT" }));
        assert_eq!(falls[1]["what"], "The service was stopped by SIGSEGV");
    }

    #[test]
    fn only_units_of_ours_are_read() {
        assert!(is_unit("universal-os-keeper.service") && is_unit("universal-os-user@1001.service"));
        for name in ["", "cups.service", "--file=/x.service", "universal-os-a b.service", "universal-os-*.service", "universal-os-x/../y.service"] {
            assert!(lines(name, None).is_err(), "{name}");
        }
    }
}
