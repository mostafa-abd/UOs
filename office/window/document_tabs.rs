//! The open documents as tabs in one window, and the button that leads to the page of Office. They
//! look the same in all programs. `office/fetch.sh` of Universal OS copies this file into them.

use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::Relaxed};

use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, CornerRadius, CursorIcon, Event, FontId, Key, PointerButton, Pos2, Rect, Response, Role, Sense, Stroke, TextStyle, Ui, WidgetInfo, pos2, vec2};

use crate::one_window;

pub const HEIGHT: f32 = 34.0;
const WIDEST: f32 = 220.0;
const NARROWEST: f32 = 64.0;
/// The room of the button for a new document.
const NEW: f32 = 34.0;
const CROSS: f32 = 18.0;

/// How many tabs the last picture had.
static DRAWN: AtomicUsize = AtomicUsize::new(0);
/// The key that was pressed for another tab.
static STEP: AtomicU8 = AtomicU8::new(NO_STEP);
const NO_STEP: u8 = 0;
const FORWARD: u8 = 1;
const BACK: u8 = 2;

/// One open document. `key` is what the program knows it by.
pub struct Tab {
    pub key: u64,
    pub name: String,
    pub edited: bool,
}

/// What the user wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Show(u64),
    Close(u64),
    New,
}

struct Look {
    strip: Color32,
    shown: Color32,
    hover: Color32,
    press: Color32,
    text: Color32,
    quiet: Color32,
}

const DARK: Look = Look {
    strip: Color32::from_rgb(0x1c, 0x1c, 0x1e),
    shown: Color32::from_rgb(0x3a, 0x3a, 0x3d),
    hover: Color32::from_rgb(0x2b, 0x2b, 0x2e),
    press: Color32::from_rgb(0x4a, 0x4a, 0x4e),
    text: Color32::from_rgb(0xf2, 0xf2, 0xf5),
    quiet: Color32::from_rgb(0xa8, 0xa8, 0xad),
};
const LIGHT: Look = Look {
    strip: Color32::from_rgb(0xe2, 0xe2, 0xe7),
    shown: Color32::WHITE,
    hover: Color32::from_rgb(0xd5, 0xd5, 0xdb),
    press: Color32::from_rgb(0xc6, 0xc6, 0xcd),
    text: Color32::from_rgb(0x1d, 0x1d, 0x1f),
    quiet: Color32::from_rgb(0x5a, 0x5a, 0x60),
};

const fn look(dark: bool) -> &'static Look {
    if dark { &DARK } else { &LIGHT }
}

/// Hears the keys for the tabs in every window of the program.
struct Keys;

impl egui::Plugin for Keys {
    fn debug_name(&self) -> &'static str {
        "keys of the tabs"
    }
    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        take_keys(input);
    }
}

/// Takes ⌃Tab and ⌃⇧Tab before anything else hears them, or they would write a tab into the
/// document as well. To call before the program adds what listens to keys.
pub fn hear_keys(ctx: &egui::Context) {
    ctx.add_plugin(Keys);
}

/// With one document the keys stay its own.
fn take_keys(raw: &mut egui::RawInput) {
    if DRAWN.load(Relaxed) < 2 {
        return;
    }
    raw.events.retain(|event| {
        let Event::Key { key: Key::Tab, pressed, modifiers, .. } = event else { return true };
        let is_ours = modifiers.ctrl && !modifiers.alt;
        if is_ours && *pressed {
            STEP.store(if modifiers.shift { BACK } else { FORWARD }, Relaxed);
        }
        !is_ours
    });
}

/// Tells [`one_window`] about the window that is drawn now. To call once in each picture.
pub fn seen(ui: &Ui) {
    DRAWN.store(0, Relaxed);
    let scale = ui.ctx().zoom_factor();
    let (size, pointer, is_used) = ui.ctx().input(|input| (input.viewport_rect().size(), input.pointer.latest_pos(), input.focused));
    one_window::seen([size.x * scale, size.y * scale], pointer.map(|at| [at.x * scale, at.y * scale]), is_used);
}

/// The button with the house at the start of the title row, which leads to the page of Office.
/// Nothing is drawn where there is no such page. Gives the room it took.
pub fn home_button(ui: &mut Ui, dark: bool) -> Option<Rect> {
    if !one_window::has_home() {
        return None;
    }
    let look = look(dark);
    // As tall as its row, so that it is in the middle like the buttons next to it.
    let row = ui.max_rect().height();
    let height = if (26.0..=48.0).contains(&row) { row } else { 26.0 };
    let (room, response) = ui.allocate_exact_size(vec2(28.0, height), Sense::click());
    let rect = Rect::from_center_size(room.center(), vec2(28.0, 26.0));
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Office Home"));
    let back = if response.is_pointer_button_down_on() { look.press } else { look.hover };
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 6.0, back);
    }
    let at = |x: f32, y: f32| rect.center() + vec2(x, y);
    let line = Stroke::new(1.5, look.text);
    for corners in [
        [at(-7.5, -0.5), at(0.0, -7.0)],
        [at(0.0, -7.0), at(7.5, -0.5)],
        [at(-5.0, -2.0), at(-5.0, 6.0)],
        [at(5.0, -2.0), at(5.0, 6.0)],
        [at(-5.0, 6.0), at(5.0, 6.0)],
        [at(0.0, 6.0), at(0.0, 2.0)],
    ] {
        ui.painter().line_segment(corners, line);
    }
    if response.on_hover_text("Office Home").clicked() {
        one_window::home();
    }
    Some(rect)
}

/// How wide each tab is.
fn width_of(all: f32, count: usize) -> f32 {
    ((all - NEW) / count.max(1) as f32).clamp(NARROWEST, WIDEST)
}

