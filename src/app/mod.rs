//! Puts the widget on the screen edge and keeps it up to date.

mod controller;
mod files;
#[cfg(target_os = "linux")]
mod linux;
mod message;
mod placement;
mod press;
mod sampler;
mod settings;
mod stage;
mod state;
mod surface;
#[cfg(windows)]
mod takeover;
#[cfg(windows)]
mod uninstall;
#[cfg(windows)]
mod window;

#[cfg(target_os = "linux")]
pub use linux::run;
#[cfg(windows)]
pub use window::run;
