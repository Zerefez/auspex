//! Finds newer versions on GitHub, and installs one when the user asks for it.

#[cfg(windows)]
mod install;
#[cfg(windows)]
mod updater;
mod version;

#[cfg(windows)]
pub use install::{file_for, tidy_up};
#[cfg(windows)]
pub use updater::Updater;
pub use version::Version;

/// What is known about newer versions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Unknown,
    Checking,
    CheckFailed,
    Latest,
    Ready(Version),
    Installing(Version),
}
