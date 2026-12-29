#[cfg(windows)]
mod monitor;
mod registers;
mod section;
#[cfg(windows)]
mod sensor;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use monitor::CpuMonitor;
#[cfg(windows)]
pub use sensor::{is_supported, Clocks, CpuSensor};

use crate::design_system::components::Sample;
use crate::design_system::Tone;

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
