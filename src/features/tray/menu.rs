use crate::features::{programs, startup};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    ShowOrHide,
    Programs,
    Settings,
    LeftEdge,
    OverFullScreen,
    StartWithWindows,
    Restart,
    Quit,
}

/// Which items have a tick.
pub struct Checked {
    pub open: bool,
    pub left_edge: bool,
    pub over_full_screen: bool,
    pub start_with_windows: bool,
}

/// From top to bottom, each with its text and whether it has a tick.
pub fn items(checked: &Checked) -> Vec<(Choice, &'static str, bool)> {
    let mut items = vec![
        (Choice::ShowOrHide, if checked.open { "Hide" } else { "Open" }, false),
        (Choice::Programs, "Programs", false),
        (Choice::Settings, "Settings", false),
        (Choice::LeftEdge, "Left screen edge", checked.left_edge),
        (Choice::OverFullScreen, "Show over full-screen apps", checked.over_full_screen),
        (Choice::StartWithWindows, startup::NAME, checked.start_with_windows),
        (Choice::Restart, "Restart", false),
        (Choice::Quit, "Quit", false),
    ];
    items.retain(|(choice, ..)| *choice != Choice::Programs || programs::ARE_SUPPORTED);
    items
}
