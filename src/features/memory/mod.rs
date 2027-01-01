mod monitor;
mod section;
#[cfg_attr(target_os = "linux", path = "sensor_linux.rs")]
mod sensor;

pub use monitor::MemoryMonitor;
pub use section::{amount, Memory};
pub use sensor::read_memory;
#[cfg(windows)]
pub use sensor::usable;

use crate::design_system::Tone;

const GIB: f64 = (1u64 << 30) as f64;

/// In GiB, which Windows and most tools call GB.
#[derive(Clone, Default, PartialEq)]
pub struct MemoryReading {
    pub used: Option<f64>,
    /// What the system can use, a little less than what is installed.
    pub usable: Option<f64>,
    pub installed: Option<f64>,
    pub tone: Tone,
}

impl MemoryReading {
    pub fn percent(&self) -> Option<f64> {
        Some(self.used? / self.usable? * 100.0)
    }
}
