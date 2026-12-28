//! Edge monitor: a small system monitor that hides in the screen edge.
//!
//! Each layer may only use the ones below it:
//!
//! - `app`: the window, the sensor thread and the settings
//! - `widget`: the hidden, peek and open states
//! - `features`: one folder per reading or action
//! - `design_system`: colours, text styles and building blocks
//! - `platform`: small wrappers around Windows

#![cfg_attr(not(windows), allow(dead_code))] // chip decoding is only used on Windows

pub mod app;
pub mod design_system;
pub mod features;
#[cfg(windows)]
pub mod platform;
pub mod widget;
