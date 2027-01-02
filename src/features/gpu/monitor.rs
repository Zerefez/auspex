use super::card::Card;
use super::{Ask, GpuReading, GpuSensor, Kind};
use crate::design_system::Tone;
use crate::features::cpu::BuiltInGraphics;
use crate::features::history::History;
use crate::features::limits::Limits;
use std::time::{Duration, Instant};

const LIMITS: Limits = Limits { warm: 76.0, hot: 85.0 };

/// A driver update or sleep can drop the connection, so it is opened again.
const RETRY: Duration = Duration::from_secs(20);

/// Whether the PC has built-in graphics besides the main card.
pub fn has_second() -> bool {
    Card::has_both_kinds()
}

pub struct GpuMonitor {
    kind: Kind,
    sensor: Option<GpuSensor>,
    tried: Instant,
    history: History,
    tone: Tone,
}

impl GpuMonitor {
    pub fn open(kind: Kind) -> Self {
        GpuMonitor {
            kind,
            sensor: GpuSensor::open(kind),
            tried: Instant::now(),
            history: History::default(),
            tone: Tone::Cool,
        }
    }

    /// `of_cpu` is only asked if the card is built into the CPU.
    pub fn read(
        &mut self,
        load: Ask,
        with_clock: bool,
        of_cpu: impl FnOnce() -> (BuiltInGraphics, Limits),
    ) -> GpuReading {
        let reading = self.sensor.as_mut().and_then(|sensor| sensor.read(load, with_clock));
        match &reading {
            // While its driver is updated, built-in graphics must not take its place for good.
            Some(reading) if !reading.built_in => self.kind = Kind::Separate,
            Some(_) => {}
            None => self.reconnect(),
        }
        let mut reading = reading.unwrap_or_default();
        let mut limits = LIMITS;
        if reading.built_in {
            let (graphics, of_chip) = of_cpu();
            reading = reading.or_from(graphics);
            limits = of_chip;
        }
        self.tone = limits.judge(self.tone, reading.celsius);
        GpuReading { history: self.history.record(Instant::now(), reading.celsius), tone: self.tone, ..reading }
    }

    fn reconnect(&mut self) {
        if self.tried.elapsed() < RETRY {
            return;
        }
        self.tried = Instant::now();
        self.sensor = None;
        self.sensor = GpuSensor::open(self.kind);
    }
}

impl GpuReading {
    /// The card's own driver knows best, and the CPU adds what that leaves out.
    fn or_from(self, cpu: BuiltInGraphics) -> Self {
        GpuReading { celsius: self.celsius.or(cpu.celsius), watts: self.watts.or(cpu.watts), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_only_adds_what_the_driver_leaves_out() {
        let cpu = BuiltInGraphics { celsius: Some(58.0), watts: Some(0.2) };
        let intel = GpuReading { built_in: true, ..Default::default() }.or_from(cpu);
        assert_eq!((intel.celsius, intel.watts), (Some(58.0), Some(0.2)));
        let amd = GpuReading { built_in: true, celsius: Some(50.0), watts: Some(3.0), ..Default::default() };
        let amd = amd.or_from(cpu);
        assert_eq!((amd.celsius, amd.watts), (Some(50.0), Some(3.0)));
    }
}
