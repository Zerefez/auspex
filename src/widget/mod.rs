//! The states of the widget, put together from the features.

mod header;
mod hidden;
mod open;
mod peek;
mod settings;
mod shown;
mod snapshot;

pub use shown::{Reading, Shown};
pub use snapshot::Snapshot;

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
    StartWithWindows,
    Theme(Theme),
    Reading(Reading),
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
pub fn button_at(view: View, x: f32, y: f32) -> Option<Button> {
    let in_page = || (view == View::Settings).then(|| settings::button_at(x, y)).flatten();
    header::button_at(view, x, y).or_else(in_page)
}
