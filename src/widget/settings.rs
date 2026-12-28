use super::header::{self, HEADER};
use super::shown::Reading;
use super::{Button, Style};
use crate::design_system::components::{background, heading, on_push_button, push_button, segments, switch};
use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Theme, Tone};
use tiny_skia::Pixmap;

const VERSION: &str = concat!("Version ", env!("CARGO_PKG_VERSION"));

const RIGHT: f32 = size::PANEL_WIDTH - size::MARGIN;
const THEMES_LEFT: f32 = RIGHT - Theme::ALL.len() as f32 * size::SEGMENT_WIDTH;

const ROW: f32 = 40.0;
const GROUP_TITLE: f32 = 42.0;
const GROUP_END: f32 = 8.0;
const ABOUT_HEIGHT: f32 = 68.0;

const fn group_height(rows: usize) -> f32 {
    GROUP_TITLE + rows as f32 * ROW + GROUP_END
}

const GENERAL: f32 = HEADER;
const STARTUP_ROW: f32 = GENERAL + GROUP_TITLE;
const THEME_ROW: f32 = STARTUP_ROW + ROW;
const TELEMETRY: f32 = GENERAL + group_height(2);
const ABOUT: f32 = TELEMETRY + group_height(Reading::ALL.len());
const RESTART_MIDDLE: f32 = ABOUT + ABOUT_HEIGHT / 2.0;
const HEIGHT: f32 = ABOUT + ABOUT_HEIGHT;

/// Every reading with the top of its row.
fn reading_rows() -> impl Iterator<Item = (Reading, f32)> {
    let top = |i: usize| TELEMETRY + GROUP_TITLE + i as f32 * ROW;
    Reading::ALL.into_iter().enumerate().map(move |(i, reading)| (reading, top(i)))
}

pub fn button_at(x: f32, y: f32) -> Option<Button> {
    let in_row = |top: f32| (top..top + ROW).contains(&y);
    if in_row(STARTUP_ROW) {
        return Some(Button::StartWithWindows);
    }
    if in_row(THEME_ROW) {
        let mut themes = Theme::ALL.into_iter().enumerate();
        let left = |i: usize| THEMES_LEFT + i as f32 * size::SEGMENT_WIDTH;
        return themes
            .find(|(i, _)| (left(*i)..left(*i) + size::SEGMENT_WIDTH).contains(&x))
            .map(|(_, theme)| Button::Theme(theme));
    }
    if on_push_button(RIGHT, RESTART_MIDDLE, x, y) {
        return Some(Button::Restart);
    }
    reading_rows().find(|(_, top)| in_row(*top)).map(|(reading, _)| Button::Reading(reading))
}

pub fn draw(style: Style) -> Pixmap {
    let mut c = Canvas::new(size::PANEL_WIDTH, HEIGHT, style.scale, style.theme);
    header::draw_settings(&mut c, style);

    group(&mut c, GENERAL, group_height(2), "General", "");
    label(&mut c, STARTUP_ROW, "Start with Windows");
    switch(&mut c, RIGHT, STARTUP_ROW + ROW / 2.0, style.starts_with_windows, false);
    label(&mut c, THEME_ROW, "Theme");
    let picked = Theme::ALL.iter().position(|t| *t == style.theme).unwrap_or_default();
    segments(&mut c, THEMES_LEFT, THEME_ROW + ROW / 2.0, &Theme::ALL.map(Theme::name), picked);

    group(&mut c, TELEMETRY, ABOUT - TELEMETRY, "Telemetry", "Shown in the widget");
    for (reading, top) in reading_rows() {
        label(&mut c, top, reading.name());
        switch(&mut c, RIGHT, top + ROW / 2.0, style.shown.has(reading), style.shown.is_last(reading));
    }

    let p = background(&mut c, ABOUT, size::PANEL_WIDTH, ABOUT_HEIGHT, Tone::Cool);
    c.text(size::MARGIN, ABOUT + 30.0, "Auspex", text::TITLE, p.ink);
    c.text(size::MARGIN, ABOUT + 48.0, VERSION, text::CAPTION, p.muted);
    push_button(&mut c, RIGHT, RESTART_MIDDLE, "Restart", false);
    c.frame(style.side);
    c.into_pixels()
}

fn group(c: &mut Canvas, y: f32, height: f32, title: &str, note: &str) {
    let p = background(c, y, size::PANEL_WIDTH, height, Tone::Cool);
    heading(c, y + 30.0, title, note, &p);
}

fn label(c: &mut Canvas, top: f32, name: &str) {
    let ink = c.colors().ink;
    c.text(size::MARGIN, top + ROW / 2.0 + 5.0, name, text::BODY, ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_answers_in_its_middle() {
        assert_eq!(button_at(100.0, STARTUP_ROW + 20.0), Some(Button::StartWithWindows));
        assert_eq!(button_at(THEMES_LEFT + 5.0, THEME_ROW + 20.0), Some(Button::Theme(Theme::Dark)));
        assert_eq!(button_at(RIGHT - 5.0, THEME_ROW + 20.0), Some(Button::Theme(Theme::Light)));
        assert_eq!(button_at(RIGHT - 40.0, RESTART_MIDDLE), Some(Button::Restart));
        for (reading, top) in reading_rows() {
            assert_eq!(button_at(300.0, top + 20.0), Some(Button::Reading(reading)));
        }
    }

    #[test]
    fn nothing_happens_between_the_rows() {
        assert_eq!(button_at(50.0, THEME_ROW + 20.0), None);
        assert_eq!(button_at(300.0, TELEMETRY + 20.0), None);
        assert_eq!(button_at(100.0, RESTART_MIDDLE), None);
    }
}
