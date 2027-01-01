use super::{MemoryReading, GIB};
use crate::design_system::Tone;
use windows_sys::Win32::System::SystemInformation::{
    GetPhysicallyInstalledSystemMemory, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};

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
