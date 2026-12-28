use super::BoardFans;
use crate::design_system::components::{background, fraction, heading, meter};
use crate::design_system::tokens::{color, size, text};
use crate::design_system::{Canvas, Tone};
use crate::features::format::rpm;
use crate::features::gpu::GpuReading;
use crate::features::{Cell, Section};

const HEIGHT: f32 = 110.0;
const COLUMN_GAP: f32 = 16.0;

/// Full speed, for the length of the bars.
const FAN_MAX_RPM: f64 = 2500.0;
/// As the board reports it, like other tools. Some pumps send three pulses where a
/// fan sends one, so this can be three times the real speed.
const PUMP_MAX_RPM: f64 = 9600.0;

pub struct Fans<'a> {
    pub board: &'a BoardFans,
    pub gpu: &'a GpuReading,
}

impl Fans<'_> {
    fn fastest(&self) -> Option<f64> {
        [self.board.cpu, self.gpu.fan_rpm].into_iter().flatten().reduce(f64::max)
    }
}

impl Section for Fans<'_> {
    fn cell(&self) -> Cell {
        Cell {
            label: "Fans, rpm",
            value: rpm(self.fastest()),
            unit: "",
            fill: fraction(self.fastest(), FAN_MAX_RPM),
            tone: Tone::Cool,
        }
    }

    fn height(&self) -> f32 {
        HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        let p = background(c, y, size::PANEL_WIDTH, HEIGHT, Tone::Cool);
        heading(c, y + 30.0, "Fans", "rpm", &p);
        let columns = [
            ("CPU fans", self.board.cpu, fraction(self.board.cpu, FAN_MAX_RPM)),
            ("GPU fans", self.gpu.fan_rpm, fraction(self.gpu.fan_percent, 100.0)),
            ("Pump", self.board.pump, fraction(self.board.pump, PUMP_MAX_RPM)),
        ];
        let width = (size::CONTENT - 2.0 * COLUMN_GAP) / 3.0;
        for (i, (name, speed, fill)) in columns.into_iter().enumerate() {
            let x = size::MARGIN + i as f32 * (width + COLUMN_GAP);
            let turning = speed.is_some_and(|s| s > 0.0);
            let ink = if turning { p.ink } else { p.muted };
            c.text(x, y + 61.0, &rpm(speed), text::VALUE, ink);
            c.text(x, y + 80.0, name, text::CAPTION, p.muted);
            meter(c, x, y + 91.0, width, fill, color::TRACK, color::COOL);
        }
    }
}
