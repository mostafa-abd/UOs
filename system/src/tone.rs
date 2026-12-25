//! How the picture is made brighter, warmer or clearer: one table for red, green and blue, which
//! the graphics card applies to everything on the display. It costs nothing while it is used.

use serde_json::Value;

/// What the user chose. All of it goes into one table.
#[derive(Clone, Debug, PartialEq)]
pub struct Tone {
    /// 0 to 100: how far beyond the lamp at its brightest.
    pub extra: u32,
    /// 0 to 100: Night Light, with less blue.
    pub warmth: u32,
    /// -100, colder, to 100, warmer.
    pub tint: i32,
    /// 50 to 150. At 100 it is as the display shows it, like the next one.
    pub contrast: u32,
    pub middle: u32,
    /// 0 to 80: darker, for a display whose lamp cannot be reached.
    pub dim: u32,
    /// White is black and black is white, for eyes that bright light hurts.
    pub invert: bool,
}

impl Default for Tone {
    fn default() -> Self {
        Self { extra: 0, warmth: 0, tint: 0, contrast: 100, middle: 100, dim: 0, invert: false }
    }
}

impl Tone {
    /// None if a number is missing or too large.
    pub fn read(value: &Value) -> Option<Self> {
        let number = |key: &str, least: i64, most: i64| value[key].as_i64().filter(|number| (least..=most).contains(number));
        Some(Self {
            extra: number("extra", 0, 100)? as u32,
            warmth: number("warmth", 0, 100)? as u32,
            tint: number("tint", -100, 100)? as i32,
            contrast: number("contrast", 50, 150)? as u32,
            middle: number("middle", 50, 150)? as u32,
            dim: number("dim", 0, 80)? as u32,
            invert: value["invert"].as_bool().unwrap_or(false),
        })
    }

    /// How bright a step is, from 0 to 1, before the colours are changed.
    fn curve(&self, step: f64) -> f64 {
        // Lifts dark and middle tones the most. Black stays black and white stays white, so
        // nothing is cut off. At the end, what was half as bright as white is twice as bright.
        let gain = 1.0 + f64::from(self.extra) / 100.0;
        let step = if self.invert { 1.0 - step } else { step };
        let mut step = step * gain / (1.0 + step * (gain - 1.0));
        let contrast = (f64::from(self.contrast) - 100.0) / 50.0;
        if contrast > 0.0 {
            // An S: the dark gets darker and the bright brighter, and again nothing is cut off.
            let steep = step * step * (3.0 - 2.0 * step);
            step += (steep - step) * contrast;
        } else {
            step += (0.5 - step) * -contrast * 0.3;
        }
        step.clamp(0.0, 1.0).powf(100.0 / f64::from(self.middle.max(1)))
    }

    /// How much of red, green and blue is left at white.
    fn colours(&self) -> [f64; 3] {
        // At most the light of a bulb with 2700 kelvin.
        let night = [1.0, 0.66, 0.34];
        let tint = if self.tint < 0 { [0.8, 0.92, 1.0] } else { [1.0, 0.93, 0.78] };
        let part = |least: f64, share: f64| 1.0 - (1.0 - least) * share;
        let light = 1.0 - f64::from(self.dim) / 100.0;
        [0, 1, 2].map(|at| {
            light * part(night[at], f64::from(self.warmth) / 100.0) * part(tint[at], f64::from(self.tint.abs()) / 100.0)
        })
    }

    /// The table for a display with this many steps: all of red, then green, then blue.
    pub fn table(&self, steps: u32, profile: Option<&Profile>) -> Vec<u8> {
        let last = f64::from(steps.max(2) - 1);
        let mut bytes = Vec::with_capacity(steps as usize * 6);
        for (channel, most) in self.colours().into_iter().enumerate() {
            for step in 0..steps {
                let mut light = self.curve(f64::from(step) / last) * most;
                if let Some(profile) = profile {
                    light = profile.at(channel, light);
                }
                bytes.extend(((light * 65535.0).round() as u16).to_ne_bytes());
            }
        }
        bytes
    }
}

