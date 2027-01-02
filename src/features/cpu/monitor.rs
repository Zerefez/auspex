use super::{sensor, BuiltInGraphics, CpuReading, CpuSensor};
use crate::design_system::Tone;
use crate::features::format::product;
use crate::features::history::History;
use crate::features::limits::Limits;
use std::time::Instant;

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
        let limits = Limits::of_chip(sensor.max_celsius());
        CpuMonitor { sensor, name: product(&sensor::name()), limits, history: History::default(), tone: Tone::Cool }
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

    /// With the limits, since they are on the same chip. Only for a PC that shows them, and
    /// after `read`.
    pub fn graphics(&mut self) -> (BuiltInGraphics, Limits) {
        (self.sensor.graphics(), self.limits)
    }
}
