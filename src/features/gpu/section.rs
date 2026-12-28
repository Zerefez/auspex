use super::GpuReading;
use crate::design_system::components::{background, Gauge, Stat};
use crate::design_system::tokens::{size, text};
use crate::design_system::Canvas;
use crate::features::cell::alert_for;
use crate::features::format::{clock, number};
use crate::features::{Cell, Section};

impl Section for GpuReading {
    fn cell(&self) -> Cell {
        Cell::chip("GPU", self.celsius, self.load, self.tone)
    }

    fn height(&self) -> f32 {
        Gauge::HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        let gauge = Gauge {
            title: "GPU",
            model: &self.name,
            temperature: number(self.celsius, 0, "°"),
            stats: [
                Stat { name: "Load", value: number(self.load, 0, "%") },
                Stat { name: "Power", value: number(self.watts, 0, " W") },
                clock(self.megahertz),
            ],
            history: &self.history,
            tone: self.tone,
        };
        gauge.draw(c, y);
    }

    fn alert(&self) -> Option<&'static str> {
        alert_for(self.tone, "GPU running warm", "GPU too hot")
    }
}

const ROW_HEIGHT: f32 = 52.0;

/// Built-in graphics besides the main card, in a single row to keep the panel small. Its
/// power is already in that of the CPU.
pub struct BuiltInGpu<'a>(pub &'a GpuReading);

impl Section for BuiltInGpu<'_> {
    fn cell(&self) -> Cell {
        Cell::chip("iGPU", self.0.celsius, self.0.load, self.0.tone)
    }

    fn height(&self) -> f32 {
        ROW_HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        const COLUMN: f32 = 58.0;
        let p = background(c, y, size::PANEL_WIDTH, ROW_HEIGHT, self.0.tone);
        let baseline = y + 31.5;
        c.text(size::MARGIN, baseline, "iGPU", text::TITLE, p.ink);
        let values = [
            (number(self.0.watts, 0, " W"), p.ink),
            (number(self.0.load, 0, "%"), p.ink),
            (number(self.0.celsius, 0, "°"), p.number),
        ];
        for (i, (value, ink)) in values.iter().enumerate() {
            let right = size::PANEL_WIDTH - size::MARGIN - i as f32 * COLUMN;
            c.text_right(right, baseline, value, text::VALUE_SMALL, *ink);
        }
    }

    fn alert(&self) -> Option<&'static str> {
        alert_for(self.0.tone, "iGPU running warm", "iGPU too hot")
    }
}
