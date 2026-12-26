//! The pictures that the map is made of, from openstreetmap.org. They stay on the disk for some
//! weeks, as their rules ask, so that a place that was seen once is there without the network too.

use crate::files::{base64, home, why};
use crate::run::{words_of, Answer};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Nobody needs more in one step: a large screen shows about 50.
const MOST: usize = 24;
const DEEPEST: u64 = 19;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// So long a picture counts as new.
const FRESH: Duration = Duration::from_secs(14 * 24 * 60 * 60);
const KEPT: Duration = Duration::from_secs(60 * 24 * 60 * 60);
const SPACE: u64 = 150_000_000;

pub fn call(name: &str, args: &[Value]) -> Answer<Value> {
    match name {
        "maps.tiles" => {
            let wanted = args.first().and_then(Value::as_array).ok_or("Unknown request")?;
            if wanted.len() > MOST {
                return Err("There are too many items at the same time".into());
            }
            let places = wanted.iter().map(|one| place(one).ok_or("This place does not exist on the map".to_owned())).collect::<Answer<Vec<_>>>()?;
            tiles(&store(), &places)
        }
        "maps.tidy" => {
            tidy(&store(), SystemTime::now(), SPACE);
            Ok(Value::Null)
        }
        _ => Err(format!("Unknown request: {name}")),
    }
}

fn store() -> PathBuf {
    home().join(".cache/universal-os/maps")
}

/// [zoom, column, row], only where the map has a picture.
fn place(value: &Value) -> Option<[u64; 3]> {
    let parts = value.as_array().filter(|parts| parts.len() == 3)?;
    let [zoom, column, row] = [parts[0].as_u64()?, parts[1].as_u64()?, parts[2].as_u64()?];
    let most = 1u64 << zoom.min(DEEPEST);
    (zoom <= DEEPEST && column < most && row < most).then_some([zoom, column, row])
}

fn file_of(store: &Path, [zoom, column, row]: [u64; 3]) -> PathBuf {
    store.join(format!("{zoom}-{column}-{row}.png"))
}

fn is_fresh(file: &Path) -> bool {
    let time = file.metadata().and_then(|about| about.modified());
    time.is_ok_and(|time| time.elapsed().unwrap_or_default() < FRESH)
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
}

/// The pictures in the order of the places. One that cannot be had is null.
fn tiles(store: &Path, places: &[[u64; 3]]) -> Answer<Value> {
    fs::create_dir_all(store).map_err(why)?;
    let missing: Vec<_> = places.iter().filter(|place| !is_fresh(&file_of(store, **place))).copied().collect();
    if !missing.is_empty() {
        get(store, &missing);
    }
    let read = |place: &[u64; 3]| fs::read(file_of(store, *place)).ok().filter(|bytes| is_png(bytes));
    Ok(places.iter().map(|place| read(place).map_or(Value::Null, |bytes| base64(&bytes).into())).collect())
}

/// One program gets all of them over one connection. An old picture stays when no new one comes.
fn get(store: &Path, places: &[[u64; 3]]) {
    let part = |place| file_of(store, place).with_extension(format!("{}.part", std::process::id()));
    let mut args: Vec<String> = [
        "--silent", "--fail", "--proto", "=https", "--max-time", "15", "--max-filesize", "1000000", "--parallel",
        "--parallel-max", "4", "--user-agent", "UniversalOS/0.1",
    ].map(str::to_owned).into();
    for place in places {
        let [zoom, column, row] = place;
        args.push("--output".into());
        args.push(part(*place).to_string_lossy().into_owned());
        args.push(format!("https://tile.openstreetmap.org/{zoom}/{column}/{row}.png"));
    }
    words_of("curl", &args.iter().map(String::as_str).collect::<Vec<_>>(), 20);
    for place in places {
        let part = part(*place);
        let is_good = fs::read(&part).is_ok_and(|bytes| is_png(&bytes));
        if !is_good || fs::rename(&part, file_of(store, *place)).is_err() {
            let _ = fs::remove_file(&part);
        }
    }
}

/// Takes away what is old, and then the oldest until the rest is small enough.
fn tidy(store: &Path, now: SystemTime, space: u64) {
    let Ok(entries) = fs::read_dir(store) else { return };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let about = entry.metadata().ok().filter(|about| about.is_file())?;
            Some((about.modified().ok()?, about.len(), entry.path()))
        })
        .collect();
    files.sort_by_key(|(time, ..)| std::cmp::Reverse(*time));
    let mut sum = 0;
    for (time, bytes, path) in files {
        sum += bytes;
        let age = now.duration_since(time).unwrap_or_default();
        let is_left_over = path.extension().is_some_and(|end| end == "part") && age > DAY;
        if age > KEPT || sum > space || is_left_over {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_places_on_the_map_are_asked_for() {
        assert_eq!(place(&json!([12, 2400, 1690])), Some([12, 2400, 1690]));
        assert_eq!(place(&json!([0, 0, 0])), Some([0, 0, 0]));
        for wrong in [json!([0, 1, 0]), json!([20, 0, 0]), json!([2, 4, 0]), json!([2, -1, 0]), json!([2, 1]), json!("2/1/1"), json!([2.5, 1, 1])] {
            assert_eq!(place(&wrong), None, "{wrong}");
        }
        assert!(call("maps.tiles", &[json!(vec![json!([0, 0, 0]); 25])]).is_err());
        assert!(call("maps.tiles", &[json!([[99, 0, 0]])]).is_err());
    }

    #[test]
    fn what_is_there_is_read_and_old_pictures_go() {
        let store = std::env::temp_dir().join(format!("maps-{}", std::process::id()));
        let _ = fs::remove_dir_all(&store);
        fs::create_dir_all(&store).unwrap();
        let write = |place, bytes: &[u8]| fs::write(file_of(&store, place), bytes).unwrap();
        write([1, 0, 0], b"\x89PNG\r\n\x1a\none");
        write([1, 1, 0], b"<html>");
        let found = tiles(&store, &[[1, 0, 0], [1, 1, 0]]).unwrap();
        assert!(found[0].is_string() && found[1].is_null());
        tidy(&store, SystemTime::now(), SPACE);
        assert_eq!(fs::read_dir(&store).unwrap().count(), 2);
        tidy(&store, SystemTime::now(), 0);
        assert_eq!(fs::read_dir(&store).unwrap().count(), 0);
        write([1, 0, 0], b"\x89PNG\r\n\x1a\none");
        tidy(&store, SystemTime::now() + KEPT + DAY, SPACE);
        assert_eq!(fs::read_dir(&store).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&store);
    }
}
