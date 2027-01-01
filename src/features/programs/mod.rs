//! The programs that run now, what they cost, and what the user wants done with them.

#[cfg_attr(target_os = "linux", path = "autostart_linux.rs")]
mod autostart;
mod book;
#[cfg_attr(target_os = "linux", path = "close_linux.rs")]
mod close;
mod command;
#[cfg_attr(target_os = "linux", path = "eyes_linux.rs")]
mod eyes;
mod family;
#[cfg(target_os = "linux")]
mod identity_linux;
mod list;
mod name;
#[cfg_attr(target_os = "linux", path = "nap_linux.rs")]
mod nap;
mod order;
mod path;
mod rules;
#[cfg_attr(target_os = "linux", path = "scan_linux.rs")]
mod scan;
#[cfg_attr(target_os = "linux", path = "system_linux.rs")]
mod system;
mod wake;
mod worker;

pub use autostart::{find as start_entries, Entry};
pub use command::Command;
pub use family::{families, Family, Starter};
pub use list::{List, Row, Status, Wish};
pub use rules::Limits;
pub use scan::Scanner;
pub use worker::Programs;

/// Lets all programs that the user closed start at sign-in again, as they did before. `file` is
/// where the user's choices are.
pub fn start_all_again(file: Option<std::path::PathBuf>) {
    book::Book::open(file).closed.iter().for_each(book::Closed::start_again);
}

/// One process, as a part of a program.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub id: crate::platform::processes::Identity,
    /// The number of the process that started it.
    pub parent: u32,
    /// It belongs to the system or another user.
    pub is_service: bool,
    /// On Windows in lower case. `None` if the system keeps it to itself.
    pub path: Option<String>,
    pub description: String,
    pub maker: String,
    /// It is Zervitor.
    pub is_own: bool,
    pub privileged: bool,
    pub critical: bool,
    pub has_hotkeys: bool,
    /// In bytes.
    pub memory: u64,
    /// How many processor cores it keeps busy.
    pub cores: f64,
    /// Bytes read and written a second.
    pub traffic: f64,
    pub on_taskbar: bool,
    pub on_screen: bool,
    /// It can have windows, but the desktop does not tell which.
    pub hides_windows: bool,
    pub has_sound: bool,
    pub owns_clipboard: bool,
    /// It is nothing that the user would know, such as a helper of the desktop.
    pub is_unknown: bool,
    /// A shell would notice that it is paused, and take its place.
    pub has_terminal: bool,
}

/// What a program does for the user at the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    OnScreen,
    /// It plays or records.
    Sound,
    Commands,
    /// What the user copied last comes from it, and may still have to be asked for.
    Clipboard,
    /// A program that it started still runs, such as a game.
    StartedOther,
    Busy,
    /// The desktop keeps its windows to itself, so it may be on the screen.
    Unknown,
    Nothing,
}
