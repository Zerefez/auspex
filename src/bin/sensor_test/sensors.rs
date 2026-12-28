use edge_monitor::features::cpu::{Clocks, CpuSensor};
use edge_monitor::features::fans::{FanChip, FanMonitor};
use edge_monitor::features::gpu::{GpuReading, GpuSensor};
use edge_monitor::features::memory::read_memory;
use edge_monitor::platform::registry;

/// The same sensors the widget uses.
pub struct Sensors {
    cpu: CpuSensor,
    gpu: Result<GpuSensor, String>,
    fans: FanMonitor,
}

pub struct Readings {
    pub cpu_celsius: Option<f64>,
    pub chiplet_celsius: Option<f64>,
    pub cpu_watts: Option<f64>,
    pub cpu_load: Option<f64>,
    pub clocks: Clocks,
    pub memory_gib: Option<f64>,
    pub gpu: GpuReading,
    pub cpu_fan: Option<f64>,
    pub pump: Option<f64>,
}

impl Sensors {
    pub fn open() -> Self {
        Sensors { cpu: CpuSensor::open(), gpu: GpuSensor::open(), fans: FanMonitor::open() }
    }

    pub fn read(&mut self) -> Readings {
        let fans = self.fans.read();
        Readings {
            cpu_celsius: self.cpu.celsius(),
            chiplet_celsius: self.cpu.chiplet_celsius(),
            cpu_watts: self.cpu.watts(),
            cpu_load: self.cpu.load(),
            clocks: self.cpu.clocks(),
            memory_gib: read_memory().used,
            gpu: self.gpu.as_ref().map(GpuSensor::read).unwrap_or_default(),
            cpu_fan: fans.cpu,
            pump: fans.pump,
        }
    }

    pub fn describe(&self) -> String {
        let chip = FanChip::open().map_or_else(|why| why, |chip| chip.name().to_string());
        let gpu = self.gpu.as_ref().map_or_else(Clone::clone, |gpu| gpu.read().name);
        format!(
            "Motherboard  {}\nCPU sensors  {}\nGPU          {gpu}\nFan chip     {chip}\n",
            registry::board_name(),
            self.cpu.problem().unwrap_or("working"),
        )
    }
}
