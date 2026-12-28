//! One folder per thing the widget shows or does. Features may use the design
//! system and the platform layer, but not each other's sensors.

mod cell;
pub mod cpu;
#[cfg(windows)]
pub mod driver;
pub mod fans;
pub mod format;
pub mod gpu;
mod history;
mod limits;
pub mod memory;
pub mod power;
pub mod programs;
#[cfg(windows)]
pub mod startup;
#[cfg(windows)]
pub mod tray;
pub mod update;

pub use cell::Cell;

use crate::design_system::Canvas;

/// Anything that can be shown in the widget. To add a reading, implement this and
/// list it in `widget::Snapshot`.
pub trait Section {
    fn cell(&self) -> Cell;
    fn height(&self) -> f32;
    fn draw(&self, c: &mut Canvas, y: f32);

    /// What the panel's title says when this is the most serious reading.
    fn alert(&self) -> Option<&'static str> {
        None
    }
}
