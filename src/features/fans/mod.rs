mod board;
mod counters;
#[cfg(windows)]
mod detect;
mod section;
#[cfg(windows)]
mod sensor;

pub use section::Fans;
#[cfg(windows)]
pub use sensor::{FanChip, FanMonitor};

/// Fans connected to the motherboard, in rpm.
#[derive(Clone, Default, PartialEq)]
pub struct BoardFans {
    pub cpu: Option<f64>,
    pub pump: Option<f64>,
}
