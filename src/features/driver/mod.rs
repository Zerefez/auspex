//! The driver behind the sensors that Windows has no other way to read.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{install, is_installed, is_possible};
#[cfg(windows)]
pub use windows::{install, is_installed, is_possible};
