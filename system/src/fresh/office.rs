//! The smallest documents that office programs open: an empty page, an empty table and one empty
//! slide, in the open format ISO 29500 that Word, Excel, PowerPoint and all others know. Such a
//! file is a ZIP archive of a few texts.

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const LINKS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const FORMAT: &str = "application/vnd.openxmlformats-officedocument";

/// The file for a kind of document, or nothing for the kinds that begin empty.
pub fn file(kind: &str) -> Option<Vec<u8>> {
    let parts = match kind {
        "document" => document(),
        "table" => table(),
        "slides" => slides(),
        _ => return None,
    };
    Some(zip(&parts))
}

type Parts = Vec<(&'static str, String)>;

/// The list of what is in the archive. `parts` are names with the end of their type.
fn types(parts: &[(&str, &str)]) -> String {
    let each: String = parts.iter().map(|(name, kind)| format!(r#"<Override PartName="/{name}" ContentType="{FORMAT}.{kind}+xml"/>"#)).collect();
    format!(
        r#"{HEAD}<Types xmlns="{TYPES}"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{each}</Types>"#
    )
}

/// What a part leads to: the kind and the place of each other part. Their names are rId1, rId2 …
fn links(targets: &[(&str, &str)]) -> String {
    let each: String = targets
        .iter()
        .enumerate()
        .map(|(at, (kind, target))| format!(r#"<Relationship Id="rId{}" Type="{OFFICE}/{kind}" Target="{target}"/>"#, at + 1))
        .collect();
    format!(r#"{HEAD}<Relationships xmlns="{LINKS}">{each}</Relationships>"#)
}

fn document() -> Parts {
    let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    vec![
        ("[Content_Types].xml", types(&[("word/document.xml", "wordprocessingml.document.main"), ("word/styles.xml", "wordprocessingml.styles")])),
        ("_rels/.rels", links(&[("officeDocument", "word/document.xml")])),
        ("word/_rels/document.xml.rels", links(&[("styles", "styles.xml")])),
        // A page of A4 with edges of 2.54 centimetres.
        ("word/document.xml", format!(r#"{HEAD}<w:document xmlns:w="{w}"><w:body><w:p/><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#)),
        ("word/styles.xml", format!(r#"{HEAD}<w:styles xmlns:w="{w}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Arial"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style></w:styles>"#)),
    ]
}

fn table() -> Parts {
    let x = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    vec![
        ("[Content_Types].xml", types(&[("xl/workbook.xml", "spreadsheetml.sheet.main"), ("xl/worksheets/sheet1.xml", "spreadsheetml.worksheet"), ("xl/styles.xml", "spreadsheetml.styles")])),
        ("_rels/.rels", links(&[("officeDocument", "xl/workbook.xml")])),
        ("xl/_rels/workbook.xml.rels", links(&[("worksheet", "worksheets/sheet1.xml"), ("styles", "styles.xml")])),
        ("xl/workbook.xml", format!(r#"{HEAD}<workbook xmlns="{x}" xmlns:r="{OFFICE}"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#)),
        ("xl/worksheets/sheet1.xml", format!(r#"{HEAD}<worksheet xmlns="{x}"><sheetData/></worksheet>"#)),
        ("xl/styles.xml", format!(r#"{HEAD}<styleSheet xmlns="{x}"><fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#)),
    ]
}

fn slides() -> Parts {
    let spaces = format!(
        r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{OFFICE}" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#
    );
    // Nothing is on the slide but the group that holds everything.
    let tree = r#"<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr></p:spTree>"#;
    let same_colors = "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>";
    vec![
        (
            "[Content_Types].xml",
            types(&[
                ("ppt/presentation.xml", "presentationml.presentation.main"),
                ("ppt/slideMasters/slideMaster1.xml", "presentationml.slideMaster"),
                ("ppt/slideLayouts/slideLayout1.xml", "presentationml.slideLayout"),
                ("ppt/slides/slide1.xml", "presentationml.slide"),
                ("ppt/theme/theme1.xml", "theme"),
            ]),
        ),
        ("_rels/.rels", links(&[("officeDocument", "ppt/presentation.xml")])),
        ("ppt/_rels/presentation.xml.rels", links(&[("slideMaster", "slideMasters/slideMaster1.xml"), ("slide", "slides/slide1.xml"), ("theme", "theme/theme1.xml")])),
        ("ppt/presentation.xml", format!(r#"{HEAD}<p:presentation {spaces}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#)),
        ("ppt/slides/_rels/slide1.xml.rels", links(&[("slideLayout", "../slideLayouts/slideLayout1.xml")])),
        ("ppt/slides/slide1.xml", format!(r#"{HEAD}<p:sld {spaces}><p:cSld>{tree}</p:cSld>{same_colors}</p:sld>"#)),
        ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", links(&[("slideMaster", "../slideMasters/slideMaster1.xml")])),
        ("ppt/slideLayouts/slideLayout1.xml", format!(r#"{HEAD}<p:sldLayout {spaces} type="blank" preserve="1"><p:cSld name="Blank">{tree}</p:cSld>{same_colors}</p:sldLayout>"#)),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels", links(&[("slideLayout", "../slideLayouts/slideLayout1.xml"), ("theme", "../theme/theme1.xml")])),
        ("ppt/slideMasters/slideMaster1.xml", format!(r#"{HEAD}<p:sldMaster {spaces}><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg>{tree}</p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>"#)),
        ("ppt/theme/theme1.xml", theme()),
    ]
}

/// The colors and fonts of the slides. Each list has to have three entries.
fn theme() -> String {
    let color = |(name, value): (&str, &str)| format!(r#"<a:{name}><a:srgbClr val="{value}"/></a:{name}>"#);
    let colors: String = [
        ("dk1", "1D1D1F"), ("lt1", "FFFFFF"), ("dk2", "33363D"), ("lt2", "EEF1F6"), ("accent1", "0A7AFF"), ("accent2", "F07A1C"),
        ("accent3", "1FA35A"), ("accent4", "A24CE0"), ("accent5", "E0352F"), ("accent6", "14A3A8"), ("hlink", "0A64D6"), ("folHlink", "7A3FC0"),
    ]
    .map(color)
    .concat();
    let font = r#"<a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/>"#;
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#.repeat(3);
    let line = r#"<a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#.repeat(3);
    let effect = "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3);
    format!(
        r#"{HEAD}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Plain"><a:themeElements><a:clrScheme name="Plain">{colors}</a:clrScheme><a:fontScheme name="Plain"><a:majorFont>{font}</a:majorFont><a:minorFont>{font}</a:minorFont></a:fontScheme><a:fmtScheme name="Plain"><a:fillStyleLst>{fill}</a:fillStyleLst><a:lnStyleLst>{line}</a:lnStyleLst><a:effectStyleLst>{effect}</a:effectStyleLst><a:bgFillStyleLst>{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
    )
}

/* ---------- The archive ---------- */

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |sum, byte| (0..8).fold(sum ^ u32::from(*byte), |sum, _| if sum & 1 == 1 { sum >> 1 ^ 0xedb8_8320 } else { sum >> 1 }))
}

/// Puts the parts into a ZIP archive as they are. They are too small for packing to matter.
fn zip(parts: &[(&str, String)]) -> Vec<u8> {
    let (mut all, mut index) = (Vec::new(), Vec::new());
    for (name, text) in parts {
        let size = (text.len() as u32).to_le_bytes();
        // Version 2.0, no flags, not packed, and the first day that the format knows.
        let mut about = vec![20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0];
        about.extend(crc(text.as_bytes()).to_le_bytes());
        about.extend([size, size].concat());
        about.extend((name.len() as u16).to_le_bytes());
        about.extend([0, 0]);
        let place = all.len() as u32;
        all.extend(b"PK\x03\x04");
        all.extend(&about);
        all.extend(name.as_bytes());
        all.extend(text.as_bytes());
        index.extend(b"PK\x01\x02\x14\0");
        index.extend(&about);
        index.extend([0; 10]);
        index.extend(place.to_le_bytes());
        index.extend(name.as_bytes());
    }
    let (count, place) = ((parts.len() as u16).to_le_bytes(), all.len() as u32);
    let size = index.len() as u32;
    all.extend(index);
    all.extend(b"PK\x05\x06\0\0\0\0");
    all.extend([count, count].concat());
    all.extend(size.to_le_bytes());
    all.extend(place.to_le_bytes());
    all.extend([0, 0]);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksum_is_the_usual_one() {
        assert_eq!(crc(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc(b""), 0);
    }

    /// 7-Zip reads the archive and finds every part whole.
    #[test]
    fn the_documents_are_good_archives() {
        for (kind, parts) in [("document", 5), ("table", 6), ("slides", 11)] {
            let bytes = file(kind).unwrap();
            let path = std::env::temp_dir().join(format!("uos-fresh-{kind}-{}.zip", std::process::id()));
            std::fs::write(&path, &bytes).unwrap();
            match std::process::Command::new("7z").arg("t").arg(&path).output() {
                Ok(done) => {
                    let words = String::from_utf8_lossy(&done.stdout).into_owned();
                    assert!(done.status.success() && words.contains(&format!("Files: {parts}")), "{kind}: {words}");
                }
                Err(_) => eprintln!("7-Zip is not here, so the archive was not tried"),
            }
            std::fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn every_part_that_is_named_is_there() {
        for parts in [document(), table(), slides()] {
            let listed = &parts[0].1;
            for (name, _) in &parts[1..] {
                let is_links = name.ends_with(".rels");
                assert!(is_links || listed.contains(&format!("PartName=\"/{name}\"")), "{name}");
            }
            assert_eq!(listed.matches("PartName").count(), parts.iter().skip(1).filter(|(name, _)| !name.ends_with(".rels")).count());
        }
    }

    #[test]
    fn other_kinds_begin_empty() {
        for kind in ["empty", "text", "markdown", "x"] {
            assert!(file(kind).is_none());
        }
    }
}
