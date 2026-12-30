//! Puts the widget on the screen edge and keeps it up to date.

#[cfg(windows)]
mod controller;
#[cfg(windows)]
mod files;
mod placement;
mod press;
#[cfg(windows)]
mod sampler;
mod settings;
#[cfg(windows)]
mod stage;
mod state;
#[cfg(windows)]
mod surface;
#[cfg(windows)]
mod takeover;
#[cfg(windows)]
mod uninstall;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use window::run;
