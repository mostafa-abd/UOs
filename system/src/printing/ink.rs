//! How full the cartridges of a printer are. Printers say it in one of two ways, and those in the
//! network are asked themselves, because CUPS only learns it while something is printed.

use super::{paper, printer};
use crate::run::{words_of, Answer};
use serde_json::{json, Value};

const ASK: &str = r#"{
  NAME "Ink"
  OPERATION Get-Printer-Attributes
  GROUP operation-attributes-tag
  ATTR charset attributes-charset utf-8
  ATTR language attributes-natural-language en
  ATTR uri printer-uri $uri
  ATTR keyword requested-attributes marker-names,marker-colors,marker-types,marker-levels,marker-high-levels,printer-supply,printer-supply-description
}
"#;

/// [{ name, percent, colors }]. The percent is null when the printer only knows that some is left.
pub fn ink(name: &str) -> Answer<Value> {
    let name = printer(name)?;
    let file = paper::scratch()?.join("ink.test");
    std::fs::write(&file, ASK).map_err(|error| error.to_string())?;
    let ask = |address: &str| read(&words_of("ipptool", &["-T", "6", "-j", address, &file.to_string_lossy()], 10));
    let about = words_of("lpstat", &["-v", name], 10);
    let own = about.lines().find_map(|line| line.split_once(": ")).map(|(_, address)| address.trim()).filter(|address| address.starts_with("ipp://") || address.starts_with("ipps://"));
    let levels = own.map(ask).unwrap_or_default();
    Ok(if levels.is_empty() { ask(&format!("ipp://localhost/printers/{name}")) } else { levels }.into())
}

fn read(text: &str) -> Vec<Value> {
    let Ok(Value::Array(groups)) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let Some(about) = groups.iter().find(|group| group["group-tag"] == "printer-attributes-tag") else { return Vec::new() };
    // One value stands alone, several are a list.
    let list = |key: &str| match &about[key] {
        Value::Array(all) => all.clone(),
        Value::Null => Vec::new(),
        one => vec![one.clone()],
    };
    let words = |list: &[Value], at: usize| list.get(at).and_then(Value::as_str).unwrap_or_default().to_owned();
    let (names, colors, kinds, tops) = (list("marker-names"), list("marker-colors"), list("marker-types"), list("marker-high-levels"));
    let levels = list("marker-levels");
    if !levels.is_empty() {
        let one = |(at, level): (usize, &Value)| {
            let top = tops.get(at).and_then(Value::as_i64).filter(|top| *top > 0).unwrap_or(100);
            let colors = words(&colors, at).split('#').filter(|color| color.len() == 6 && color.bytes().all(|byte| byte.is_ascii_hexdigit())).map(|color| format!("#{color}")).collect();
            supply(&words(&names, at), &words(&kinds, at), level.as_i64()?, top, colors)
        };
        return levels.iter().enumerate().filter_map(one).collect();
    }
    let shown = list("printer-supply-description");
    list("printer-supply").iter().enumerate().filter_map(|(at, about)| {
        let about = plain(about.as_str()?);
        let get = |key: &str| about.split(';').find_map(|part| part.trim().strip_prefix(key)?.strip_prefix('=')).unwrap_or_default();
        let top = get("maxcapacity").parse().ok().filter(|top| *top > 0).unwrap_or(100);
        let kind = if get("class").contains("eceptacle") { "waste" } else { get("type") };
        supply(&words(&shown, at), kind, get("level").parse().ok()?, top, color_of(get("colorantname")).into_iter().collect())
    }).collect()
}

/// Boxes for what is left over are no ink. -3 means that some is left, and other numbers below 0
/// that the printer does not know.
fn supply(name: &str, kind: &str, level: i64, top: i64, colors: Vec<String>) -> Option<Value> {
    let is_ink = kind.is_empty() || (!kind.to_lowercase().contains("waste") && ["ink", "toner"].iter().any(|word| kind.to_lowercase().contains(word)));
    let percent = if level >= 0 { Some((level.min(top) * 100 / top).clamp(0, 100)) } else { None };
    (is_ink && (percent.is_some() || level == -3)).then(|| json!({ "name": name, "percent": percent, "colors": colors }))
}

/// ipptool writes these bytes as numbers: "747970653D" is "type=".
fn plain(text: &str) -> String {
    let byte = |at: usize| u8::from_str_radix(text.get(at..at + 2)?, 16).ok();
    let bytes: Option<Vec<u8>> = (0..text.len()).step_by(2).map(byte).collect();
    bytes.map_or_else(|| text.to_owned(), |bytes| String::from_utf8_lossy(&bytes).into_owned())
}

fn color_of(name: &str) -> Option<String> {
    const COLORS: [(&str, &str); 9] = [
        ("black", "#000000"), ("cyan", "#00a0e0"), ("magenta", "#e0007a"), ("yellow", "#ffd400"), ("gray", "#8e8e93"),
        ("red", "#e02020"), ("green", "#20a040"), ("blue", "#2050e0"), ("orange", "#ff8c00"),
    ];
    let name = name.to_lowercase();
    COLORS.iter().find(|(word, _)| name.contains(word)).map(|(_, color)| (*color).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cartridges_are_read_in_both_ways() {
        let markers = r##"[ { "group-tag": "operation-attributes-tag" }, { "group-tag": "printer-attributes-tag",
            "marker-names": ["Black Cartridge", "Tri-color Cartridge", "Waste, box", "Photo", "Gloss"],
            "marker-colors": ["#000000", "#00FFFF#FF00FF#FFFF00", "none", "#12345", "none"],
            "marker-types": ["ink-cartridge", "ink-cartridge", "waste-ink", "ink", "ink"],
            "marker-levels": [70, 12, 50, -3, -1], "marker-high-levels": [100, 50, 90, 100, 100] } ]"##;
        assert_eq!(Value::from(read(markers)), json!([
            { "name": "Black Cartridge", "percent": 70, "colors": ["#000000"] },
            { "name": "Tri-color Cartridge", "percent": 24, "colors": ["#00FFFF", "#FF00FF", "#FFFF00"] },
            { "name": "Photo", "percent": null, "colors": [] },
        ]));
        let supplies = r#"[ { "group-tag": "printer-attributes-tag", "printer-supply": [
            "696E6465783D313B636C6173733D72656365707461636C6554686174497346696C6C65643B747970653D7761737465546F6E65723B756E69743D70657263656E743B6D617863617061636974793D3130303B6C6576656C3D32353B636F6C6F72616E746E616D653D756E6B6E6F776E3B",
            "696E6465783D323B636C6173733D737570706C79546861744973436F6E73756D65643B747970653D746F6E65723B756E69743D70657263656E743B6D617863617061636974793D3130303B6C6576656C3D37353B636F6C6F72616E746E616D653D626C61636B3B" ],
            "printer-supply-description": ["Toner Waste Tank", "Black Toner"] } ]"#;
        assert_eq!(Value::from(read(supplies)), json!([{ "name": "Black Toner", "percent": 75, "colors": ["#000000"] }]));
        let one = r#"[ { "group-tag": "printer-attributes-tag", "marker-names": "Toner", "marker-levels": 8 } ]"#;
        assert_eq!(Value::from(read(one)), json!([{ "name": "Toner", "percent": 8, "colors": [] }]));
        assert!(read("").is_empty() && read("[]").is_empty());
    }
}
