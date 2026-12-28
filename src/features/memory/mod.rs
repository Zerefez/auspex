#[cfg(windows)]
mod monitor;
mod section;

pub use section::{amount, Memory};

#[cfg(windows)]
pub use monitor::{read_memory, usable, MemoryMonitor};

use crate::design_system::Tone;

/// In GiB, which Windows and most tools call GB.
#[derive(Clone, Default, PartialEq)]
pub struct MemoryReading {
    pub used: Option<f64>,
    /// What Windows can use, a little less than what is installed.
    pub usable: Option<f64>,
    pub installed: Option<f64>,
    pub tone: Tone,
}

impl MemoryReading {
    pub fn percent(&self) -> Option<f64> {
        Some(self.used? / self.usable? * 100.0)
    }
}
