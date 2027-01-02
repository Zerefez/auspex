use super::GpuReading;
use crate::design_system::components::{Gauge, Stat};
use crate::design_system::Canvas;
use crate::features::cell::alert_for;
use crate::features::format::{clock, number};
use crate::features::{Cell, Section};

impl GpuReading {
    /// Built-in graphics often needs less than a watt.
    pub fn watts_text(&self) -> String {
        number(self.watts, if self.built_in { 1 } else { 0 }, " W")
    }

    fn gauge(&self, title: &'static str) -> Gauge<'_> {
        Gauge {
            title,
            model: &self.name,
            temperature: number(self.celsius, 1, "°"),
            stats: [
                Stat { name: "Load", value: number(self.load, 0, "%") },
                Stat { name: "Power", value: self.watts_text() },
                clock(self.megahertz),
            ],
            history: &self.history,
            tone: self.tone,
        }
    }

    /// A card that sleeps has no temperature, but its load still says something.
    fn tile(&self, label: &'static str) -> Cell {
        let cell = Cell::chip(label, self.celsius, self.load, self.tone);
        match (self.celsius, self.load) {
            (None, Some(load)) => Cell { value: number(Some(load), 0, ""), unit: "%", ..cell },
            _ => cell,
        }
    }
}

impl Section for GpuReading {
    fn cell(&self) -> Cell {
        self.tile("GPU")
    }

    fn height(&self) -> f32 {
        Gauge::HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        self.gauge("GPU").draw(c, y);
    }

    fn alert(&self) -> Option<&'static str> {
        alert_for(self.tone, "GPU running warm", "GPU too hot")
    }
}

/// Built-in graphics besides the main card. Its power is already in that of the CPU.
pub struct BuiltInGpu<'a>(pub &'a GpuReading);

impl Section for BuiltInGpu<'_> {
    fn cell(&self) -> Cell {
        self.0.tile("iGPU")
    }

    fn height(&self) -> f32 {
        Gauge::HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        self.0.gauge("iGPU").draw(c, y);
    }

    fn alert(&self) -> Option<&'static str> {
        alert_for(self.0.tone, "iGPU running warm", "iGPU too hot")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::format::MISSING;

    #[test]
    fn a_tile_without_a_temperature_has_the_load() {
        let asleep = GpuReading { load: Some(0.0), ..Default::default() };
        assert_eq!((asleep.cell().value.as_str(), asleep.cell().unit), ("0", "%"));
        let awake = GpuReading { celsius: Some(63.0), ..asleep };
        assert_eq!((awake.cell().value.as_str(), awake.cell().unit), ("63°", ""));
        assert_eq!(GpuReading::default().cell().value, MISSING);
    }

    #[test]
    fn the_little_power_of_built_in_graphics_is_not_rounded_away() {
        let built_in = GpuReading { built_in: true, watts: Some(0.176), ..Default::default() };
        assert_eq!(built_in.watts_text(), "0.2 W");
        assert_eq!(GpuReading { built_in: false, watts: Some(83.6), ..built_in }.watts_text(), "84 W");
    }
}