/// The calibration that a measuring device wrote into a colour profile.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile([Vec<f64>; 3]);

impl Profile {
    /// Reads an ICC file. Most of these describe colours only for apps. The ones made by measuring
    /// a display also hold a table for the graphics card, and that is what works for everything.
    pub fn read(file: &[u8]) -> Result<Self, &'static str> {
        const NO_PROFILE: &str = "This file is not a color profile";
        let part = |at: usize, length: usize| file.get(at..at.checked_add(length)?);
        let number = |at: usize| part(at, 4).map(|bytes| u32::from_be_bytes(bytes.try_into().unwrap()) as usize);
        let short = |at: usize| part(at, 2).map(|bytes| usize::from(u16::from_be_bytes(bytes.try_into().unwrap())));
        if part(36, 4) != Some(b"acsp") {
            return Err(NO_PROFILE);
        }
        let count = number(128).unwrap_or(0).min(200);
        let tag = (0..count).map(|at| 132 + at * 12).find(|at| part(*at, 4) == Some(b"vcgt"));
        let start = tag.and_then(|at| number(at + 4)).ok_or("This profile holds no calibration of a display, so it would change nothing")?;
        let table = || -> Option<[Vec<f64>; 3]> {
            if number(start + 8)? == 1 {
                // Three numbers for each colour: gamma, least and most.
                let fixed = |at: usize| Some(f64::from(number(start + 12 + at * 4)? as u32 as i32) / 65536.0);
                let line = |channel: usize| -> Option<Vec<f64>> {
                    let (gamma, least, most) = (fixed(channel * 3)?, fixed(channel * 3 + 1)?, fixed(channel * 3 + 2)?);
                    Some((0..256).map(|step| least + (most - least) * (f64::from(step) / 255.0).powf(gamma.clamp(0.1, 10.0))).collect())
                };
                return Some([line(0)?, line(1)?, line(2)?]);
            }
            let (channels, steps, size) = (short(start + 12)?, short(start + 14)?, short(start + 16)?);
            if ![1, 3].contains(&channels) || !(2..=4096).contains(&steps) || ![1, 2].contains(&size) {
                return None;
            }
            let line = |channel: usize| -> Option<Vec<f64>> {
                let first = start + 18 + if channels == 3 { channel * steps * size } else { 0 };
                (0..steps)
                    .map(|step| match size {
                        1 => Some(f64::from(*file.get(first + step)?) / 255.0),
                        _ => Some(short(first + step * 2)? as f64 / 65535.0),
                    })
                    .collect()
            };
            Some([line(0)?, line(1)?, line(2)?])
        };
        let table = table().ok_or(NO_PROFILE)?;
        // A table that ends in the dark would leave nothing to see.
        let is_good = |line: &Vec<f64>| line.iter().all(|light| light.is_finite()) && line.last().is_some_and(|light| *light > 0.3);
        if table.iter().all(is_good) { Ok(Self(table)) } else { Err("The calibration in this profile makes the display too dark") }
    }

    fn at(&self, channel: usize, light: f64) -> f64 {
        let line = &self.0[channel];
        let place = light.clamp(0.0, 1.0) * (line.len() - 1) as f64;
        let (low, high) = (line[place.floor() as usize], line[place.ceil() as usize]);
        (low + (high - low) * place.fract()).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn light(table: &[u8], channel: usize, step: usize) -> u16 {
        let at = (channel * 256 + step) * 2;
        u16::from_ne_bytes([table[at], table[at + 1]])
    }

    #[test]
    fn nothing_chosen_changes_nothing() {
        let table = Tone::default().table(256, None);
        assert_eq!(table.len(), 1536);
        for step in [0, 1, 128, 255] {
            assert_eq!(light(&table, 1, step), step as u16 * 257);
        }
    }

    #[test]
    fn extra_brightness_lifts_the_middle_and_cuts_nothing_off() {
        let table = Tone { extra: 100, ..Tone::default() }.table(256, None);
        assert_eq!((light(&table, 0, 0), light(&table, 0, 255)), (0, 65535));
        assert!(light(&table, 0, 64) > 24000 && light(&table, 0, 128) > 43000);
        // Every step stays brighter than the one before, so no part of the picture turns flat.
        assert!((1..256).all(|step| light(&table, 0, step) > light(&table, 0, step - 1)));
        let half = Tone { extra: 50, ..Tone::default() }.table(256, None);
        assert!((1..255).all(|step| light(&half, 0, step) < light(&table, 0, step)));
    }

    #[test]
    fn every_choice_keeps_the_order_of_the_steps() {
        for tone in [
            Tone { contrast: 150, extra: 100, middle: 150, ..Tone::default() },
            Tone { contrast: 50, middle: 50, tint: -100, ..Tone::default() },
            Tone { warmth: 100, tint: 100, dim: 80, ..Tone::default() },
        ] {
            let table = tone.table(256, None);
            for channel in 0..3 {
                assert!((1..256).all(|step| light(&table, channel, step) >= light(&table, channel, step - 1)), "{tone:?}");
                assert!(light(&table, channel, 255) > 1500, "{tone:?}");
            }
        }
    }

    #[test]
    fn warm_colours_have_less_blue() {
        let warm = Tone { warmth: 100, extra: 40, ..Tone::default() }.table(256, None);
        assert!(light(&warm, 0, 255) == 65535 && light(&warm, 1, 255) > light(&warm, 2, 255) && light(&warm, 2, 255) > 20000);
        let cold = Tone { tint: -100, ..Tone::default() }.table(256, None);
        assert!(light(&cold, 2, 255) == 65535 && light(&cold, 0, 255) < light(&cold, 1, 255));
    }

    #[test]
    fn only_good_numbers_are_read() {
        let good = json!({ "extra": 100, "warmth": 0, "tint": -20, "contrast": 100, "middle": 100, "dim": 0 });
        assert_eq!(Tone::read(&good), Some(Tone { extra: 100, tint: -20, ..Tone::default() }));
        for (key, value) in [("extra", json!(101)), ("dim", json!(100)), ("middle", json!(0)), ("tint", json!("1")), ("warmth", Value::Null)] {
            let mut wrong = good.clone();
            wrong[key] = value;
            assert_eq!(Tone::read(&wrong), None, "{key}");
        }
    }

    fn profile(tag: &[u8]) -> Vec<u8> {
        let mut file = vec![0; 128];
        file[36..40].copy_from_slice(b"acsp");
        file.extend(1u32.to_be_bytes());
        file.extend(b"vcgt");
        file.extend(144u32.to_be_bytes());
        file.extend((tag.len() as u32).to_be_bytes());
        file.extend(tag);
        file
    }

    #[test]
    fn the_calibration_of_a_profile_is_read() {
        let mut tag = b"vcgt\0\0\0\0\0\0\0\0".to_vec();
        for part in [3u16, 2, 2] {
            tag.extend(part.to_be_bytes());
        }
        for light in [0u16, 65535, 0, 52428, 0, 32768] {
            tag.extend(light.to_be_bytes());
        }
        let calibration = Profile::read(&profile(&tag)).unwrap();
        let table = Tone::default().table(256, Some(&calibration));
        assert_eq!((light(&table, 0, 255), light(&table, 1, 255), light(&table, 2, 255)), (65535, 52428, 32768));

        let mut formula = b"vcgt\0\0\0\0\0\0\0\x01".to_vec();
        for number in [1.0f64, 0.0, 1.0, 2.0, 0.0, 1.0, 1.0, 0.0, 0.1] {
            formula.extend(((number * 65536.0) as i32).to_be_bytes());
        }
        assert_eq!(Profile::read(&profile(&formula)), Err("The calibration in this profile makes the display too dark"));
        assert!(Profile::read(&profile(&tag[..20])).is_err());
        assert!(Profile::read(b"GIF89a").is_err());
        let mut without = profile(&tag);
        without[132..136].copy_from_slice(b"desc");
        assert!(Profile::read(&without).unwrap_err().contains("no calibration"));
    }
}
