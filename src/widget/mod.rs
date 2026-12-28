//! The three states of the widget, put together from the features.

mod hidden;
mod open;
mod peek;
mod snapshot;

pub use open::{button_at, Button};
pub use snapshot::Snapshot;

use crate::design_system::Side;
use tiny_skia::Pixmap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Hidden,
    Peek,
    Open,
}

/// Where and how large to draw.
#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub side: Side,
    /// 1.0 at 100 % display scaling.
    pub scale: f32,
    pub pinned: bool,
}

pub fn render(view: View, snapshot: &Snapshot, style: Style) -> Pixmap {
    match view {
        View::Hidden => hidden::draw(snapshot, style),
        View::Peek => peek::draw(snapshot, style),
        View::Open => open::draw(snapshot, style),
    }
}
