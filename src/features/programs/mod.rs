//! The programs that run now, what they cost, and what the user wants done with them.

#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod book;
#[cfg(windows)]
mod close;
mod command;
#[cfg(windows)]
mod family;
#[cfg(target_os = "linux")]
mod linux;
mod list;
#[cfg(windows)]
mod name;
#[cfg(windows)]
mod nap;
#[cfg(windows)]
mod order;
#[cfg(windows)]
mod path;
#[cfg(windows)]
mod rules;
#[cfg(windows)]
mod scan;
#[cfg(windows)]
mod wake;
#[cfg(windows)]
mod worker;

#[cfg(windows)]
pub use autostart::{find as start_entries, Entry};
pub use command::Command;
#[cfg(windows)]
pub use family::{families, Family, Starter};
#[cfg(target_os = "linux")]
pub use linux::Programs;
pub use list::{List, Row, Status, Wish};
#[cfg(windows)]
pub use rules::Limits;
#[cfg(windows)]
pub use scan::Scanner;
#[cfg(windows)]
pub use worker::Programs;

/// Whether Zervitor can pause and close programs here. If not, nothing leads to their page.
pub const ARE_SUPPORTED: bool = cfg!(windows);

/// Lets all programs that the user closed start with Windows again, as they did before. `file`
/// is where the user's choices are.
#[cfg(windows)]
pub fn start_all_with_windows(file: Option<std::path::PathBuf>) {
    book::Book::open(file).closed.iter().for_each(book::Closed::start_with_windows);
}

/// One process, as a part of a program.
#[cfg(windows)]
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub id: crate::platform::processes::Identity,
    /// The number of the process that started it.
    pub parent: u32,
    /// It belongs to Windows or another user.
    pub is_service: bool,
    /// In lower case. `None` if Windows keeps it to itself.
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
    pub has_sound: bool,
    pub owns_clipboard: bool,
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
    Nothing,
}
