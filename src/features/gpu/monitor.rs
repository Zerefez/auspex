use super::{GpuReading, GpuSensor};
use crate::design_system::Tone;
use crate::features::history::History;
use crate::features::limits::Limits;
use std::time::{Duration, Instant};

const LIMITS: Limits = Limits { warm: 76.0, hot: 85.0 };

/// A driver update or sleep can drop the connection, so it is opened again.
const RETRY: Duration = Duration::from_secs(20);

pub struct GpuMonitor {
    sensor: Option<GpuSensor>,
    tried: Instant,
    history: History,
    tone: Tone,
}

impl GpuMonitor {
    pub fn open() -> Self {
        GpuMonitor { sensor: GpuSensor::open(), tried: Instant::now(), history: History::default(), tone: Tone::Cool }
    }

    pub fn read(&mut self, with_load: bool) -> GpuReading {
        let reading = self.sensor.as_mut().and_then(|sensor| sensor.read(with_load));
        if reading.is_none() {
            self.reconnect();
        }
        let reading = reading.unwrap_or_default();
        self.tone = LIMITS.judge(self.tone, reading.celsius);
        GpuReading { history: self.history.record(Instant::now(), reading.celsius), tone: self.tone, ..reading }
    }

    fn reconnect(&mut self) {
        if self.tried.elapsed() < RETRY {
            return;
        }
        self.tried = Instant::now();
        self.sensor = None;
        self.sensor = GpuSensor::open();
    }
}
