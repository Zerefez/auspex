use super::header::{self, HEADER};
use super::shown::Reading;
use super::{Button, Snapshot, Style};
use crate::design_system::components::{background, heading, on_push_button, push_button, segments, switch};
use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Theme, Tone, Zoom};
use crate::features::update::{Status, Version};
use tiny_skia::Pixmap;

const RIGHT: f32 = size::PANEL_WIDTH - size::MARGIN;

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
const ZOOM_ROW: f32 = THEME_ROW + ROW;
const TELEMETRY: f32 = GENERAL + group_height(3);

/// Where a row of choices starts, so that it ends at `RIGHT`.
const fn choices_left(count: usize) -> f32 {
    RIGHT - count as f32 * size::SEGMENT_WIDTH
}

fn choice_at<T: Copy>(all: &[T], x: f32) -> Option<T> {
    let from_left = (x - choices_left(all.len())) / size::SEGMENT_WIDTH;
    if from_left < 0.0 {
        return None;
    }
    all.get(from_left as usize).copied()
}

/// Every reading that this PC has, with the top of its row.
fn reading_rows(snapshot: &Snapshot) -> impl Iterator<Item = (Reading, f32)> + '_ {
    let top = |i: usize| TELEMETRY + GROUP_TITLE + i as f32 * ROW;
    let readings = Reading::ALL.into_iter().filter(|reading| snapshot.has(*reading));
    readings.enumerate().map(move |(i, reading)| (reading, top(i)))
}

pub fn height(snapshot: &Snapshot) -> f32 {
    about(snapshot) + ABOUT_HEIGHT
}

/// Where the last part starts, below the readings.
fn about(snapshot: &Snapshot) -> f32 {
    TELEMETRY + group_height(reading_rows(snapshot).count())
}

/// The line below the name, and the button beside it. A busy one can't be used now.
fn about_text(update: Status) -> (String, &'static str, Option<Button>) {
    let now = Version::current();
    let restart = ("Restart", Some(Button::Restart));
    let (line, (name, button)) = match update {
        Status::Unknown => (format!("Version {now}"), restart),
        Status::CheckFailed => (format!("Version {now}, could not check"), restart),
        Status::Latest => (format!("Version {now}, up to date"), restart),
        Status::Ready(new) => (format!("Version {new} is ready"), ("Update", Some(Button::Update))),
        Status::Installing(new) => (format!("Getting version {new}"), ("Updating", None)),
    };
    (line, name, button)
}

fn about_button(snapshot: &Snapshot) -> f32 {
    about(snapshot) + ABOUT_HEIGHT / 2.0
}

pub fn button_at(snapshot: &Snapshot, update: Status, x: f32, y: f32) -> Option<Button> {
    let in_row = |top: f32| (top..top + ROW).contains(&y);
    if in_row(STARTUP_ROW) {
        return Some(Button::StartWithWindows);
    }
    if in_row(THEME_ROW) {
        return choice_at(&Theme::ALL, x).map(Button::Theme);
    }
    if in_row(ZOOM_ROW) {
        return choice_at(&Zoom::ALL, x).map(Button::Zoom);
    }
    if on_push_button(RIGHT, about_button(snapshot), x, y) {
        return about_text(update).2;
    }
    reading_rows(snapshot).find(|(_, top)| in_row(*top)).map(|(reading, _)| Button::Reading(reading))
}

pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    let about = about(snapshot);
    let mut c = Canvas::new(size::PANEL_WIDTH, height(snapshot), style.scale, style.theme);
    header::draw_settings(&mut c, style);

    group(&mut c, GENERAL, group_height(3), "General", "");
    label(&mut c, STARTUP_ROW, "Start with Windows");
    switch(&mut c, RIGHT, STARTUP_ROW + ROW / 2.0, style.starts_with_windows, false);
    choices(&mut c, THEME_ROW, "Theme", &Theme::ALL, Theme::name, style.theme);
    choices(&mut c, ZOOM_ROW, "Size", &Zoom::ALL, Zoom::name, style.zoom);

    group(&mut c, TELEMETRY, about - TELEMETRY, "Telemetry", "Shown in the widget");
    for (reading, top) in reading_rows(snapshot) {
        label(&mut c, top, reading.name());
        switch(&mut c, RIGHT, top + ROW / 2.0, style.shown.has(reading), style.shown.is_last(reading));
    }

    let (line, name, button) = about_text(style.update);
    let p = background(&mut c, about, size::PANEL_WIDTH, ABOUT_HEIGHT, Tone::Cool);
    c.text(size::MARGIN, about + 30.0, "Auspex", text::TITLE, p.ink);
    c.text(size::MARGIN, about + 48.0, &line, text::CAPTION, p.muted);
    push_button(&mut c, RIGHT, about_button(snapshot), name, button.is_none());
    c.into_panel(style.side)
}

