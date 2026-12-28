use super::{Reading, Shown};
use crate::design_system::Tone;
use crate::features::cpu::CpuReading;
use crate::features::fans::{BoardFans, Fans};
use crate::features::gpu::GpuReading;
use crate::features::memory::MemoryReading;
use crate::features::power::Power;
use crate::features::{Cell, Section};

/// Something that keeps the widget from doing its work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NoDriver,
    /// The same on a PC where the driver only helps with the motherboard fans.
    NoFanDriver,
    NoCpuSensors,
}

impl Problem {
    pub fn needs_driver(self) -> bool {
        matches!(self, Problem::NoDriver | Problem::NoFanDriver)
    }

    pub fn title(self) -> &'static str {
        match self {
            Problem::NoDriver | Problem::NoFanDriver => "PawnIO is missing",
            Problem::NoCpuSensors => "No CPU sensors",
        }
    }
}

/// All readings from one moment.
#[derive(Clone, Default, PartialEq)]
pub struct Snapshot {
    pub cpu: CpuReading,
    pub gpu: GpuReading,
    pub memory: MemoryReading,
    pub fans: BoardFans,
    /// Shown as the title when something is wrong with the widget itself.
    pub problem: Option<Problem>,
}

impl Snapshot {
    fn power(&self) -> Power<'_> {
        Power { cpu: &self.cpu, gpu: &self.gpu }
    }

    fn all_fans(&self) -> Fans<'_> {
        Fans { board: &self.fans, gpu: &self.gpu }
    }

    fn section<T>(&self, reading: Reading, work: impl FnOnce(&dyn Section) -> T) -> T {
        match reading {
            Reading::Cpu => work(&self.cpu),
            Reading::Gpu => work(&self.gpu),
            Reading::Fans => work(&self.all_fans()),
            Reading::Memory => work(&self.memory),
            Reading::Power => work(&self.power()),
        }
    }

    /// From top to bottom in the open panel.
    pub fn visit_sections(&self, shown: Shown, mut visit: impl FnMut(&dyn Section)) {
        for reading in Reading::ALL.into_iter().filter(|r| shown.has(*r)) {
            self.section(reading, &mut visit);
        }
    }

    /// From top to bottom in the peek rail. The strip shows the first few.
    pub fn cells(&self, shown: Shown) -> Vec<Cell> {
        const ORDER: [Reading; 5] = [Reading::Cpu, Reading::Gpu, Reading::Memory, Reading::Power, Reading::Fans];
        ORDER.into_iter().filter(|r| shown.has(*r)).map(|r| self.section(r, |section| section.cell())).collect()
    }

    /// The most serious tone, and what to say about it. Readings the user has turned
    /// off count too, so the widget never says all is well when it is not.
    pub fn status(&self) -> (Tone, &'static str) {
        let mut worst = (Tone::Cool, self.problem.map_or("Running cool", Problem::title));
        self.visit_sections(Shown::default(), |section| {
            let tone = section.cell().tone;
            if let Some(alert) = section.alert().filter(|_| tone > worst.0) {
                worst = (tone, alert);
            }
        });
        worst
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_names_the_most_serious_reading() {
        let mut s = Snapshot::default();
        assert_eq!(s.status(), (Tone::Cool, "Running cool"));
        s.cpu.tone = Tone::Warm;
        s.gpu.tone = Tone::Hot;
        assert_eq!(s.status(), (Tone::Hot, "GPU too hot"));
        s.gpu.tone = Tone::Warm;
        assert_eq!(s.status(), (Tone::Warm, "CPU running warm"));
    }

    #[test]
    fn only_chosen_readings_are_listed() {
        let shown = Shown::default().toggled(Reading::Gpu).toggled(Reading::Fans);
        let labels: Vec<_> = Snapshot::default().cells(shown).iter().map(|cell| cell.label).collect();
        assert_eq!(labels, ["CPU", "RAM", "Power"]);
    }
}
