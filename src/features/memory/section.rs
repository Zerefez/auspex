use super::MemoryReading;
use crate::design_system::components::{background, fraction, ticks, value_with_note};
use crate::design_system::tokens::size;
use crate::design_system::Canvas;
use crate::features::cell::alert_for;
use crate::features::format::number;
use crate::features::{Cell, Section};

const HEIGHT: f32 = 84.0;

impl Section for MemoryReading {
    fn cell(&self) -> Cell {
        Cell {
            label: "RAM",
            value: number(self.percent(), 0, ""),
            unit: "%",
            fill: fraction(self.percent(), 100.0),
            tone: self.tone,
        }
    }

    fn height(&self) -> f32 {
        HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        let p = background(c, y, size::PANEL_WIDTH, HEIGHT, self.tone);
        let note = self.installed.map_or(String::new(), |gib| format!("of {gib:.0} GB"));
        value_with_note(c, y + 36.0, "RAM", &number(self.used, 1, ""), &note, &p);
        ticks(c, y + 51.0, fraction(self.percent(), 100.0), &p);
    }

    fn alert(&self) -> Option<&'static str> {
        alert_for(self.tone, "RAM filling up", "RAM almost full")
    }
}
