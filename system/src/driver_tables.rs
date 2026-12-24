//! What Debian says about firmware and devices: which package holds a file that a driver asked for,
//! and which package or newer kernel knows a device. scripts/driver-tables.mjs makes the lists.

const FIRMWARE: &str = include_str!("../data/firmware.txt");
const DEVICES: &str = include_str!("../data/devices.txt");

/// The package that holds a firmware file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holder {
    pub package: &'static str,
    /// Only the version in backports has this file.
    pub newer: bool,
}

/// "@firmware-iwlwifi 17" starts the files of a package, and "+" those that only its newer version
/// has. A line that ends with "/" is the folder of the files after it, and an empty one is no folder.
pub fn holder_of(file: &str) -> Option<Holder> {
    let (wanted_folder, wanted) = file.split_at(file.rfind('/').map_or(0, |at| at + 1));
    let mut holder = None;
    let mut folder = "";
    for line in FIRMWARE.lines() {
        if let Some(rest) = line.strip_prefix(['@', '+']) {
            holder = rest.split(' ').next().map(|package| Holder { package, newer: line.starts_with('+') });
            folder = "";
        } else if line.is_empty() || line.ends_with('/') {
            folder = line;
        } else if line == wanted && folder == wanted_folder {
            return holder;
        }
    }
    None
}

/// How many MB the package is to download. None when it holds no firmware for a PC.
pub fn size_of(package: &str, newer: bool) -> Option<u32> {
    let mark = if newer { '+' } else { '@' };
    FIRMWARE.lines().filter_map(|line| line.strip_prefix(mark)?.split_once(' ')).find(|(name, _)| *name == package)?.1.parse().ok()
}

/// The lists that name a device: packages, "nvidia-ended", or "kernel 7.3.8".
pub fn known_by(names: &[String]) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut list = "";
    for line in DEVICES.lines().filter(|line| !line.starts_with('#')) {
        if let Some(name) = line.strip_prefix('@') {
            list = name;
        } else if found.last() != Some(&list) && names.iter().any(|name| fits(line, name)) {
            found.push(list);
        }
    }
    found
}

/// The first module of modules.alias for one of these names.
pub fn module_for<'a>(aliases: &'a str, names: &[String]) -> Option<&'a str> {
    aliases.lines().find_map(|line| {
        let (pattern, module) = line.strip_prefix("alias ")?.split_once(' ')?;
        names.iter().any(|name| fits(pattern, name)).then_some(module)
    })
}

/// Compares as the kernel does: "*" is any text, "?" one letter, and "[0-9A]" one of these.
pub fn fits(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.as_bytes(), name.as_bytes());
    let (mut at, mut letter) = (0, 0);
    // Where to go on when the last "*" has to take one more letter.
    let mut again = None;
    while letter < name.len() {
        if let Some(length) = first_fits(&pattern[at..], name[letter]) {
            at += length;
            letter += 1;
        } else if pattern.get(at) == Some(&b'*') {
            at += 1;
            again = Some((at, letter));
        } else if let Some((after, last)) = again {
            at = after;
            letter = last + 1;
            again = Some((after, last + 1));
        } else {
            return false;
        }
    }
    pattern[at..].iter().all(|sign| *sign == b'*')
}

/// The length of the first sign of a pattern, if it stands for this letter.
fn first_fits(pattern: &[u8], letter: u8) -> Option<usize> {
    match *pattern.first()? {
        b'*' => None,
        b'?' => Some(1),
        b'[' => {
            let end = pattern.iter().position(|sign| *sign == b']')?;
            let mut set = &pattern[1..end];
            while let Some(first) = set.first() {
                let is_range = set.len() > 2 && set[1] == b'-';
                let last = if is_range { set[2] } else { *first };
                if (*first..=last).contains(&letter) {
                    return Some(end + 1);
                }
                set = &set[if is_range { 3 } else { 1 }..];
            }
            None
        }
        sign => (sign == letter).then_some(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(name: &str) -> Vec<String> {
        vec![name.to_owned()]
    }

    #[test]
    fn patterns_are_compared_like_the_kernel_does() {
        assert!(fits("pci:v000014E4d0000432[04]sv*", "pci:v000014E4d00004324sv00001028sd00000009bc02sc80i00"));
        assert!(!fits("pci:v000014E4d0000432[04]sv*", "pci:v000014E4d00004321sv00001028sd00000009bc02sc80i00"));
        assert!(fits("usb:v046DpC1[1-4][0-9A-F]d*", "usb:v046DpC12Bd0100dc00"));
        assert!(fits("usb:v*p*d*dc*dsc*dp*ic0Eisc01ip00in*", "usb:v0BDAp5520d0001dcEFdsc02dp01ic0Eisc01ip00in00"));
        assert!(!fits("usb:v*p*d*dc*dsc*dp*ic0Eisc01ip00in*", "usb:v0BDAp5520d0001dcEFdsc02dp01ic0Eisc02ip00in01"));
        assert!(fits("acpi*:OVTI02C1:*", "acpi:OVTI02C1:"));
        assert!(fits("a*", "a") && fits("*", "") && !fits("a", "") && !fits("", "a"));
    }

    #[test]
    fn firmware_is_found_in_the_packages_of_debian() {
        let stable = |package| Some(Holder { package, newer: false });
        assert_eq!(holder_of("ath9k_htc/htc_9271-1.4.0.fw"), stable("firmware-ath9k-htc"));
        assert_eq!(holder_of("iwlwifi-8265-36.ucode"), stable("firmware-iwlwifi"));
        assert_eq!(holder_of("amdgpu/navi10_pfp.bin"), stable("firmware-amd-graphics"));
        assert_eq!(holder_of("rtl_nic/rtl8168h-2.fw"), stable("firmware-realtek"));
        // The makers of these do not let Debian pass them on.
        assert_eq!(holder_of("b43/ucode16_mimo.fw"), None);
        assert_eq!(holder_of("navi10_pfp.bin"), None, "the folder counts");
    }

    #[test]
    fn every_package_has_a_size() {
        for line in FIRMWARE.lines().filter(|line| line.starts_with(['@', '+'])) {
            let (name, _) = line[1..].split_once(' ').unwrap();
            assert!(size_of(name, line.starts_with('+')).is_some_and(|size| size > 0), "{line}");
            assert!(name.starts_with("firmware-") && name.bytes().all(|sign| sign.is_ascii_alphanumeric() || sign == b'-'), "{line}");
        }
        assert_eq!(size_of("chromium", false), None);
    }

    #[test]
    fn devices_are_found_in_their_lists() {
        assert_eq!(known_by(&names("pci:v000014E4d00004365sv0000103Csd0000804Abc02sc80i00")), ["broadcom-sta-dkms"]);
        assert!(known_by(&names("pci:v000010DEd00001C03sv00001458sd0000371Abc03sc00i00")).contains(&"nvidia-driver"));
        assert!(known_by(&names("pci:v000010DEd0000128Bsv00001043sd000085E7bc03sc00i00")).contains(&"nvidia-ended"));
        assert!(DEVICES.contains("\n@kernel "));
    }

    #[test]
    fn the_modules_of_a_kernel_are_searched() {
        let text = "# Aliases\nalias pci:v00008086d000024FDsv*sd*bc*sc*i* iwlwifi\nalias usb:v*p*d*dc*dsc*dp*icE0isc01ip01in* btusb\n";
        assert_eq!(module_for(text, &names("pci:v00008086d000024FDsv00008086sd00000010bc02sc80i00")), Some("iwlwifi"));
        assert_eq!(module_for(text, &names("pci:v000010ECd00008168sv*")), None);
    }
}
