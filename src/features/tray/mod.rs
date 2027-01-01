//! The menu, and on Windows also the icon in the taskbar.

#[cfg(windows)]
mod icon;
mod menu;
#[cfg(windows)]
mod popup;

#[cfg(windows)]
pub use icon::TrayIcon;
pub use menu::{items, Checked, Choice};
#[cfg(windows)]
pub use popup::show;
