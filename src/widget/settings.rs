use super::header::{self, HEADER};
use super::shown::Reading;
use super::{Button, Snapshot, Style};
use crate::design_system::components::{
    background, heading, on_push_button, push_button, segment_at, segments, switch, Pick, Push,
};
use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Side, Theme, Tone, Zoom};
use crate::features::startup;
use crate::features::update::{Status, Version};
use tiny_skia::Pixmap;

const RIGHT: f32 = size::PANEL_WIDTH - size::MARGIN;

const ROW: f32 = 36.0;
const GROUP_TITLE: f32 = 42.0;
const GROUP_END: f32 = 8.0;
const ABOUT_ROW: f32 = 52.0;
const ABOUT_EDGE: f32 = 8.0;
const ABOUT_HEIGHT: f32 = 3.0 * ABOUT_ROW + 2.0 * ABOUT_EDGE;

const fn group_height(rows: usize) -> f32 {
    GROUP_TITLE + rows as f32 * ROW + GROUP_END
}

const GENERAL: f32 = HEADER;
const STARTUP_ROW: f32 = GENERAL + GROUP_TITLE;
const FULL_SCREEN_ROW: f32 = STARTUP_ROW + ROW;
const SIDE_ROW: f32 = FULL_SCREEN_ROW + ROW;
const THEME_ROW: f32 = SIDE_ROW + ROW;
const ZOOM_ROW: f32 = THEME_ROW + ROW;
const GENERAL_HEIGHT: f32 = group_height(5);
const TELEMETRY: f32 = GENERAL + GENERAL_HEIGHT;

/// Where a row of choices starts, so that it ends at `RIGHT`.
const fn choices_left(count: usize) -> f32 {
    RIGHT - count as f32 * size::SEGMENT.0
}

