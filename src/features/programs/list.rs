//! The programs as the page shows them.

use super::Use;

/// What the user wants done with a program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wish {
    #[default]
    Keep,
    /// Paused whenever nobody uses it.
    Pause,
    /// Closed, and not started together with Windows any more.
    Close,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    /// By itself, while the page was open.
    #[default]
    Ended,
    Runs(Use),
    Paused,
    /// The mouse or the keyboard would wait for it.
    CantPause,
    Closing,
    /// It said no, perhaps because something is not saved.
    WantsToStay,
    /// It was asked to close, and is still there.
    StillRuns,
    /// It was closed and runs again, started by this program if that is known.
    Back(Option<String>),
    Closed {
        /// Something would have started it again, and does not any more.
        kept_off: bool,
    },
    /// The same, but Zervitor could not switch off what starts it.
    ClosedForNow,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// What tells programs apart. Not for reading.
    pub key: String,
    pub name: String,
    /// In bytes.
    pub memory: u64,
    /// From 0 (nothing) to 1 (the whole processor).
    pub processor: f64,
    pub wish: Wish,
    pub status: Status,
    pub can_pause: bool,
    pub can_close: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub rows: Vec<Row>,
    /// How many more programs run that Zervitor does not touch.
    pub left_alone: usize,
    /// Whether anyone has looked yet.
    pub is_known: bool,
}
