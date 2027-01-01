use std::time::Duration;
use zervitor::features::cpu::CpuSensor;
use zervitor::features::fans::FanMonitor;
use zervitor::features::format::number;
use zervitor::features::gpu::{Ask, GpuSensor, Kind};
use zervitor::features::memory::read_memory;
use zervitor::platform::{sysfs, Hwmon};

/// Everything that the widget can show, and the chips it comes from.
pub fn describe() -> String {
    let mut cpu = CpuSensor::open();
    let mut cards: Vec<_> = [Kind::Separate, Kind::BuiltIn].into_iter().filter_map(GpuSensor::open).collect();
    // Power and load are averages since the time before.
    cpu.watts();
    cpu.load();
    cards.iter_mut().for_each(|card| drop(card.read(Ask::Yes, true)));
    std::thread::sleep(Duration::from_secs(1));

    let fans = FanMonitor::open().read();
    let memory = read_memory();
    let board = sysfs::text("/sys/class/dmi/id/board_name").unwrap_or("unknown".into());
    let chips: Vec<_> = Hwmon::all().iter().map(|chip| chip.name().to_string()).collect();
    let mut text = format!("Motherboard  {board}\nChips        {}\n", chips.join(", "));
    text += &line(
        "CPU",
        &[
            number(cpu.celsius(), 0, " °C"),
            number(cpu.load(), 0, " %"),
            number(cpu.watts(), 1, " W"),
            number(cpu.clocks().fastest, 1, " MHz"),
        ],
    );
    text += &line("Fans", &[number(fans.cpu, 0, " rpm (CPU)"), number(fans.pump, 0, " rpm (pump)")]);
    text += &line("Memory", &[number(memory.used, 2, " GB used"), number(memory.installed, 2, " GB installed")]);
    for card in cards.iter_mut().filter_map(|card| card.read(Ask::Yes, true)) {
        let kind = if card.built_in { "built in" } else { "separate" };
        let values = [
            format!("{} ({kind})", card.name),
            number(card.celsius, 0, " °C"),
            number(card.load, 0, " %"),
            number(card.watts, 1, " W"),
            number(card.megahertz, 1, " MHz"),
            number(card.memory_gib, 2, " GB"),
            number(card.fan_rpm, 0, " rpm"),
        ];
        text += &line("GPU", &values);
    }
    text
}

fn line(name: &str, values: &[String]) -> String {
    format!("{name:<12} {}\n", values.join(", "))
}
