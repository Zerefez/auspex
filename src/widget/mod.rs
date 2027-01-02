//! The states of the widget, put together from the features.

mod header;
mod hidden;
mod notice;
mod open;
mod peek;
#[cfg(target_os = "linux")]
mod popup;
mod programs;
mod settings;
mod shown;
mod snapshot;

#[cfg(target_os = "linux")]
pub use popup::Popup;
pub use shown::{Reading, Shown};
pub use snapshot::{Missing, Problem, Snapshot};

use crate::design_system::tokens::size;
use crate::design_system::{Side, Theme, Zoom};
use crate::features::programs::{List, Wish};
use crate::features::update;
use tiny_skia::Pixmap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Hidden,
    Peek,
    Open,
    Settings,
    Programs,
}

impl View {
    /// The full-size pages, which the user can switch between.
    pub fn is_page(self) -> bool {
        matches!(self, View::Open | View::Settings | View::Programs)
    }

    /// Whether it is about what the sensors read, and says it in numbers.
    pub fn shows_numbers(self) -> bool {
        matches!(self, View::Peek | View::Open)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Pin,
    Hide,
    Settings,
    Back,
    /// Installs the driver, or asks for the permission.
    GetMissing,
    StartWithWindows,
    OverFullScreen,
    Side(Side),
    Theme(Theme),
    Zoom(Zoom),
    Reading(Reading),
    CheckForUpdates,
    Update,
    /// Only reloads the program.
    Restart,
    /// Asks first, then removes the program and all that it changed.
    Uninstall,
    /// Opens the page with the programs. The numbers below are places in that list.
    Programs,
    Wish(usize, Wish),
    /// Closes a program that did not agree.
    End(usize),
    /// Starts a closed program again.
    Undo(usize),
    WakeAll,
    /// Moves the list by so many rows.
    Scroll(isize),
}

/// How to draw, and what the user has chosen.
#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub side: Side,
    /// 1.0 at 100 % display scaling.
    pub scale: f32,
    pub pinned: bool,
    pub theme: Theme,
    /// Already part of `scale`. This is for showing the choice.
    pub zoom: Zoom,
    pub shown: Shown,
    pub starts_with_windows: bool,
    pub over_full_screen: bool,
    /// The driver is being installed right now, or Linux asks for the password.
    pub installing: bool,
    pub update: update::Status,
    /// The topmost one that is visible in the list of programs.
    pub first_row: usize,
}

pub fn render(view: View, snapshot: &Snapshot, list: &List, style: Style) -> Pixmap {
    match view {
        View::Hidden => hidden::draw(snapshot, style),
        View::Peek => peek::draw(snapshot, style),
        View::Open => open::draw(snapshot, style),
        View::Settings => settings::draw(snapshot, style),
        View::Programs => programs::draw(snapshot, list, style, page_height(snapshot, style.shown)),
    }
}

/// The highest page. A longer list does not make it any higher.
fn page_height(snapshot: &Snapshot, shown: Shown) -> f32 {
    open::height(snapshot, shown).max(settings::height(snapshot))
}

/// How much room the widget needs from top to bottom, in design pixels. The pages count as
/// one, so the text keeps its size when the user goes between them.
pub fn height(view: View, snapshot: &Snapshot, shown: Shown) -> f32 {
    let content = match view {
        View::Hidden => return 0.0,
        View::Peek => peek::height(snapshot, shown),
        View::Open | View::Settings | View::Programs => page_height(snapshot, shown),
    };
    content + 2.0 * size::FLARE
}

/// Which button is at a point of the picture, in design pixels.
pub fn button_at(view: View, snapshot: &Snapshot, list: &List, style: Style, x: f32, y: f32) -> Option<Button> {
    let y = y - size::FLARE;
    let in_page = || match view {
        View::Hidden | View::Peek => None,
        View::Open => open::button_at(snapshot, style.shown, x, y),
        View::Settings => settings::button_at(snapshot, style.update, x, y),
        View::Programs => programs::button_at(list, style.first_row, page_height(snapshot, style.shown), x, y),
    };
    header::button_at(view, x, y).or_else(in_page)
}

