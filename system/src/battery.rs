//! What a battery knows about itself, for System Settings. The menu bar has only its charge.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn read(place: &Path, name: &str) -> Option<String> {
    fs::read_to_string(place.join(name)).ok().map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

fn number(place: &Path, name: &str) -> Option<f64> {
    read(place, name)?.parse::<f64>().ok().map(f64::abs)
}

/// Some batteries count energy, and others charge. Both have a full, a design and a now, and a
/// flow that belongs to it.
fn facts(place: &Path) -> Value {
    let kind = if place.join("energy_full").exists() { "energy" } else { "charge" };
    let value = |end: &str| number(place, &format!("{kind}_{end}")).filter(|value| *value > 0.0);
    let (full, design, now) = (value("full"), value("full_design"), number(place, &format!("{kind}_now")));
    let volts = number(place, "voltage_now").map(|micro| micro / 1e6);
    let flow = number(place, if kind == "energy" { "power_now" } else { "current_now" }).filter(|flow| *flow > 0.0);
    let watts = if kind == "energy" { flow.map(|micro| micro / 1e6) } else { flow.zip(volts).map(|(micro, volts)| micro / 1e6 * volts) };
    let state = read(place, "status").unwrap_or_default();
    let left = match state.as_str() {
        "Discharging" => now,
        "Charging" => full.zip(now).map(|(full, now)| (full - now).max(0.0)),
        _ => None,
    };
    let minutes = left.zip(flow).map(|(left, flow)| (left / flow * 60.0).round()).filter(|minutes| *minutes < 2880.0);
    let whole = |micro: f64| if kind == "energy" { micro / 1e6 } else { micro / 1e6 * volts.unwrap_or(0.0) };
    json!({
        "name": read(place, "model_name"), "maker": read(place, "manufacturer"), "state": state,
        "charge": number(place, "capacity"), "minutes": minutes, "watts": watts.map(|watts| (watts * 10.0).round() / 10.0),
        // A new battery can hold a bit more than it was built for.
        "health": full.zip(design).map(|(full, design)| (full / design * 100.0).round().min(100.0)),
        "cycles": number(place, "cycle_count").filter(|count| *count > 0.0),
        "hours": full.map(|full| whole(full).round()).filter(|hours| *hours > 0.0),
    })
}

fn all(folder: &Path) -> Vec<Value> {
    let mut places: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    places.sort();
    // Mice and keyboards with a battery say "Device".
    places.retain(|place| read(place, "type").as_deref() == Some("Battery") && read(place, "scope").as_deref() != Some("Device"));
    places.iter().map(|place| facts(place)).collect()
}

/// Some laptops have two of them.
pub fn list() -> Value {
    all(Path::new("/sys/class/power_supply")).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply(name: &str, values: &[(&str, &str)]) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("universal-os-battery-{name}-{}", std::process::id()));
        let place = folder.join("BAT0");
        fs::create_dir_all(&place).unwrap();
        for (file, value) in values {
            fs::write(place.join(file), format!("{value}\n")).unwrap();
        }
        folder
    }

    #[test]
    fn health_and_time_come_from_energy() {
        let folder = supply("energy", &[
            ("type", "Battery"), ("status", "Discharging"), ("capacity", "80"), ("energy_full", "45000000"), ("energy_full_design", "50000000"),
            ("energy_now", "36000000"), ("power_now", "12000000"), ("cycle_count", "312"),
        ]);
        let one = &all(&folder)[0];
        assert_eq!((&one["health"], &one["minutes"], &one["watts"], &one["cycles"], &one["hours"]), (&json!(90.0), &json!(180.0), &json!(12.0), &json!(312.0), &json!(45.0)));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn health_and_time_come_from_charge() {
        let folder = supply("charge", &[
            ("type", "Battery"), ("status", "Charging"), ("charge_full", "4000000"), ("charge_full_design", "3900000"), ("charge_now", "3000000"),
            ("current_now", "-2000000"), ("voltage_now", "11000000"), ("cycle_count", "0"),
        ]);
        let one = &all(&folder)[0];
        assert_eq!((&one["health"], &one["minutes"], &one["watts"], &one["cycles"]), (&json!(100.0), &json!(30.0), &json!(22.0), &Value::Null));
        fs::remove_dir_all(folder).unwrap();
    }
}
