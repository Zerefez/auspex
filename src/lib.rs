//! Zervitor: a small system monitor that hides in the screen edge.
//!
//! Each layer may only use the ones below it:
//!
//! - `app`: the window, the sensor thread and the settings
//! - `widget`: the hidden, peek and open states
//! - `features`: one folder per reading or action
//! - `design_system`: colours, text styles and building blocks
//! - `platform`: small wrappers around Windows, and others with the same names around Linux

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("Zervitor only knows Windows and Linux.");

pub mod app;
pub mod design_system;
pub mod features;
#[cfg_attr(target_os = "linux", path = "platform/linux/mod.rs")]
pub mod platform;
pub mod widget;
