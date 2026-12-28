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

use crate::design_system::tokens::size;
use crate::design_system::{Side, Theme, Zoom};
use crate::features::update;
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
    Zoom(Zoom),
    Reading(Reading),
    CheckForUpdates,
    Update,
    /// Only reloads the program.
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
    /// Already part of `scale`. This is for showing the choice.
    pub zoom: Zoom,
    pub shown: Shown,
    pub starts_with_windows: bool,
    /// PawnIO is being installed right now.
    pub installing: bool,
    pub update: update::Status,
}

pub fn render(view: View, snapshot: &Snapshot, style: Style) -> Pixmap {
    match view {
        View::Hidden => hidden::draw(snapshot, style),
        View::Peek => peek::draw(snapshot, style),
        View::Open => open::draw(snapshot, style),
        View::Settings => settings::draw(snapshot, style),
    }
}

/// How much room the widget needs from top to bottom, in design pixels. The pages count as
/// one, so the text keeps its size when the user goes between them.
pub fn height(view: View, snapshot: &Snapshot, shown: Shown) -> f32 {
    let content = match view {
        View::Hidden => return 0.0,
        View::Peek => peek::height(snapshot, shown),
        View::Open | View::Settings => open::height(snapshot, shown).max(settings::height(snapshot)),
    };
    content + 2.0 * size::FLARE
}

/// Which button is at a point of the picture, in design pixels.
pub fn button_at(view: View, snapshot: &Snapshot, update: update::Status, x: f32, y: f32) -> Option<Button> {
    let y = y - size::FLARE;
    let in_page = || match view {
        View::Settings => settings::button_at(snapshot, update, x, y),
        View::Open if snapshot.problem.is_some_and(Problem::needs_driver) => notice::button_at(x, y),
        _ => None,
    };
    header::button_at(view, x, y).or_else(in_page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_install_button_is_only_there_without_the_driver() {
        let at = |view, problem| {
            button_at(
                view,
                &Snapshot { problem, ..Default::default() },
                update::Status::Unknown,
                280.0,
                90.0 + size::FLARE,
            )
        };
        assert_eq!(at(View::Open, Some(Problem::NoDriver)), Some(Button::InstallDriver));
        assert_eq!(at(View::Open, Some(Problem::NoFanDriver)), Some(Button::InstallDriver));
        assert_eq!(at(View::Open, Some(Problem::NoCpuSensors)), None);
        assert_eq!(at(View::Open, None), None);
        assert_ne!(at(View::Settings, Some(Problem::NoDriver)), Some(Button::InstallDriver));
    }

    #[test]
    fn pictures_are_as_tall_as_announced() {
        let shown = Shown::default().toggled(Reading::BuiltInGpu);
        let snapshot = Snapshot { has_built_in_gpu: true, problem: Some(Problem::NoDriver), ..Default::default() };
        let style = Style {
            side: Side::Right,
            scale: 1.0,
            pinned: false,
            theme: Theme::Dark,
            zoom: Zoom::default(),
            shown,
            starts_with_windows: false,
            installing: false,
            update: update::Status::Unknown,
        };
        for view in [View::Peek, View::Open] {
            let picture = render(view, &snapshot, style);
            assert_eq!(picture.height() as f32, height(view, &snapshot, shown), "{view:?}");
        }
        assert_eq!(height(View::Settings, &snapshot, shown), height(View::Open, &snapshot, shown));
    }
}
