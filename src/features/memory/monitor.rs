use super::MemoryReading;
use crate::design_system::Tone;
use crate::features::limits::Limits;
use windows_sys::Win32::System::SystemInformation::{
    GetPhysicallyInstalledSystemMemory, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};

const LIMITS: Limits = Limits { warm: 80.0, hot: 92.0 };
const GIB: f64 = (1u64 << 30) as f64;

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

fn status() -> Option<MEMORYSTATUSEX> {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status)
}

/// How much RAM Windows can use, in bytes. Zero if it does not say.
pub fn usable() -> u64 {
    status().map_or(0, |status| status.ullTotalPhys)
}

pub fn read_memory() -> MemoryReading {
    let Some(status) = status() else { return MemoryReading::default() };
    let mut installed_kib = 0;
    let known = unsafe { GetPhysicallyInstalledSystemMemory(&mut installed_kib) } != 0;
    let usable = status.ullTotalPhys as f64 / GIB;
    MemoryReading {
        used: Some((status.ullTotalPhys - status.ullAvailPhys) as f64 / GIB),
        usable: Some(usable),
        installed: Some(if known { installed_kib as f64 * 1024.0 / GIB } else { usable }),
        tone: Tone::Cool,
    }
}
