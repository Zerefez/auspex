use crate::design_system::components::{background, fraction, stacked, value_with_note, Part};
use crate::design_system::tokens::{size, Color};
use crate::design_system::{Canvas, Tone};
use crate::features::cpu::CpuReading;
use crate::features::format::{number, MISSING};
use crate::features::gpu::GpuReading;
use crate::features::{Cell, Section};

const HEIGHT: f32 = 132.0;

/// The most each chip may draw. They only set the length of the bar.
const CPU_MAX_WATTS: f64 = 162.0;
const GPU_MAX_WATTS: f64 = 250.0;

/// For the estimate of the whole PC, since hardly any PC has a sensor for that. The
/// values are typical of a desktop; a meter at the wall is the way to correct them.
mod estimate {
    /// Motherboard, memory, drives, fans and pump. They change little with load.
    pub const REST_WATTS: f64 = 30.0;
    /// What the motherboard takes in for each watt that reaches the CPU.
    pub const CPU_SUPPLY: f64 = 1.1;
    /// The part of the power from the wall that the power supply passes on.
    pub const EFFICIENCY: f64 = 0.88;
    /// Finer steps would look more exact than it is.
    pub const STEP: f64 = 10.0;
}

/// CPU and GPU together as measured, and the whole PC as an estimate.
pub struct Power<'a> {
    pub cpu: &'a CpuReading,
    pub gpu: &'a GpuReading,
}

impl Power<'_> {
    /// Missing if either half is missing, since half a sum would mislead. The power of
    /// built-in graphics is already in that of the CPU, except on ARM.
    fn total(&self) -> Option<f64> {
        if self.gpu.built_in && !self.cpu.cores_only {
            return self.cpu.watts;
        }
        Some(self.cpu.watts? + self.gpu.watts?)
    }

    /// From the wall, without the screen. Not for ARM, where the values of a desktop are far
    /// too high.
    fn whole_system(&self) -> Option<f64> {
        use estimate::*;
        if self.cpu.cores_only {
            return None;
        }
        let gpu = if self.gpu.built_in { 0.0 } else { self.gpu.watts? };
        let inside = self.cpu.watts? * CPU_SUPPLY + gpu + REST_WATTS;
        Some((inside / EFFICIENCY / STEP).round() * STEP)
    }

    fn most(&self) -> f64 {
        CPU_MAX_WATTS + self.gpu.max_watts.unwrap_or(GPU_MAX_WATTS)
    }

    fn part(&self, name: &'static str, watts: Option<f64>, value: String, color: Color) -> Part {
        Part { name, value, fill: fraction(watts, self.most()), color }
    }
}

impl Section for Power<'_> {
    fn cell(&self) -> Cell {
        Cell {
            label: "Power",
            value: number(self.total(), 0, ""),
            unit: "W",
            fill: fraction(self.total(), self.most()),
            tone: Tone::Cool,
        }
    }

    fn height(&self) -> f32 {
        HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        let p = background(c, y, size::PANEL_WIDTH, HEIGHT, Tone::Cool);
        value_with_note(c, y + 36.0, "Power", &number(self.total(), 0, " W"), "CPU + GPU", &p);
        let colors = c.colors();
        let parts = [
            self.part("CPU", self.cpu.watts, number(self.cpu.watts, 0, " W"), colors.ink),
            self.part("GPU", self.gpu.watts, self.gpu.watts_text(), colors.second),
        ];
        stacked(c, y + 51.0, &parts);
        let whole = self.whole_system().map_or(MISSING.into(), |watts| format!("~{watts:.0} W"));
        value_with_note(c, y + 114.0, "Whole system", &whole, "estimate", &p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_a_sum_is_not_shown() {
        let cpu = CpuReading { watts: Some(50.0), ..Default::default() };
        let gpu = GpuReading::default();
        assert_eq!(Power { cpu: &cpu, gpu: &gpu }.total(), None);
        let gpu = GpuReading { watts: Some(35.0), ..gpu };
        assert_eq!(Power { cpu: &cpu, gpu: &gpu }.total(), Some(85.0));
    }

    #[test]
    fn the_whole_system_is_estimated_from_both_chips() {
        let cpu = CpuReading { watts: Some(42.0), ..Default::default() };
        let gpu = GpuReading { watts: Some(34.0), ..Default::default() };
        assert_eq!(Power { cpu: &cpu, gpu: &gpu }.whole_system(), Some(130.0));
        assert_eq!(Power { cpu: &cpu, gpu: &GpuReading::default() }.whole_system(), None);
        let built_in = GpuReading { built_in: true, ..gpu };
        assert_eq!(Power { cpu: &cpu, gpu: &built_in }.whole_system(), Some(90.0));
    }

    #[test]
    fn built_in_graphics_are_not_counted_twice() {
        let cpu = CpuReading { watts: Some(50.0), ..Default::default() };
        let gpu = GpuReading { watts: Some(12.0), built_in: true, ..Default::default() };
        assert_eq!(Power { cpu: &cpu, gpu: &gpu }.total(), Some(50.0));
    }

    #[test]
    fn an_arm_cpu_is_measured_without_its_graphics() {
        let cpu = CpuReading { watts: Some(5.0), cores_only: true, ..Default::default() };
        let gpu = GpuReading { built_in: true, ..Default::default() };
        assert_eq!(Power { cpu: &cpu, gpu: &gpu }.total(), None);
        let gpu = GpuReading { watts: Some(2.0), ..gpu };
        assert_eq!(Power { cpu: &cpu, gpu: &gpu }.total(), Some(7.0));
        assert_eq!(Power { cpu: &cpu, gpu: &gpu }.whole_system(), None);
    }
}
