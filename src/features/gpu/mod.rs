#[cfg(windows)]
mod amd;
#[cfg_attr(target_os = "linux", path = "card_linux.rs")]
mod card;
mod monitor;
#[cfg(windows)]
mod nvidia;
#[cfg(target_os = "linux")]
mod nvml;
mod section;
#[cfg_attr(target_os = "linux", path = "sensor_linux.rs")]
mod sensor;

pub use monitor::{has_second, GpuMonitor};
pub use section::BuiltInGpu;
pub use sensor::GpuSensor;

use crate::design_system::components::Sample;
use crate::design_system::Tone;

const GIB: f64 = (1u64 << 30) as f64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Maker {
    Nvidia,
    Amd,
    Intel,
    Other,
}

impl Maker {
    fn from_id(id: u32) -> Self {
        match id {
            0x10DE => Maker::Nvidia,
            0x1002 => Maker::Amd,
            0x8086 => Maker::Intel,
            _ => Maker::Other,
        }
    }

    /// For a card whose name is not known.
    #[cfg(target_os = "linux")]
    fn any_card(self) -> &'static str {
        match self {
            Maker::Nvidia => "GeForce",
            Maker::Amd => "Radeon",
            Maker::Intel => "Intel Graphics",
            Maker::Other => "",
        }
    }
}

/// Which card to look for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one that games use: a separate card before a built-in one, then by memory.
    Main,
    Separate,
    BuiltIn,
}

/// Whether to ask a card for its load, which can be far more work than the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    No,
    /// Not if the card says by its power that nothing has changed.
    IfChanged,
    Yes,
}

#[derive(Clone, Default, PartialEq)]
pub struct GpuReading {
    pub name: String,
    /// Part of the CPU, whose power reading then covers both.
    pub built_in: bool,
    pub celsius: Option<f64>,
    pub load: Option<f64>,
    pub watts: Option<f64>,
    pub max_watts: Option<f64>,
    pub megahertz: Option<f64>,
    pub memory_gib: Option<f64>,
    /// Its own memory. Built-in graphics mostly uses that of the PC.
    pub memory_total_gib: Option<f64>,
    pub fan_rpm: Option<f64>,
    pub fan_percent: Option<f64>,
    pub history: Vec<Sample>,
    pub tone: Tone,
}
