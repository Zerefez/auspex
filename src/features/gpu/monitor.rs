use super::card::{Card, Kind};
use super::{GpuReading, GpuSensor};
use crate::design_system::Tone;
use crate::features::history::History;
use crate::features::limits::Limits;
use std::time::{Duration, Instant};

const LIMITS: Limits = Limits { warm: 76.0, hot: 85.0 };
/// It shares the CPU's heat, and so its higher limit.
const BUILT_IN_LIMITS: Limits = Limits { warm: 76.0, hot: 89.0 };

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

    pub fn read(&mut self, with_load: bool, with_clock: bool) -> GpuReading {
        let reading = self.sensor.as_mut().and_then(|sensor| sensor.read(with_load, with_clock));
        match &reading {
            // While its driver is updated, built-in graphics must not take its place for good.
            Some(reading) if !reading.built_in => self.kind = Kind::Separate,
            Some(_) => {}
            None => self.reconnect(),
        }
        let reading = reading.unwrap_or_default();
        let limits = if reading.built_in { BUILT_IN_LIMITS } else { LIMITS };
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
