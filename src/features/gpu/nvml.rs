//! NVIDIA's own library, which comes with its driver. The kernel of Linux has nothing about these
//! cards. On Windows it is only for those whose power Windows does not know, since it takes 20 MB.
//! https://docs.nvidia.com/deploy/nvml-api/

use super::{GpuReading, GIB};
use crate::platform::Library;
use std::ffi::{c_char, c_int, c_uint, c_ulonglong, c_void, CString};
use std::ptr::null_mut;

#[cfg(windows)]
const LIBRARY: &str = "nvml.dll";
#[cfg(target_os = "linux")]
const LIBRARY: &std::ffi::CStr = c"libnvidia-ml.so.1";

type Handle = *mut c_void;
type Simple = extern "C" fn() -> c_int;
type FindCard = extern "C" fn(*const c_char, *mut Handle) -> c_int;
type Ask<T> = extern "C" fn(Handle, *mut T) -> c_int;
type AskAbout = extern "C" fn(Handle, c_uint, *mut c_uint) -> c_int;

/// Percent.
#[repr(C)]
#[derive(Default)]
struct Loads {
    graphics: c_uint,
    memory: c_uint,
}

/// In bytes.
#[repr(C)]
#[derive(Default)]
struct Memory {
    total: c_ulonglong,
    free: c_ulonglong,
    used: c_ulonglong,
}

#[repr(C)]
struct FanSpeed {
    version: c_uint,
    fan: c_uint,
    rpm: c_uint,
}

pub struct Nvml {
    card: Handle,
    stop: Simple,
    temperature: AskAbout,
    clock: AskAbout,
    load: Ask<Loads>,
    memory: Ask<Memory>,
    power: Ask<c_uint>,
    power_limit: Ask<c_uint>,
    fan_percent: Ask<c_uint>,
    /// Only newer drivers have it.
    fan_speed: Option<Ask<FanSpeed>>,
    /// Last, so it is unloaded after `stop` was called.
    _library: Library,
}

// SAFETY: the handle is only a name for the card, and one thread uses it at a time.
unsafe impl Send for Nvml {}

impl Nvml {
    /// `address` is the card's place, such as "0000:01:00.0".
    pub fn open(address: &str) -> Option<Self> {
        let library = Library::from_system(LIBRARY)?;
        // SAFETY: the types follow NVIDIA's public header, nvml.h.
        let (start, find, mut nvml) = unsafe {
            let start: Simple = library.function(c"nvmlInit_v2")?;
            let find: FindCard = library.function(c"nvmlDeviceGetHandleByPciBusId_v2")?;
            let nvml = Nvml {
                card: null_mut(),
                stop: library.function(c"nvmlShutdown")?,
                temperature: library.function(c"nvmlDeviceGetTemperature")?,
                clock: library.function(c"nvmlDeviceGetClockInfo")?,
                load: library.function(c"nvmlDeviceGetUtilizationRates")?,
                memory: library.function(c"nvmlDeviceGetMemoryInfo")?,
                power: library.function(c"nvmlDeviceGetPowerUsage")?,
                power_limit: library.function(c"nvmlDeviceGetEnforcedPowerLimit")?,
                fan_percent: library.function(c"nvmlDeviceGetFanSpeed")?,
                fan_speed: library.function(c"nvmlDeviceGetFanSpeedRPM"),
                _library: library,
            };
            (start, find, nvml)
        };
        // Stopping counts the starts, so one that failed does no harm.
        let address = CString::new(address).ok()?;
        (start() == 0 && find(address.as_ptr(), &mut nvml.card) == 0).then_some(nvml)
    }

    /// `None` if the driver does not answer any more, as after an update.
    pub fn read(&self, with_load: bool, with_clock: bool) -> Option<GpuReading> {
        let memory = self.memory();
        Some(GpuReading {
            celsius: Some(self.celsius()?),
            load: with_load.then(|| self.load()).flatten(),
            watts: self.watts(),
            max_watts: self.max_watts(),
            megahertz: with_clock.then(|| self.megahertz()).flatten(),
            memory_gib: memory.map(|(used, _)| used / GIB),
            memory_total_gib: memory.map(|(_, total)| total / GIB),
            fan_rpm: self.fan_rpm(),
            fan_percent: self.fan_percent(),
            ..Default::default()
        })
    }

    fn about(&self, ask: AskAbout, what: c_uint) -> Option<f64> {
        let mut answer = 0;
        (ask(self.card, what, &mut answer) == 0).then(|| f64::from(answer))
    }

    fn number(&self, ask: Ask<c_uint>) -> Option<f64> {
        let mut answer = 0;
        (ask(self.card, &mut answer) == 0).then(|| f64::from(answer))
    }

    fn celsius(&self) -> Option<f64> {
        const CHIP: c_uint = 0;
        self.about(self.temperature, CHIP)
    }

    fn megahertz(&self) -> Option<f64> {
        const GRAPHICS: c_uint = 0;
        self.about(self.clock, GRAPHICS)
    }

    fn load(&self) -> Option<f64> {
        let mut loads = Loads::default();
        ((self.load)(self.card, &mut loads) == 0).then(|| f64::from(loads.graphics))
    }

    /// Used and total, in bytes.
    fn memory(&self) -> Option<(f64, f64)> {
        let mut memory = Memory::default();
        ((self.memory)(self.card, &mut memory) == 0).then_some((memory.used as f64, memory.total as f64))
    }

    fn watts(&self) -> Option<f64> {
        self.number(self.power).map(|milli| milli / 1000.0)
    }

    fn max_watts(&self) -> Option<f64> {
        self.number(self.power_limit).map(|milli| milli / 1000.0)
    }

    fn fan_percent(&self) -> Option<f64> {
        self.number(self.fan_percent)
    }

    fn fan_rpm(&self) -> Option<f64> {
        const VERSION: c_uint = 1 << 24;
        let mut speed = FanSpeed { version: VERSION | size_of::<FanSpeed>() as c_uint, fan: 0, rpm: 0 };
        (self.fan_speed?(self.card, &mut speed) == 0).then(|| f64::from(speed.rpm))
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        (self.stop)();
    }
}
