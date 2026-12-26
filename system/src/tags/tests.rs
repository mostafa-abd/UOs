use super::*;
use crate::{carry, disks, files};

/// A folder that the page knows as an open disk: its place, and the beginning of its paths.
fn disk(name: &str) -> (PathBuf, String) {
    let folder = std::env::temp_dir().canonicalize().unwrap().join(format!("uos-tags-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let top = format!("/disk:{}", disks::tests::pretend(folder.clone()));
    (folder, top)
}

fn marks(names: Option<&str>, label: Option<&str>, seen: Option<&str>) -> Marks {
    let own = |text: Option<&str>| text.map(str::to_owned);
    Marks { names: own(names), label: own(label), seen: own(seen) }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn labels_of_older_versions_count() {
    let mut book = Book::first();
    book.save("", "Work", "gray").unwrap();
    let ids = |names, label, seen| book.ids(&marks(names, label, seen));
    assert_eq!(ids(None, Some("red"), None), ["red"], "nobody has to do anything for that");
    assert_eq!(book.marks(&words(&["own1", "blue", "red"])).unwrap(), marks(Some("Work,Blue,Red"), Some("blue"), Some("blue")));
    assert_eq!(ids(Some("Work,Blue,Red"), Some("blue"), Some("blue")), ["own1", "blue", "red"]);
    // The older version took the blue label away, or made it green, and the other tags stay.
    assert_eq!(ids(Some("Work,Blue,Red"), None, Some("blue")), ["own1", "red"]);
    assert_eq!(ids(Some("Work,Blue,Red"), Some("green"), Some("blue")), ["green", "own1", "red"]);
    // It gave a label to something that had none.
    assert_eq!(book.marks(&words(&["own1"])).unwrap(), marks(Some("Work"), None, Some("-")));
    assert_eq!(ids(Some("Work"), Some("red"), Some("-")), ["red", "own1"]);
    assert_eq!(ids(None, Some("nonsense"), None), Vec::<String>::new());
}

#[test]
fn other_desktops_are_understood() {
    let mut book = Book::first();
    book.save("", "Work", "gray").unwrap();
    assert_eq!(book.ids(&marks(Some("work, Urgent,,Red,Work"), None, None)), ["own1", "=Urgent", "red"]);
    // A tag that was taken away there is gone, although our own notes still have it.
    assert_eq!(book.ids(&marks(Some("Work"), Some("red"), Some("red"))), ["own1"]);
    assert_eq!(book.marks(&words(&["=Urgent"])).unwrap().names.as_deref(), Some("Urgent"));
    book.save("", "urgent", "red").unwrap();
    assert_eq!(book.ids(&marks(Some("Urgent"), None, None)), ["own2"], "now this computer knows it");
    assert!(book.marks(&words(&["own9"])).is_err() && book.marks(&words(&["=a,b"])).is_err());
}

#[test]
fn a_new_name_counts_everywhere_at_once() {
    let mut book = Book::first();
    let old = marks(Some("Red"), Some("red"), Some("red"));
    book.save("red", "Work", "blue").unwrap();
    assert_eq!(book.ids(&old), ["red"], "also where the old name is still written");
    assert_eq!(book.marks(&words(&["red"])).unwrap(), marks(Some("Work"), Some("red"), Some("red")));
    assert!(book.save("", "work ", "red").is_err() && book.save("blue", "WORK", "blue").is_err());
    book.remove("red").unwrap();
    assert_eq!(book.ids(&old), Vec::<String>::new());
    assert_eq!(book.ids(&marks(Some("Work,Blue"), Some("red"), Some("red"))), ["blue"]);
    assert_eq!(Book::read(&book.write()), Some(Book { turn: 0, ..book.clone() }));
    // Somebody makes it again. It is the label of older versions again too.
    assert!(book.was_used("", "Red"));
    book.save("", "Red", "red").unwrap();
    assert_eq!(book.ids(&old), ["red"]);
    for bad in ["", "  ", "a,b", "=a", "a\nb", &"x".repeat(41)] {
        assert!(book.save("", bad, "red").is_err(), "{bad:?}");
    }
    assert!(book.save("", "Good", "pink").is_err());
}

#[test]
fn tags_lie_at_the_file() {
    let (folder, top) = disk("own");
    let (file, path) = (folder.join("a.txt"), format!("{top}/a.txt"));
    fs::write(&file, "x").unwrap();
    if !attributes::has_place(&file) {
        return;
    }
    attributes::write(&file, LABEL, "green").unwrap();
    assert_eq!(files::list(&top, false).unwrap()[0]["tags"], json!(["green"]));
    assert_eq!(set(&path, &json!(["green", "red", "=Someone else", "red"])).unwrap(), json!({ "apart": false }));
    assert_eq!(attributes::read(&file, NAMES).as_deref(), Some("Green,Red,Someone else"));
    assert_eq!(attributes::read(&file, LABEL).as_deref(), Some("green"));
    let copy = files::duplicate(&path).unwrap();
    assert_eq!(of(&folder.join(copy.as_str().unwrap())), ["green", "red", "=Someone else"]);
    assert!(has_all(&file, &words(&["red", "green"])) && !has_all(&file, &words(&["red", "blue"])));
    // A file that may not be written has tags too.
    fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o400)).unwrap();
    set(&path, &json!([])).unwrap();
    assert_eq!(Marks::read(&file), Marks::default(), "nothing is left at the file");
    assert!(set(&path, &json!("red")).is_err() && set(&path, &json!(["../x"])).is_err());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_disk_without_a_place_loses_no_tag() {
    let ((bare, top), (good, other)) = (disk("bare"), disk("good"));
    apart::tests::pretend(&bare);
    fs::create_dir(bare.join("Trip")).unwrap();
    fs::write(bare.join("Trip/a.jpg"), "x").unwrap();
    let path = format!("{top}/Trip/a.jpg");
    assert_eq!(set(&path, &json!(["blue", "red"])).unwrap(), json!({ "apart": true }));
    assert_eq!(of(&bare.join("Trip/a.jpg")), ["blue", "red"]);
    assert_eq!(attributes::read(&bare.join("Trip/a.jpg"), NAMES), None);
    // Another name for it and for the folder around it.
    files::rename(&path, "b.jpg").unwrap();
    files::rename(&format!("{top}/Trip"), "Sea").unwrap();
    assert_eq!(files::list(&format!("{top}/Sea"), false).unwrap()[0]["tags"], json!(["blue", "red"]));
    // To another disk and back.
    carry::copy_new(&bare.join("Sea"), &good.join("Sea")).unwrap();
    assert_eq!(of(&good.join("Sea/b.jpg")), ["blue", "red"]);
    carry::remove_copied(&bare.join("Sea"), &good.join("Sea")).unwrap();
    fs::create_dir(bare.join("Sea")).unwrap();
    fs::write(bare.join("Sea/b.jpg"), "another").unwrap();
    assert!(of(&bare.join("Sea/b.jpg")).is_empty(), "a new file has none");
    files::copy(&format!("{other}/Sea/b.jpg"), &format!("{top}/Sea")).unwrap();
    assert_eq!(of(&bare.join("Sea/b 2.jpg")), ["blue", "red"]);
    // Through the Trash of the disk.
    let kept = files::throw_away(&format!("{top}/Sea/b 2.jpg")).unwrap();
    files::put_back(kept["name"].as_str().unwrap(), kept["disk"].as_u64()).unwrap();
    assert_eq!(of(&bare.join("Sea/b 2.jpg")), ["blue", "red"]);
    apart::flush();
    assert!(fs::read_to_string(ours().join("disk-tags.json")).unwrap().contains("Sea/b 2.jpg"));
    files::remove(&bare.join("Sea")).unwrap();
    assert!(apart::get(&bare.join("Sea/b 2.jpg"), |_| false).is_none());
    fs::remove_dir_all(bare).unwrap();
    fs::remove_dir_all(good).unwrap();
}

#[test]
fn old_names_are_written_again() {
    let (folder, top) = disk("walk");
    fs::create_dir(folder.join("deep")).unwrap();
    fs::write(folder.join("deep/a.txt"), "x").unwrap();
    if !attributes::has_place(&folder) {
        return;
    }
    let made = |all: Value, name: &str| all.as_array().unwrap().iter().find(|tag| tag["name"] == name).unwrap()["id"].as_str().unwrap().to_owned();
    let id = made(save("", "Walk one", "gray").unwrap(), "Walk one");
    set(&format!("{top}/deep/a.txt"), &json!([id, "blue"])).unwrap();
    let names = || attributes::read(&folder.join("deep/a.txt"), NAMES);
    assert_eq!(names().as_deref(), Some("Walk one,Blue"));
    change(|book| book.save(&id, "Walk two", "red")).unwrap();
    walk(&folder);
    assert_eq!(names().as_deref(), Some("Walk two,Blue"));
    change(|book| book.remove(&id)).unwrap();
    assert_eq!(of(&folder.join("deep/a.txt")), ["blue"], "at once");
    walk(&folder);
    assert_eq!(names().as_deref(), Some("Blue"));
    assert!(ours().join("tags.json").is_file());
    fs::remove_dir_all(folder).unwrap();
}
