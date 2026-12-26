//! How fast the computer may be, and how full its battery gets. The kernel offers this in files,
//! and each computer has other ones. What a computer does not have is not offered.

use crate::choices;
use crate::run::Answer;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const PROFILE: &str = "sys/firmware/acpi/platform_profile";

fn read(file: &Path) -> Option<String> {
    fs::read_to_string(file).ok().map(|text| text.trim().to_owned())
}

fn write(file: &Path, value: &str) -> bool {
    let result = fs::write(file, value);
    if let Err(error) = &result {
        eprintln!("{}: {error}", file.display());
    }
    result.is_ok()
}

fn inside(folder: PathBuf, start: &str) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut all: Vec<PathBuf> = entries.filter(|path| path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with(start))).collect();
    all.sort();
    all
}

/// The first word that is in the list of the kernel.
fn pick<'a>(wanted: &[&'a str], offered: &str) -> Option<&'a str> {
    wanted.iter().find(|word| offered.split_whitespace().any(|other| other == **word)).copied()
}

/// What to write where. An empty list means that this computer has nothing to choose.
fn plan(root: &Path, mode: &str) -> Vec<(PathBuf, &'static str)> {
    let way = ["saver", "balanced", "fast"].iter().position(|other| *other == mode).unwrap_or(1);
    let mut plan = Vec::new();
    // Fans and the whole board. Its maker decides what the words mean.
    if let Some(offered) = read(&root.join(format!("{PROFILE}_choices"))) {
        let words: [&[&str]; 3] = [&["low-power", "quiet", "cool"], &["balanced"], &["performance", "balanced-performance"]];
        plan.extend(pick(words[way], &offered).map(|word| (root.join(PROFILE), word)));
    }
    for policy in inside(root.join("sys/devices/system/cpu/cpufreq"), "policy") {
        if let Some(offered) = read(&policy.join("energy_performance_available_preferences")) {
            let words: [&[&str]; 3] = [&["power", "balance_power"], &["balance_performance", "default"], &["performance"]];
            // This word cannot be changed while the plain governor runs at full speed.
            plan.extend(pick(&["powersave"], &read(&policy.join("scaling_available_governors")).unwrap_or_default()).map(|word| (policy.join("scaling_governor"), word)));
            plan.extend(pick(words[way], &offered).map(|word| (policy.join("energy_performance_preference"), word)));
        } else if let Some(offered) = read(&policy.join("scaling_available_governors")) {
            let words: [&[&str]; 3] = [&["powersave"], &["schedutil", "ondemand", "conservative"], &["performance"]];
            plan.extend(pick(words[way], &offered).map(|word| (policy.join("scaling_governor"), word)));
        }
    }
    // The short time above the normal speed costs the most.
    for (file, off, on) in [("intel_pstate/no_turbo", "1", "0"), ("cpufreq/boost", "0", "1")] {
        let file = root.join("sys/devices/system/cpu").join(file);
        if file.exists() {
            plan.push((file, if mode == "saver" { off } else { on }));
        }
    }
    plan
}

fn limits(root: &Path) -> Vec<PathBuf> {
    inside(root.join("sys/class/power_supply"), "").into_iter().map(|supply| supply.join("charge_control_end_threshold")).filter(|file| file.exists()).collect()
}

fn mode(choices: &Value) -> &str {
    choices["energy"].as_str().filter(|mode| ["saver", "fast"].contains(mode)).unwrap_or("balanced")
}

pub fn state(choices: &Value) -> Value {
    let root = Path::new("/");
    let most = limits(root).first().and_then(|file| read(file)?.parse::<u64>().ok());
    json!({ "mode": mode(choices), "can": !plan(root, "saver").is_empty(), "canLimit": most.is_some(), "most": most })
}

fn apply(mode: &str) -> bool {
    let mut worked = false;
    for (file, value) in plan(Path::new("/"), mode) {
        worked |= read(&file).as_deref() == Some(value) || write(&file, value);
    }
    worked
}

pub fn set_mode(mode: &str) -> Answer<()> {
    if !["saver", "balanced", "fast"].contains(&mode) {
        return Err("Unknown request".into());
    }
    if !apply(mode) {
        return Err("This computer controls its speed itself".into());
    }
    choices::keep("energy", if mode == "balanced" { Value::Null } else { mode.into() })
}

pub fn set_limit(most: u64) -> Answer<()> {
    if !(50..=100).contains(&most) {
        return Err("Unknown request".into());
    }
    let files = limits(Path::new("/"));
    if files.is_empty() {
        return Err("The battery of this computer cannot stop charging earlier".into());
    }
    // Some computers know only a few steps, and say so when another number is written.
    if !files.iter().fold(false, |worked, file| write(file, &most.to_string()) || worked) {
        return Err("This computer did not accept the limit".into());
    }
    choices::keep("charge", if most == 100 { Value::Null } else { most.into() })
}

/// After a start the computer has forgotten all of it.
pub fn begin(choices: &Value) {
    if mode(choices) != "balanced" {
        apply(mode(choices));
    }
    if let Some(most) = choices["charge"].as_u64().filter(|most| (50..100).contains(most)) {
        limits(Path::new("/")).iter().for_each(|file| {
            write(file, &most.to_string());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_computer_offers_is_written() {
        let root = std::env::temp_dir().join(format!("uos-energy-{}", std::process::id()));
        let file = |name: &str, text: &str| {
            let file = root.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        assert!(plan(&root, "saver").is_empty());
        file("sys/firmware/acpi/platform_profile_choices", "quiet balanced performance\n");
        let cpu = "sys/devices/system/cpu/cpufreq/policy0";
        file(&format!("{cpu}/energy_performance_available_preferences"), "default performance balance_performance balance_power power \n");
        file(&format!("{cpu}/scaling_available_governors"), "performance powersave\n");
        file("sys/devices/system/cpu/intel_pstate/no_turbo", "0\n");
        let words = |mode: &str| plan(&root, mode).into_iter().map(|(_, word)| word).collect::<Vec<_>>();
        assert_eq!(words("saver"), ["quiet", "powersave", "power", "1"]);
        assert_eq!(words("balanced"), ["balanced", "powersave", "balance_performance", "0"]);
        assert_eq!(words("fast"), ["performance", "powersave", "performance", "0"]);
        fs::remove_file(root.join(cpu).join("energy_performance_available_preferences")).unwrap();
        file(&format!("{cpu}/scaling_available_governors"), "performance schedutil\n");
        assert_eq!(words("saver"), ["quiet", "1"]);
        assert_eq!(words("balanced"), ["balanced", "schedutil", "0"]);
        fs::remove_dir_all(root).unwrap();
    }
}
