#[cfg(windows)]
mod amd;
#[cfg(windows)]
mod card;
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
mod nvidia;
mod section;
#[cfg(windows)]
mod sensor;

#[cfg(windows)]
pub use monitor::GpuMonitor;
#[cfg(windows)]
pub use sensor::GpuSensor;

use crate::design_system::components::Sample;
use crate::design_system::Tone;

#[derive(Clone, Default, PartialEq)]
pub struct GpuReading {
    pub name: String,
    /// Part of the CPU, whose power reading then covers both.
    pub built_in: bool,
    pub celsius: Option<f64>,
    pub load: Option<f64>,
    pub watts: Option<f64>,
    pub max_watts: Option<f64>,
    pub memory_gib: Option<f64>,
    pub fan_rpm: Option<f64>,
    pub fan_percent: Option<f64>,
    pub history: Vec<Sample>,
    pub tone: Tone,
}
