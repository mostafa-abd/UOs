//! How letters are drawn: smooth or sharp. All apps and the desktop itself read this from
//! fontconfig when they start, and the apps of GNOME also from their own settings.

use crate::files::home;
use crate::run::{run, Answer};
use serde_json::Value;
use std::fs;

/// The word of the page, whether letters are smooth, how much they follow the dots of the display
/// (for fontconfig and for GNOME), and whether each colour of a dot is used for itself.
const LOOKS: [(&str, bool, &str, &str, bool); 4] = [
    ("soft", true, "hintnone", "none", false),
    ("balanced", true, "hintslight", "slight", false),
    ("sharp", true, "hintslight", "slight", true),
    ("crisp", true, "hintfull", "full", true),
];
/// The order of red, green and blue in one dot.
const ORDERS: [&str; 4] = ["rgb", "bgr", "vrgb", "vbgr"];

fn write(look: &str, order: &str) -> Option<(String, [(&'static str, String); 3])> {
    let (_, smooth, style, hinting, by_colour) = *LOOKS.iter().find(|(name, ..)| *name == look)?;
    let order = *ORDERS.iter().find(|name| **name == order)?;
    let (rgba, filter) = if by_colour { (order, "lcddefault") } else { ("none", "lcdnone") };
    let edit = |name: &str, value: String| format!("    <edit name=\"{name}\" mode=\"assign\">{value}</edit>\n");
    let constant = |name: &str| format!("<const>{name}</const>");
    let edits = [
        edit("antialias", format!("<bool>{smooth}</bool>")),
        edit("hinting", format!("<bool>{}</bool>", style != "hintnone")),
        edit("hintstyle", constant(style)),
        edit("rgba", constant(rgba)),
        edit("lcdfilter", constant(filter)),
    ]
    .concat();
    let text = format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n\
         <!-- Written by System Settings. -->\n<fontconfig>\n  <match target=\"pattern\">\n{edits}  </match>\n</fontconfig>\n"
    );
    let gnome = [
        ("font-antialiasing", if by_colour { "rgba" } else { "grayscale" }.to_owned()),
        ("font-hinting", hinting.to_owned()),
        ("font-rgba-order", order.to_owned()),
    ];
    Some((text, gnome))
}

/// Apps that are open keep their letters until they start again.
pub fn set(look: &str, order: &str) -> Answer<Value> {
    let (text, gnome) = write(look, order).ok_or("Unknown request")?;
    // The rules of Debian only fill in what is missing, so these win.
    let file = home().join(".config/fontconfig/conf.d/90-universal-os.conf");
    fs::create_dir_all(file.parent().unwrap()).and_then(|()| crate::safe::write(&file, text.as_bytes(), 0o644)).map_err(|error| error.to_string())?;
    for (key, value) in gnome {
        let _ = run("gsettings", &["set", "org.gnome.desktop.interface", key, &value], 5);
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_looks_are_written() {
        let (text, gnome) = write("sharp", "bgr").unwrap();
        assert!(text.contains("<edit name=\"rgba\" mode=\"assign\"><const>bgr</const></edit>"));
        assert_eq!(gnome[0], ("font-antialiasing", "rgba".into()));
        let (text, _) = write("balanced", "bgr").unwrap();
        assert!(text.contains("<const>none</const>") && text.contains("<const>hintslight</const>"));
        assert!(write("sharp", "<x>").is_none() && write("", "rgb").is_none());
    }
}
