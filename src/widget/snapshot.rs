use super::{Reading, Shown};
use crate::design_system::Tone;
use crate::features::cpu::CpuReading;
use crate::features::fans::{BoardFans, Fans};
use crate::features::gpu::{BuiltInGpu, GpuReading};
use crate::features::memory::{Memory, MemoryReading};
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
    pub fn title(self) -> &'static str {
        match self {
            Problem::NoDriver | Problem::NoFanDriver => "PawnIO is missing",
            Problem::NoCpuSensors => "No CPU temperature",
        }
    }
}

/// What the user can do something about, with a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Driver,
    /// The same on a PC where the driver only helps with the motherboard fans.
    FanDriver,
    /// Linux doesn't show the power of the CPU without it.
    PowerPermission,
}

/// All readings from one moment.
#[derive(Clone, Default, PartialEq)]
pub struct Snapshot {
    pub cpu: CpuReading,
    /// The main one, which can also be built in.
    pub gpu: GpuReading,
    /// Whether there is built-in graphics besides the main card.
    pub has_built_in_gpu: bool,
    /// Only read if the user wants to see it.
    pub built_in_gpu: GpuReading,
    pub memory: MemoryReading,
    pub fans: BoardFans,
    /// Shown as the title when something is wrong with the widget itself.
    pub problem: Option<Problem>,
    pub needs_power_permission: bool,
}

impl Snapshot {
    pub fn missing(&self) -> Option<Missing> {
        match self.problem {
            Some(Problem::NoDriver) => Some(Missing::Driver),
            Some(Problem::NoFanDriver) => Some(Missing::FanDriver),
            _ => self.needs_power_permission.then_some(Missing::PowerPermission),
        }
    }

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
            Reading::BuiltInGpu => work(&BuiltInGpu(&self.built_in_gpu)),
            Reading::Fans => work(&self.all_fans()),
            Reading::Memory => work(&Memory { ram: &self.memory, gpu: &self.gpu }),
            Reading::Power => work(&self.power()),
        }
    }

    /// Whether this PC has it.
    pub fn has(&self, reading: Reading) -> bool {
        reading != Reading::BuiltInGpu || self.has_built_in_gpu
    }

    /// From top to bottom in the open panel.
    pub fn visit_sections(&self, shown: Shown, mut visit: impl FnMut(Reading, &dyn Section)) {
        for reading in Reading::ALL.into_iter().filter(|r| shown.has(*r) && self.has(*r)) {
            self.section(reading, |section| visit(reading, section));
        }
    }

    /// In the peek rail and the strip, in the same order as in the open panel.
    pub fn cells(&self, shown: Shown) -> Vec<Cell> {
        let mut cells = Vec::new();
        self.visit_sections(shown, |_, section| cells.push(section.cell()));
        cells
    }

    /// The most serious tone, and what to say about it. Readings the user has turned
    /// off count too, so the widget never says all is well when it is not.
    pub fn status(&self) -> (Tone, &'static str) {
        let mut worst = (Tone::Cool, self.problem.map_or("Running cool", Problem::title));
        for reading in Reading::ALL {
            let (tone, alert) = self.section(reading, |section| (section.cell().tone, section.alert()));
            if let Some(alert) = alert.filter(|_| tone > worst.0) {
                worst = (tone, alert);
            }
        }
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

    #[test]
    fn built_in_graphics_needs_the_users_wish_and_a_separate_card() {
        let count = |has_built_in_gpu, shown| Snapshot { has_built_in_gpu, ..Default::default() }.cells(shown).len();
        let wanted = Shown::default().toggled(Reading::BuiltInGpu);
        assert_eq!(count(true, Shown::default()), 5);
        assert_eq!(count(false, wanted), 5);
        assert_eq!(count(true, wanted), 6);
    }

    #[test]
    fn cells_are_in_the_order_of_the_panel() {
        let snapshot = Snapshot { has_built_in_gpu: true, ..Default::default() };
        let shown = Shown::default().toggled(Reading::BuiltInGpu);
        let labels: Vec<_> = snapshot.cells(shown).iter().map(|cell| cell.label).collect();
        assert_eq!(labels, ["CPU", "GPU", "iGPU", "Fans, rpm", "RAM", "Power"]);
    }
}
