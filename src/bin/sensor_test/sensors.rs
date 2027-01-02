use zervitor::features::cpu::{BuiltInGraphics, Clocks, CpuSensor};
use zervitor::features::fans::{FanChip, FanMonitor, LaptopFans};
use zervitor::features::format::number;
use zervitor::features::gpu::{Ask, GpuReading, GpuSensor, Kind};
use zervitor::features::memory::read_memory;
use zervitor::platform::registry;

/// The same sensors the widget uses.
pub struct Sensors {
    cpu: CpuSensor,
    gpu: Option<GpuSensor>,
    fans: FanMonitor,
}

pub struct Readings {
    pub cpu_celsius: Option<f64>,
    pub chiplet_celsius: Option<f64>,
    pub cpu_watts: Option<f64>,
    pub cpu_load: Option<f64>,
    pub clocks: Clocks,
    pub built_in_graphics: BuiltInGraphics,
    pub memory_gib: Option<f64>,
    pub gpu: GpuReading,
    pub cpu_fan: Option<f64>,
    pub gpu_fan: Option<f64>,
    pub pump: Option<f64>,
}

impl Sensors {
    pub fn open() -> Self {
        Sensors { cpu: CpuSensor::open(), gpu: GpuSensor::open(Kind::Main), fans: FanMonitor::open() }
    }

    pub fn read(&mut self) -> Readings {
        let fans = self.fans.read();
        let gpu = self.gpu.as_mut().and_then(|gpu| gpu.read(Ask::Yes, true)).unwrap_or_default();
        Readings {
            cpu_celsius: self.cpu.celsius(),
            chiplet_celsius: self.cpu.chiplet_celsius(),
            cpu_watts: self.cpu.watts(),
            built_in_graphics: self.cpu.graphics(),
            cpu_load: self.cpu.load(),
            clocks: self.cpu.clocks(),
            memory_gib: read_memory().used,
            cpu_fan: fans.cpu,
            gpu_fan: gpu.fan_rpm.or(fans.gpu),
            gpu,
            pump: fans.pump,
        }
    }

    pub fn describe(&self) -> String {
        let chip = FanChip::open().map_or_else(|why| why, |chip| chip.name().to_string());
        format!(
            "Motherboard  {}\nCPU sensors  {}\nFan chip     {chip}\n{}{}",
            registry::board_name(),
            self.cpu.problem().unwrap_or("working"),
            describe_laptop_fans(),
            describe_cards(),
        )
    }
}

fn describe_laptop_fans() -> String {
    match LaptopFans::open() {
        Ok(laptop) => {
            let fans = laptop.read();
            let speeds = [fans.cpu, fans.gpu, fans.middle, fans.most_rpm];
            let [cpu, gpu, middle, most] = speeds.map(|speed| number(speed, 0, " rpm"));
            let details = laptop.details();
            format!("Laptop fans  CPU {cpu}, GPU {gpu}, middle {middle}, at most {most} ({details})\n")
        }
        Err(problem) => format!("Laptop fans  {problem}\n"),
    }
}

/// All of them, also those that the widget does not show.
fn describe_cards() -> String {
    let mut cards = GpuSensor::all();
    cards.iter_mut().for_each(|card| drop(card.read(Ask::Yes, true)));
    std::thread::sleep(std::time::Duration::from_secs(1));
    let lines = cards.iter_mut().filter_map(|card| card.read(Ask::Yes, true)).map(|r| {
        let kind = if r.built_in { "built in" } else { "separate" };
        let values = [
            number(r.celsius, 0, " °C"),
            number(r.load, 0, " %"),
            number(r.watts, 1, " W"),
            number(r.megahertz, 1, " MHz"),
            number(r.memory_gib, 2, " GB"),
            number(r.fan_rpm, 0, " rpm"),
        ];
        format!("GPU          {} ({kind}): {}\n", r.name, values.join(", "))
    });
    lines.collect()
}
