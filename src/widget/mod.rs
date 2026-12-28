//! The states of the widget, put together from the features.

mod header;
mod hidden;
mod notice;
mod open;
mod peek;
mod settings;
mod shown;
mod snapshot;

pub use shown::{Reading, Shown};
pub use snapshot::{Problem, Snapshot};

use crate::design_system::{Side, Theme};
use tiny_skia::Pixmap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Hidden,
    Peek,
    Open,
    Settings,
}

impl View {
    /// The full-size pages, which the user can switch between.
    pub fn is_page(self) -> bool {
        matches!(self, View::Open | View::Settings)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Pin,
    Hide,
    Settings,
    Back,
    InstallDriver,
    StartWithWindows,
    Theme(Theme),
    Reading(Reading),
    Restart,
}

/// How to draw, and what the user has chosen.
#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub side: Side,
    /// 1.0 at 100 % display scaling.
    pub scale: f32,
    pub pinned: bool,
    pub theme: Theme,
    pub shown: Shown,
    pub starts_with_windows: bool,
    /// PawnIO is being installed right now.
    pub installing: bool,
}

pub fn render(view: View, snapshot: &Snapshot, style: Style) -> Pixmap {
    match view {
        View::Hidden => hidden::draw(snapshot, style),
        View::Peek => peek::draw(snapshot, style),
        View::Open => open::draw(snapshot, style),
        View::Settings => settings::draw(style),
    }
}

/// Which button is at a point, in design pixels.
pub fn button_at(view: View, problem: Option<Problem>, x: f32, y: f32) -> Option<Button> {
    let in_page = || match view {
        View::Settings => settings::button_at(x, y),
        View::Open if problem.is_some_and(Problem::needs_driver) => notice::button_at(x, y),
        _ => None,
    };
    header::button_at(view, x, y).or_else(in_page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_install_button_is_only_there_without_the_driver() {
        let at = |view, problem| button_at(view, problem, 280.0, 90.0);
        assert_eq!(at(View::Open, Some(Problem::NoDriver)), Some(Button::InstallDriver));
        assert_eq!(at(View::Open, Some(Problem::NoFanDriver)), Some(Button::InstallDriver));
        assert_eq!(at(View::Open, Some(Problem::NoCpuSensors)), None);
        assert_eq!(at(View::Open, None), None);
        assert_ne!(at(View::Settings, Some(Problem::NoDriver)), Some(Button::InstallDriver));
    }
}
