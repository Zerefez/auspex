#[cfg(windows)]
mod graphics;
mod monitor;
#[cfg(windows)]
mod registers;
mod section;
#[cfg_attr(target_os = "linux", path = "sensor_linux.rs")]
mod sensor;
#[cfg(windows)]
mod windows;

pub use monitor::CpuMonitor;
#[cfg(target_os = "linux")]
pub use sensor::energy_counters;
pub use sensor::{is_supported, CpuSensor};

use crate::design_system::components::Sample;
use crate::design_system::Tone;

/// Anything above is a mistake.
const HIGHEST_MEGAHERTZ: f64 = 8000.0;

/// In MHz. `effective` counts sleeping cores as zero.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clocks {
    pub average: Option<f64>,
    pub fastest: Option<f64>,
    pub effective: Option<f64>,
}

fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

/// What a CPU knows about the graphics built into it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BuiltInGraphics {
    pub celsius: Option<f64>,
    /// Already part of the CPU's own.
    pub watts: Option<f64>,
}

#[derive(Clone, Default, PartialEq)]
pub struct CpuReading {
    pub name: String,
    pub celsius: Option<f64>,
    pub load: Option<f64>,
    pub watts: Option<f64>,
    /// The watts leave out built-in graphics, as on ARM.
    pub cores_only: bool,
    pub megahertz: Option<f64>,
    pub history: Vec<Sample>,
    pub tone: Tone,
}
