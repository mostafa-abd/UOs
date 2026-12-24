// Prints what the guard of the programs says about two unpacked files: compare BEFORE AFTER
#[path = "../kept/kept.rs"]
#[allow(dead_code)]
mod kept;
use std::path::Path;

fn read(root: &Path, folder: &Path, out: &mut kept::Parts) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            read(root, &path, out);
        } else {
            let name = path.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            out.insert(name, std::fs::read(&path).unwrap());
        }
    }
}

fn main() {
    let parts = |n: usize| {
        let folder = std::env::args().nth(n).unwrap();
        let mut out = kept::Parts::new();
        read(Path::new(&folder), Path::new(&folder), &mut out);
        out
    };
    println!("{}", kept::dropped(&parts(1), &parts(2)).join(", "));
}
