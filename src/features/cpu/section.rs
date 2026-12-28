use super::CpuReading;
use crate::design_system::components::{Gauge, Stat};
use crate::design_system::Canvas;
use crate::features::cell::alert_for;
use crate::features::format::number;
use crate::features::{Cell, Section};

impl Section for CpuReading {
    fn cell(&self) -> Cell {
        Cell::chip("CPU", self.celsius, self.load, self.tone)
    }

    fn height(&self) -> f32 {
        Gauge::HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        let gauge = Gauge {
            title: "CPU",
            model: &self.name,
            temperature: number(self.celsius, 0, "°"),
            stats: [
                Stat { name: "Load", value: number(self.load, 0, "%") },
                Stat { name: "Power", value: number(self.watts, 0, " W") },
                Stat { name: "Clock", value: number(self.megahertz.map(|m| m / 1000.0), 1, " GHz") },
            ],
            history: &self.history,
            tone: self.tone,
        };
        gauge.draw(c, y);
    }

    fn alert(&self) -> Option<&'static str> {
        alert_for(self.tone, "CPU running warm", "CPU too hot")
    }
}