/// The topmost visible program after the list has moved by some rows.
pub fn scroll(snapshot: &Snapshot, list: &List, style: Style, rows: isize) -> usize {
    let last = programs::last_first_row(list, page_height(snapshot, style.shown));
    style.first_row.saturating_add_signed(rows).min(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(shown: Shown) -> Style {
        Style {
            side: Side::Right,
            scale: 1.0,
            pinned: false,
            theme: Theme::Dark,
            zoom: Zoom::default(),
            shown,
            starts_with_windows: false,
            over_full_screen: false,
            installing: false,
            update: update::Status::Unknown,
            first_row: 0,
        }
    }

    #[test]
    fn the_button_is_only_there_while_something_is_missing() {
        let at = |view, problem| {
            let snapshot = Snapshot { problem, ..Default::default() };
            button_at(view, &snapshot, &List::default(), style(Shown::default()), 280.0, 90.0 + size::FLARE)
        };
        assert_eq!(at(View::Open, Some(Problem::NoDriver)), Some(Button::GetMissing));
        assert_eq!(at(View::Open, Some(Problem::NoFanDriver)), Some(Button::GetMissing));
        assert_eq!(at(View::Open, Some(Problem::NoCpuSensors)), None);
        assert_eq!(at(View::Open, None), None);
        assert_ne!(at(View::Settings, Some(Problem::NoDriver)), Some(Button::GetMissing));
    }

    #[test]
    fn a_missing_permission_does_not_hide_a_problem() {
        let snapshot =
            Snapshot { problem: Some(Problem::NoCpuSensors), needs_power_permission: true, ..Default::default() };
        assert_eq!(snapshot.missing(), Some(Missing::PowerPermission));
        assert_eq!(snapshot.status().1, "No CPU temperature");
    }

    #[test]
    fn pictures_are_as_tall_as_announced() {
        let shown = Shown::default().toggled(Reading::BuiltInGpu);
        let snapshot = Snapshot { has_built_in_gpu: true, problem: Some(Problem::NoDriver), ..Default::default() };
        for view in [View::Peek, View::Open, View::Programs] {
            let picture = render(view, &snapshot, &List::default(), style(shown));
            assert_eq!(picture.height() as f32, height(view, &snapshot, shown), "{view:?}");
        }
        assert_eq!(height(View::Settings, &snapshot, shown), height(View::Open, &snapshot, shown));
    }

    #[test]
    fn the_memory_leads_to_the_programs() {
        let buttons = |snapshot: &Snapshot, shown| {
            let at = |y| button_at(View::Open, snapshot, &List::default(), style(shown), 100.0, y as f32);
            let bottom = height(View::Open, snapshot, shown) as u32;
            (60..bottom).filter(|y| at(*y) == Some(Button::Programs)).count()
        };
        let snapshot = Snapshot::default();
        let missing = Snapshot { problem: Some(Problem::NoDriver), ..Default::default() };
        let without_cpu = Shown::default().toggled(Reading::Cpu);
        for (snapshot, shown) in [(&snapshot, Shown::default()), (&missing, Shown::default()), (&snapshot, without_cpu)]
        {
            assert_eq!(buttons(snapshot, shown), 84);
        }
        assert_eq!(buttons(&snapshot, Shown::default().toggled(Reading::Memory)), 0);
    }

    #[test]
    fn the_list_moves_no_further_than_its_ends() {
        let rows = |count| List { rows: vec![Default::default(); count], is_known: true, ..Default::default() };
        let snapshot = Snapshot::default();
        let style = style(Shown::default());
        let to = |count, first_row, by| scroll(&snapshot, &rows(count), Style { first_row, ..style }, by);
        assert_eq!((to(100, 0, -3), to(100, 0, 4), to(100, 4, -3)), (0, 4, 1));
        assert_eq!((to(3, 0, 5), to(0, 0, 5)), (0, 0));
        let last = to(100, 0, 1000);
        assert_eq!(to(100, last, 1), last);
        assert!((85..100).contains(&last), "the last page is full: {last}");
    }
}