/// The tab that is `steps` further, and round again at the ends.
fn neighbour(tabs: &[Tab], shown: u64, steps: usize) -> Option<u64> {
    let at = tabs.iter().position(|tab| tab.key == shown)?;
    tabs.get((at + steps) % tabs.len()).map(|tab| tab.key).filter(|key| *key != shown)
}

/// The tabs, over the full width. They only belong there when there are two or more documents.
pub fn show(ui: &mut Ui, dark: bool, tabs: &[Tab], shown: u64) -> Option<Asked> {
    DRAWN.store(tabs.len(), Relaxed);
    let look = look(dark);
    let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
    ui.painter().rect_filled(strip, 0.0, look.strip);
    let width = width_of(strip.width(), tabs.len());
    let mut asked = None;
    for (index, tab) in tabs.iter().enumerate() {
        let left = strip.left() + 4.0 + width * index as f32;
        let rect = Rect::from_min_max(pos2(left, strip.top() + 4.0), pos2(left + width - 2.0, strip.bottom() - 4.0));
        if rect.left() < strip.right() - NEW {
            asked = one(ui, look, rect.intersect(strip), tab, tab.key == shown).or(asked);
        }
    }
    let after = (strip.left() + 4.0 + width * tabs.len() as f32).min(strip.right() - NEW);
    let new = Rect::from_center_size(pos2(after + NEW / 2.0, strip.center().y), vec2(26.0, 24.0));
    if small_button(ui, look, new, "new document", "New", false) {
        asked = Some(Asked::New);
    }
    let steps = match STEP.swap(NO_STEP, Relaxed) {
        FORWARD => 1,
        BACK => tabs.len().saturating_sub(1),
        _ => return asked,
    };
    neighbour(tabs, shown, steps).map(Asked::Show).or(asked)
}

fn one(ui: &Ui, look: &Look, rect: Rect, tab: &Tab, is_shown: bool) -> Option<Asked> {
    let id = ui.scope_id().with(("document", tab.key));
    let response: Response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Tab, true, is_shown, &tab.name));
    let back = if is_shown {
        look.shown
    } else if response.contains_pointer() {
        look.hover
    } else {
        look.strip
    };
    ui.painter().rect_filled(rect, CornerRadius::same(7), back);

    let cross = Rect::from_center_size(pos2(rect.right() - 5.0 - CROSS / 2.0, rect.center().y), vec2(CROSS, CROSS));
    let color = if is_shown { look.text } else { look.quiet };
    // The family of the text of this program: it knows all letters.
    let font = FontId::new(12.5, TextStyle::Body.resolve(ui.style()).family);
    let mut job = LayoutJob::simple_singleline(tab.name.clone(), font, color);
    job.wrap = TextWrapping::truncate_at_width((cross.left() - rect.left() - 14.0).max(8.0));
    let text = ui.painter().layout_job(job);
    ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - text.size().y / 2.0), text, color);

    let mut asked = None;
    if response.contains_pointer() || is_shown && !tab.edited {
        if small_button(ui, look, cross, ("close", tab.key), "Close", true) {
            asked = Some(Asked::Close(tab.key));
        }
    } else if tab.edited {
        ui.painter().circle_filled(cross.center(), 3.5, color);
    }
    let response = response.on_hover_text(&tab.name);
    if response.clicked_by(PointerButton::Middle) {
        return Some(Asked::Close(tab.key));
    }
    asked.or_else(|| (response.clicked() && !is_shown).then_some(Asked::Show(tab.key)))
}

/// A cross or a plus in a rounded square.
fn small_button(ui: &Ui, look: &Look, rect: Rect, name: impl std::hash::Hash + std::fmt::Debug, label: &str, cross: bool) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(name), Sense::click()).on_hover_cursor(CursorIcon::Default);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if response.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(5), if response.is_pointer_button_down_on() { look.press } else { look.hover });
    }
    let center: Pos2 = rect.center();
    let line = Stroke::new(1.3, if response.hovered() { look.text } else { look.quiet });
    let ends = if cross { [vec2(3.5, 3.5), vec2(3.5, -3.5)] } else { [vec2(5.5, 0.0), vec2(0.0, 5.5)] };
    for end in ends {
        ui.painter().line_segment([center - end, center + end], line);
    }
    response.on_hover_text(label).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_tab_goes_round() {
        let tabs = [3, 5, 9].map(|key| Tab { key, name: String::new(), edited: false });
        assert_eq!(neighbour(&tabs, 9, 1), Some(3));
        assert_eq!(neighbour(&tabs, 3, 2), Some(9));
        assert_eq!(neighbour(&tabs[..1], 3, 1), None);
        assert_eq!(neighbour(&tabs, 4, 1), None);
    }

    #[test]
    fn the_document_does_not_hear_the_keys_of_the_tabs() {
        let press = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let all = || vec![press(Key::Tab, egui::Modifiers::CTRL), press(Key::Tab, egui::Modifiers::NONE), press(Key::A, egui::Modifiers::CTRL)];
        let mut raw = egui::RawInput { events: all(), ..Default::default() };
        take_keys(&mut raw);
        assert_eq!(raw.events.len(), 3);
        DRAWN.store(2, Relaxed);
        take_keys(&mut raw);
        assert_eq!(raw.events, all()[1..]);
        assert_eq!(STEP.swap(NO_STEP, Relaxed), FORWARD);
        DRAWN.store(0, Relaxed);
    }

    #[test]
    fn tabs_share_the_strip() {
        assert_eq!(width_of(1000.0, 2), WIDEST);
        assert_eq!(width_of(1034.0, 10), 100.0);
        assert_eq!(width_of(300.0, 20), NARROWEST);
    }
}
