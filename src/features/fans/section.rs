use super::BoardFans;
use crate::design_system::components::{background, fraction, heading, meter};
use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Tone};
use crate::features::format::rpm;
use crate::features::gpu::GpuReading;
use crate::features::{Cell, Section};

const HEIGHT: f32 = 110.0;
const COLUMN_GAP: f32 = 16.0;

/// Full speed if it is not known, for the length of the bars.
const FAN_MAX_RPM: f64 = 2500.0;
const LAPTOP_FAN_MAX_RPM: f64 = 6000.0;
/// As the board reports it, like other tools. Some pumps send three pulses where a
/// fan sends one, so this can be three times the real speed.
const PUMP_MAX_RPM: f64 = 9600.0;

pub struct Fans<'a> {
    pub board: &'a BoardFans,
    pub gpu: &'a GpuReading,
}

impl Fans<'_> {
    fn of_gpu(&self) -> Option<f64> {
        self.gpu.fan_rpm.or(self.board.gpu)
    }

    fn part_of_full(&self, speed: Option<f64>) -> f32 {
        let usual = if self.board.in_laptop { LAPTOP_FAN_MAX_RPM } else { FAN_MAX_RPM };
        fraction(speed, self.board.most_rpm.unwrap_or(usual))
    }

    /// A laptop has one fan for each and no pump, but some have a third fan.
    fn columns(&self) -> Vec<(&'static str, Option<f64>, f32)> {
        let fill_of_gpu = match self.gpu.fan_percent {
            Some(percent) => fraction(Some(percent), 100.0),
            None => self.part_of_full(self.of_gpu()),
        };
        let BoardFans { cpu, middle, pump, in_laptop, .. } = *self.board;
        let [of_cpu, of_gpu] = if in_laptop { ["CPU fan", "GPU fan"] } else { ["CPU fans", "GPU fans"] };
        let mut columns = vec![(of_cpu, cpu, self.part_of_full(cpu)), (of_gpu, self.of_gpu(), fill_of_gpu)];
        if !in_laptop {
            columns.push(("Pump", pump, fraction(pump, PUMP_MAX_RPM)));
        } else if middle.is_some() {
            columns.push(("Middle fan", middle, self.part_of_full(middle)));
        }
        columns
    }

    fn fastest(&self) -> Option<f64> {
        [self.board.cpu, self.of_gpu(), self.board.middle].into_iter().flatten().reduce(f64::max)
    }
}

impl Section for Fans<'_> {
    fn cell(&self) -> Cell {
        Cell {
            label: "Fans, rpm",
            value: rpm(self.fastest()),
            unit: "",
            fill: self.part_of_full(self.fastest()),
            tone: Tone::Cool,
        }
    }

    fn height(&self) -> f32 {
        HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        let p = background(c, y, size::PANEL_WIDTH, HEIGHT, Tone::Cool);
        heading(c, y + 30.0, "Fans", "rpm", &p);
        let columns = self.columns();
        let gaps = (columns.len() - 1) as f32 * COLUMN_GAP;
        let width = (size::CONTENT - gaps) / columns.len() as f32;
        for (i, (name, speed, fill)) in columns.into_iter().enumerate() {
            let x = size::MARGIN + i as f32 * (width + COLUMN_GAP);
            let turning = speed.is_some_and(|s| s > 0.0);
            let ink = if turning { p.ink } else { p.muted };
            c.text(x, y + 61.0, &rpm(speed), text::VALUE, ink);
            c.text(x, y + 80.0, name, text::CAPTION, p.muted);
            meter(c, x, y + 91.0, width, fill, p.track, p.mark);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_laptop_has_no_pump() {
        let names = |board: BoardFans| {
            let gpu = GpuReading::default();
            Fans { board: &board, gpu: &gpu }.columns().iter().map(|(name, ..)| *name).collect::<Vec<_>>()
        };
        let laptop = BoardFans { in_laptop: true, ..Default::default() };
        assert_eq!(names(BoardFans::default()), ["CPU fans", "GPU fans", "Pump"]);
        assert_eq!(names(laptop.clone()), ["CPU fan", "GPU fan"]);
        assert_eq!(names(BoardFans { middle: Some(0.0), ..laptop }), ["CPU fan", "GPU fan", "Middle fan"]);
    }
}