fn choice_at<T: Copy>(all: &[T], x: f32) -> Option<T> {
    segment_at(choices_left(all.len()), size::SEGMENT.0, all.len(), x).map(|place| all[place])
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

/// The line below the version, and the button beside it if there is one.
fn update_text(update: Status) -> (String, Option<(&'static str, Push)>) {
    let check = Some(("Check", Push::Quiet));
    match update {
        Status::Unknown => (String::new(), check),
        Status::Managed(manager) => (format!("To update: {}", manager.command()), None),
        Status::ByHand => ("github.com/Zerefez/zervitor".into(), None),
        Status::Checking => ("Looking for a newer version".into(), Some(("Checking", Push::Busy))),
        Status::CheckFailed => ("Could not look for updates".into(), check),
        Status::Latest => ("Up to date".into(), check),
        Status::Ready(new) => (format!("Version {new} is ready"), Some(("Update", Push::Main))),
        Status::Installing(new) => (format!("Getting version {new}"), Some(("Updating", Push::Busy))),
    }
}

fn update_button(update: Status) -> Option<Button> {
    match update {
        Status::Ready(_) => Some(Button::Update),
        Status::Managed(_) | Status::ByHand | Status::Checking | Status::Installing(_) => None,
        Status::Unknown | Status::CheckFailed | Status::Latest => Some(Button::CheckForUpdates),
    }
}

/// The same for removing the program, which some tools have to do themselves.
fn uninstall_text(update: Status) -> (String, Option<(&'static str, Push)>) {
    match update {
        Status::Managed(manager) if manager.uninstalls_all() => (format!("To remove: {}", manager.uninstall()), None),
        Status::Installing(_) => ("Removes it from this PC".into(), Some(("Uninstall", Push::Busy))),
        _ => ("Removes it from this PC".into(), Some(("Uninstall", Push::Quiet))),
    }
}

fn uninstall_button(update: Status) -> Option<Button> {
    let is_usable = uninstall_text(update).1.is_some_and(|(_, push)| push != Push::Busy);
    is_usable.then_some(Button::Uninstall)
}

/// The middle of the row with the version, and of those below it.
fn about_rows(snapshot: &Snapshot) -> [f32; 3] {
    let first = about(snapshot) + ABOUT_EDGE + ABOUT_ROW / 2.0;
    [first, first + ABOUT_ROW, first + 2.0 * ABOUT_ROW]
}

pub fn button_at(snapshot: &Snapshot, update: Status, x: f32, y: f32) -> Option<Button> {
    let in_row = |top: f32| (top..top + ROW).contains(&y);
    if in_row(STARTUP_ROW) {
        return Some(Button::StartWithWindows);
    }
    if in_row(FULL_SCREEN_ROW) {
        return Some(Button::OverFullScreen);
    }
    if in_row(SIDE_ROW) {
        return choice_at(&Side::ALL, x).map(Button::Side);
    }
    if in_row(THEME_ROW) {
        return choice_at(&Theme::ALL, x).map(Button::Theme);
    }
    if in_row(ZOOM_ROW) {
        return choice_at(&Zoom::ALL, x).map(Button::Zoom);
    }
    let [update_row, restart_row, uninstall_row] = about_rows(snapshot);
    if on_push_button(RIGHT, update_row, x, y) {
        return update_button(update);
    }
    if on_push_button(RIGHT, restart_row, x, y) {
        return Some(Button::Restart);
    }
    if on_push_button(RIGHT, uninstall_row, x, y) {
        return uninstall_button(update);
    }
    reading_rows(snapshot).find(|(_, top)| in_row(*top)).map(|(reading, _)| Button::Reading(reading))
}

pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    let about = about(snapshot);
    let mut c = Canvas::new(size::PANEL_WIDTH, height(snapshot), style.scale, style.theme);
    header::draw_page(&mut c, "Settings", style);

    group(&mut c, GENERAL, GENERAL_HEIGHT, "General", "");
    label(&mut c, STARTUP_ROW, startup::NAME);
    switch(&mut c, RIGHT, STARTUP_ROW + ROW / 2.0, style.starts_with_windows, false);
    label(&mut c, FULL_SCREEN_ROW, "Show over full-screen apps");
    switch(&mut c, RIGHT, FULL_SCREEN_ROW + ROW / 2.0, style.over_full_screen, false);
    choices(&mut c, SIDE_ROW, "Screen edge", &Side::ALL, Side::name, style.side);
    choices(&mut c, THEME_ROW, "Theme", &Theme::ALL, Theme::name, style.theme);
    choices(&mut c, ZOOM_ROW, "Size", &Zoom::ALL, Zoom::name, style.zoom);

    group(&mut c, TELEMETRY, about - TELEMETRY, "Telemetry", "Shown in the widget");
    for (reading, top) in reading_rows(snapshot) {
        label(&mut c, top, reading.name());
        switch(&mut c, RIGHT, top + ROW / 2.0, style.shown.has(reading), style.shown.is_last(reading));
    }

    background(&mut c, about, size::PANEL_WIDTH, ABOUT_HEIGHT, Tone::Cool);
    let [update_row, restart_row, uninstall_row] = about_rows(snapshot);
    let (line, button) = update_text(style.update);
    about_row(&mut c, update_row, &format!("Zervitor {}", Version::current()), &line);
    if let Some((name, push)) = button {
        push_button(&mut c, RIGHT, update_row, name, push);
    }
    about_row(&mut c, restart_row, "Restart", "Only reloads the app");
    push_button(&mut c, RIGHT, restart_row, "Restart", Push::Quiet);
    let (line, button) = uninstall_text(style.update);
    about_row(&mut c, uninstall_row, "Uninstall", &line);
    if let Some((name, push)) = button {
        push_button(&mut c, RIGHT, uninstall_row, name, push);
    }
    c.into_panel(style.side)
}

fn group(c: &mut Canvas, y: f32, height: f32, title: &str, note: &str) {
    let p = background(c, y, size::PANEL_WIDTH, height, Tone::Cool);
    heading(c, y + 30.0, title, note, &p);
}

fn choices<T: Copy + PartialEq>(c: &mut Canvas, top: f32, title: &str, all: &[T], name: fn(T) -> &'static str, now: T) {
    label(c, top, title);
    let look = |choice: &T| (name(*choice), if *choice == now { Pick::Picked } else { Pick::Free });
    let looks: Vec<_> = all.iter().map(look).collect();
    segments(c, choices_left(all.len()), top + ROW / 2.0, size::SEGMENT, &looks);
}

fn about_row(c: &mut Canvas, middle: f32, title: &str, line: &str) {
    let colors = c.colors();
    c.text(size::MARGIN, middle - 3.0, title, text::TITLE, colors.ink);
    c.text(size::MARGIN, middle + 15.0, line, text::CAPTION, colors.muted);
}

fn label(c: &mut Canvas, top: f32, name: &str) {
    let ink = c.colors().ink;
    c.text(size::MARGIN, top + ROW / 2.0 + 5.0, name, text::BODY, ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::update::Manager;
    #[test]
    fn every_row_answers_in_its_middle() {
        for has_built_in_gpu in [false, true] {
            let s = Snapshot { has_built_in_gpu, ..Default::default() };
            assert_eq!(button_at(&s, Status::Latest, 100.0, STARTUP_ROW + 20.0), Some(Button::StartWithWindows));
            assert_eq!(button_at(&s, Status::Latest, 100.0, FULL_SCREEN_ROW + 20.0), Some(Button::OverFullScreen));
            for (x, side) in [(choices_left(2) + 5.0, Side::Left), (RIGHT - 5.0, Side::Right)] {
                assert_eq!(button_at(&s, Status::Latest, x, SIDE_ROW + 20.0), Some(Button::Side(side)));
            }
            assert_eq!(
                button_at(&s, Status::Latest, choices_left(2) + 5.0, THEME_ROW + 20.0),
                Some(Button::Theme(Theme::Dark))
            );
            assert_eq!(button_at(&s, Status::Latest, RIGHT - 5.0, THEME_ROW + 20.0), Some(Button::Theme(Theme::Light)));
            for (i, zoom) in Zoom::ALL.into_iter().enumerate() {
                let middle = choices_left(3) + (i as f32 + 0.5) * size::SEGMENT.0;
                assert_eq!(button_at(&s, Status::Latest, middle, ZOOM_ROW + 20.0), Some(Button::Zoom(zoom)));
            }
            for (reading, top) in reading_rows(&s) {
                assert_eq!(button_at(&s, Status::Latest, 300.0, top + 20.0), Some(Button::Reading(reading)));
            }
        }
    }

    #[test]
    fn nothing_happens_between_the_rows() {
        let s = Snapshot::default();
        assert_eq!(button_at(&s, Status::Latest, 50.0, SIDE_ROW + 20.0), None);
        assert_eq!(button_at(&s, Status::Latest, 50.0, THEME_ROW + 20.0), None);
        assert_eq!(button_at(&s, Status::Latest, choices_left(3) - 1.0, ZOOM_ROW + 20.0), None);
        assert_eq!(button_at(&s, Status::Latest, RIGHT + 1.0, ZOOM_ROW + 20.0), None);
        assert_eq!(button_at(&s, Status::Latest, 300.0, TELEMETRY + 20.0), None);
        assert_eq!(button_at(&s, Status::Latest, 100.0, about_rows(&s)[1]), None);
    }

    #[test]
    fn updating_restarting_and_uninstalling_are_apart() {
        let s = Snapshot::default();
        let new = Version(9999, 0, 0);
        let [update_row, restart_row, uninstall_row] = about_rows(&s);
        for (update, button) in [
            (Status::Unknown, Some(Button::CheckForUpdates)),
            (Status::Managed(Manager::Scoop), None),
            (Status::Managed(Manager::Chocolatey), None),
            (Status::Managed(Manager::Winget), None),
            (Status::ByHand, None),
            (Status::Checking, None),
            (Status::CheckFailed, Some(Button::CheckForUpdates)),
            (Status::Latest, Some(Button::CheckForUpdates)),
            (Status::Ready(new), Some(Button::Update)),
            (Status::Installing(new), None),
        ] {
            assert_eq!(button_at(&s, update, RIGHT - 40.0, update_row), button);
            let answers = update_text(update).1.is_some_and(|(_, push)| push != Push::Busy);
            assert_eq!(answers, button.is_some());
            assert_eq!(button_at(&s, update, RIGHT - 40.0, restart_row), Some(Button::Restart));
            let is_free =
                !matches!(update, Status::Managed(Manager::Scoop | Manager::Chocolatey) | Status::Installing(_));
            assert_eq!(button_at(&s, update, RIGHT - 40.0, uninstall_row), is_free.then_some(Button::Uninstall));
        }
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
