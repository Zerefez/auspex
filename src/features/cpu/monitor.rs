use super::{CpuReading, CpuSensor};
use crate::design_system::Tone;
use crate::features::format::product;
use crate::features::history::History;
use crate::features::limits::Limits;
use crate::platform::registry;
use std::time::Instant;

/// Below where the chip starts to slow itself down.
const WARM_BELOW: f64 = 19.0;
const HOT_BELOW: f64 = 6.0;

pub struct CpuMonitor {
    sensor: CpuSensor,
    name: String,
    limits: Limits,
    history: History,
    tone: Tone,
}

impl CpuMonitor {
    pub fn open() -> Self {
        let sensor = CpuSensor::open();
        let max = sensor.max_celsius();
        let limits = Limits { warm: max - WARM_BELOW, hot: max - HOT_BELOW };
        CpuMonitor { sensor, name: name(), limits, history: History::default(), tone: Tone::Cool }
    }

    pub fn works(&self) -> bool {
        self.sensor.problem().is_none()
    }

    /// Clocks cost the most to read, so they are optional.
    pub fn read(&mut self, with_clock: bool) -> CpuReading {
        let celsius = self.sensor.celsius();
        self.tone = self.limits.judge(self.tone, celsius);
        CpuReading {
            name: self.name.clone(),
            celsius,
            load: self.sensor.load(),
            watts: self.sensor.watts(),
            cores_only: self.sensor.cores_only(),
            megahertz: with_clock.then(|| self.sensor.clocks().fastest).flatten(),
            history: self.history.record(Instant::now(), celsius),
            tone: self.tone,
        }
    }
}

fn name() -> String {
    let full = registry::text(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString");
    product(&full.unwrap_or_default())
}