fn group(c: &mut Canvas, y: f32, height: f32, title: &str, note: &str) {
    let p = background(c, y, size::PANEL_WIDTH, height, Tone::Cool);
    heading(c, y + 30.0, title, note, &p);
}

fn choices<T: Copy + PartialEq>(c: &mut Canvas, top: f32, title: &str, all: &[T], name: fn(T) -> &'static str, now: T) {
    label(c, top, title);
    let names: Vec<_> = all.iter().copied().map(name).collect();
    let picked = all.iter().position(|choice| *choice == now).unwrap_or_default();
    segments(c, choices_left(all.len()), top + ROW / 2.0, &names, picked);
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
        for has_built_in_gpu in [false, true] {
            let s = Snapshot { has_built_in_gpu, ..Default::default() };
            assert_eq!(button_at(&s, Status::Latest, 100.0, STARTUP_ROW + 20.0), Some(Button::StartWithWindows));
            assert_eq!(
                button_at(&s, Status::Latest, choices_left(2) + 5.0, THEME_ROW + 20.0),
                Some(Button::Theme(Theme::Dark))
            );
            assert_eq!(button_at(&s, Status::Latest, RIGHT - 5.0, THEME_ROW + 20.0), Some(Button::Theme(Theme::Light)));
            for (i, zoom) in Zoom::ALL.into_iter().enumerate() {
                let middle = choices_left(3) + (i as f32 + 0.5) * size::SEGMENT_WIDTH;
                assert_eq!(button_at(&s, Status::Latest, middle, ZOOM_ROW + 20.0), Some(Button::Zoom(zoom)));
            }
            assert_eq!(button_at(&s, Status::Latest, RIGHT - 40.0, about_button(&s)), Some(Button::Restart));
            for (reading, top) in reading_rows(&s) {
                assert_eq!(button_at(&s, Status::Latest, 300.0, top + 20.0), Some(Button::Reading(reading)));
            }
        }
    }

    #[test]
    fn nothing_happens_between_the_rows() {
        let s = Snapshot::default();
        assert_eq!(button_at(&s, Status::Latest, 50.0, THEME_ROW + 20.0), None);
        assert_eq!(button_at(&s, Status::Latest, choices_left(3) - 1.0, ZOOM_ROW + 20.0), None);
        assert_eq!(button_at(&s, Status::Latest, RIGHT + 1.0, ZOOM_ROW + 20.0), None);
        assert_eq!(button_at(&s, Status::Latest, 300.0, TELEMETRY + 20.0), None);
        assert_eq!(button_at(&s, Status::Latest, 100.0, about_button(&s)), None);
    }

    #[test]
    fn the_last_button_follows_the_update() {
        let s = Snapshot::default();
        let new = Version(9999, 0, 0);
        let at = |update| button_at(&s, update, RIGHT - 40.0, about_button(&s));
        assert_eq!(at(Status::Unknown), Some(Button::Restart));
        assert_eq!(at(Status::CheckFailed), Some(Button::Restart));
        assert_eq!(at(Status::Ready(new)), Some(Button::Update));
        assert_eq!(at(Status::Installing(new)), None);
    }

    #[test]
    fn built_in_graphics_has_a_row_only_besides_a_separate_card() {
        let listed = |has_built_in_gpu| {
            let s = Snapshot { has_built_in_gpu, ..Default::default() };
            let listed = reading_rows(&s).any(|(reading, _)| reading == Reading::BuiltInGpu);
            listed
        };
        assert!(listed(true) && !listed(false));
    }
}
