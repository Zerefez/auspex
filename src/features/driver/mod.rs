//! What the user has to agree to for some sensors: a driver on Windows, a permission on Linux.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{install, is_installed, is_possible, uninstall, was_allowed, IS_NEEDED};
#[cfg(windows)]
pub use windows::{install, is_installed, is_possible, IS_NEEDED};
