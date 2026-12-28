//! Reads an NVIDIA card through NVML, which comes with the driver.

use super::GpuReading;
use crate::platform::paths;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::Nvml;

const GIB: f64 = (1u64 << 30) as f64;

pub struct GpuSensor(Nvml);

impl GpuSensor {
    pub fn open() -> Result<Self, String> {
        // A full path, so a stray nvml.dll beside the program is never loaded.
        let library = paths::system_folder().join("nvml.dll");
        Nvml::builder().lib_path(library.as_os_str()).init().map(GpuSensor).map_err(|e| e.to_string())
    }

    /// Everything except the history and tone, which need earlier readings.
    pub fn read(&self) -> GpuReading {
        let Ok(card) = self.0.device_by_index(0) else { return GpuReading::default() };
        let number = |v: Result<u32, _>| v.ok().map(f64::from);
        GpuReading {
            name: card.name().unwrap_or_default().trim_start_matches("NVIDIA ").to_string(),
            celsius: number(card.temperature(TemperatureSensor::Gpu)),
            load: card.utilization_rates().ok().map(|u| f64::from(u.gpu)),
            watts: number(card.power_usage()).map(|mw| mw / 1000.0),
            max_watts: number(card.enforced_power_limit()).map(|mw| mw / 1000.0),
            megahertz: number(card.clock_info(Clock::Graphics)),
            memory_gib: card.memory_info().ok().map(|m| (m.used + m.reserved) as f64 / GIB),
            fan_rpm: number(card.fan_speed_rpm(0)),
            fan_percent: number(card.fan_speed(0)),
            ..Default::default()
        }
    }
}
