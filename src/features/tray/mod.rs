//! The icon by the clock, and the menu.

#[cfg_attr(target_os = "linux", path = "icon_linux.rs")]
mod icon;
mod menu;
#[cfg(windows)]
mod popup;

#[cfg(target_os = "linux")]
pub use icon::Event;
pub use icon::TrayIcon;
pub use menu::{items, Checked, Choice};
#[cfg(windows)]
pub use popup::show;
