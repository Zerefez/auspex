use super::{read_memory, MemoryReading};
use crate::design_system::Tone;
use crate::features::limits::Limits;

const LIMITS: Limits = Limits { warm: 80.0, hot: 92.0 };

#[derive(Default)]
pub struct MemoryMonitor {
    tone: Tone,
}

impl MemoryMonitor {
    pub fn read(&mut self) -> MemoryReading {
        let mut reading = read_memory();
        self.tone = LIMITS.judge(self.tone, reading.percent());
        reading.tone = self.tone;
        reading
    }
}
