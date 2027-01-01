mod board;
#[cfg(windows)]
mod counters;
#[cfg(windows)]
mod detect;
mod section;
#[cfg_attr(target_os = "linux", path = "sensor_linux.rs")]
mod sensor;

pub use section::Fans;
#[cfg(windows)]
pub use sensor::FanChip;
pub use sensor::FanMonitor;

/// Fans connected to the motherboard, in rpm.
#[derive(Clone, Default, PartialEq)]
pub struct BoardFans {
    pub cpu: Option<f64>,
    pub pump: Option<f64>,
}
