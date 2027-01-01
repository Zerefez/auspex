//! Starts the widget when the user signs in.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{disable, enable, is_enabled};
#[cfg(windows)]
pub use windows::{disable, enable, is_enabled, replace};

/// What this is called in the menu and the settings.
pub const NAME: &str = if cfg!(windows) { "Start with Windows" } else { "Start at sign-in" };
