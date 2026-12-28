use crate::design_system::Tone;
use crate::features::cpu::CpuReading;
use crate::features::fans::{BoardFans, Fans};
use crate::features::gpu::GpuReading;
use crate::features::memory::MemoryReading;
use crate::features::power::Power;
use crate::features::{Cell, Section};

/// All readings from one moment.
#[derive(Clone, Default, PartialEq)]
pub struct Snapshot {
    pub cpu: CpuReading,
    pub gpu: GpuReading,
    pub memory: MemoryReading,
    pub fans: BoardFans,
    /// Shown as the title when something is wrong with the widget itself.
    pub problem: Option<&'static str>,
}

impl Snapshot {
    fn power(&self) -> Power<'_> {
        Power { cpu: &self.cpu, gpu: &self.gpu }
    }

    fn all_fans(&self) -> Fans<'_> {
        Fans { board: &self.fans, gpu: &self.gpu }
    }

    /// From top to bottom in the open panel.
    pub fn visit_sections(&self, mut visit: impl FnMut(&dyn Section)) {
        visit(&self.cpu);
        visit(&self.gpu);
        visit(&self.all_fans());
        visit(&self.memory);
        visit(&self.power());
    }

    /// From top to bottom in the peek rail. The strip shows all but the last.
    pub fn cells(&self) -> [Cell; 5] {
        [self.cpu.cell(), self.gpu.cell(), self.memory.cell(), self.power().cell(), self.all_fans().cell()]
    }

    /// The most serious tone, and what to say about it.
    pub fn status(&self) -> (Tone, &'static str) {
        let mut worst = (Tone::Cool, self.problem.unwrap_or("Running cool"));
        self.visit_sections(|section| {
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
}
