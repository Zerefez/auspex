use super::{CpuReading, CpuSensor};
use crate::design_system::Tone;
use crate::features::history::History;
use crate::features::limits::Limits;
use crate::platform::registry;
use std::time::Instant;

/// The 9800X3D starts to slow itself down at 95 °C.
const LIMITS: Limits = Limits { warm: 76.0, hot: 89.0 };

pub struct CpuMonitor {
    sensor: CpuSensor,
    name: String,
    history: History,
    tone: Tone,
}

impl CpuMonitor {
    pub fn open() -> Self {
        CpuMonitor { sensor: CpuSensor::open(), name: short_name(), history: History::default(), tone: Tone::Cool }
    }

    pub fn works(&self) -> bool {
        self.sensor.problem().is_none()
    }

    /// Clocks cost the most to read, so they are optional.
    pub fn read(&mut self, with_clock: bool) -> CpuReading {
        let celsius = self.sensor.celsius();
        self.tone = LIMITS.judge(self.tone, celsius);
        CpuReading {
            name: self.name.clone(),
            celsius,
            load: self.sensor.load(),
            watts: self.sensor.watts(),
            megahertz: with_clock.then(|| self.sensor.clocks().fastest).flatten(),
            history: self.history.record(Instant::now(), celsius),
            tone: self.tone,
        }
    }
}

/// "AMD Ryzen 7 9800X3D 8-Core Processor" becomes "Ryzen 7 9800X3D".
fn short_name() -> String {
    let full = registry::text(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString");
    let full = full.unwrap_or_default();
    let words = full.split_whitespace().skip_while(|w| *w == "AMD");
    words.take_while(|w| !w.ends_with("-Core")).collect::<Vec<_>>().join(" ")
}
