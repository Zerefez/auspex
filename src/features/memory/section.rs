use super::MemoryReading;
use crate::design_system::components::{background, fraction, ticks, value_with_note};
use crate::design_system::tokens::{size, text};
use crate::design_system::{icons, Canvas, Palette, Tone};
use crate::features::cell::alert_for;
use crate::features::format::number;
use crate::features::gpu::GpuReading;
use crate::features::{programs, Cell, Section};

const HEIGHT: f32 = 84.0;
const GAP: f32 = 20.0;
const HALF: f32 = (size::CONTENT - GAP) / 2.0;
const NOTE_GAP: f32 = 5.0;

/// The arrow after the title, which says that the block opens something.
const ARROW_WIDTH: f32 = 4.5;
const ARROW_GAP: f32 = 5.0;

/// The memory of the PC, and beside it that of a separate graphics card.
pub struct Memory<'a> {
    pub ram: &'a MemoryReading,
    pub gpu: &'a GpuReading,
}

impl Memory<'_> {
    /// Used and total. Built-in graphics uses the PC's memory, so it has none to show.
    fn vram(&self) -> Option<(Option<f64>, f64)> {
        let total = self.gpu.memory_total_gib.filter(|_| !self.gpu.built_in)?;
        Some((self.gpu.memory_gib, total))
    }
}

/// "15.6" and "/ 32 GB", or "150" and "/ 192 GB" where a decimal would say little.
pub fn amount(used: Option<f64>, total: Option<f64>) -> (String, String) {
    let decimals = usize::from(total.is_none_or(|gib| gib < 99.5));
    (number(used, decimals, ""), total.map_or(String::new(), |gib| format!("/ {gib:.0} GB")))
}

#[allow(clippy::too_many_arguments)]
fn half(c: &mut Canvas, x: f32, y: f32, title: &str, used: Option<f64>, total: Option<f64>, fill: f32, p: &Palette) {
    let (used, total) = amount(used, total);
    c.text(x, y + 36.0, title, text::TITLE, p.ink);
    c.text_right(x + HALF, y + 36.0, &total, text::CAPTION, p.muted);
    let end = x + HALF - Canvas::text_width(&total, text::CAPTION) - NOTE_GAP;
    c.text_right(end, y + 36.0, &used, text::VALUE_SMALL, p.number);
    ticks(c, x, y + 51.0, HALF, fill, p);
}

fn arrow(c: &mut Canvas, y: f32, p: &Palette) {
    let end = size::MARGIN + Canvas::text_width("RAM", text::TITLE);
    icons::next(c, end + ARROW_GAP + ARROW_WIDTH / 2.0, y + 31.0, p.muted);
}

impl Section for Memory<'_> {
    fn cell(&self) -> Cell {
        let percent = self.ram.percent();
        Cell {
            label: "RAM",
            value: number(percent, 0, ""),
            unit: "%",
            fill: fraction(percent, 100.0),
            tone: self.ram.tone,
        }
    }

    fn height(&self) -> f32 {
        HEIGHT
    }

    fn draw(&self, c: &mut Canvas, y: f32) {
        let p = background(c, y, size::PANEL_WIDTH, HEIGHT, self.ram.tone);
        let fill = fraction(self.ram.percent(), 100.0);
        if programs::ARE_SUPPORTED {
            arrow(c, y, &p);
        }
        let Some((used, total)) = self.vram() else {
            let note = self.ram.installed.map_or(String::new(), |gib| format!("of {gib:.0} GB"));
            value_with_note(c, y + 36.0, "RAM", &number(self.ram.used, 1, ""), &note, &p);
            ticks(c, size::MARGIN, y + 51.0, size::CONTENT, fill, &p);
            return;
        };
        half(c, size::MARGIN, y, "RAM", self.ram.used, self.ram.installed, fill, &p);
        // Games fill it on purpose, so only the RAM turns orange. Red fills the whole block.
        let calm = if self.ram.tone == Tone::Hot { p } else { Tone::Cool.palette(c.colors()) };
        half(c, size::MARGIN + HALF + GAP, y, "VRAM", used, Some(total), fraction(used, total), &calm);
    }

    fn alert(&self) -> Option<&'static str> {
        alert_for(self.ram.tone, "RAM filling up", "RAM almost full")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_halves_have_room_for_large_numbers() {
        for (title, used, total) in [
            ("RAM", 15.6, 32.0),
            ("RAM", 88.8, 96.0),
            ("RAM", 99.9, 192.0),
            ("RAM", 180.4, 192.0),
            ("VRAM", 31.5, 32.0),
        ] {
            let (used, total) = amount(Some(used), Some(total));
            let width = Canvas::text_width(title, text::TITLE)
                + if title == "RAM" { ARROW_GAP + ARROW_WIDTH } else { 0.0 }
                + Canvas::text_width(&used, text::VALUE_SMALL)
                + Canvas::text_width(&total, text::CAPTION);
            assert!(width + NOTE_GAP + 6.0 <= HALF, "{title} {used} {total} needs {width}");
        }
    }

    #[test]
    fn only_a_separate_card_has_its_own_memory() {
        let ram = MemoryReading::default();
        let vram = |built_in, memory_total_gib| {
            let gpu = GpuReading { built_in, memory_total_gib, ..Default::default() };
            Memory { ram: &ram, gpu: &gpu }.vram().is_some()
        };
        assert!(vram(false, Some(12.0)));
        assert!(!vram(true, Some(0.5)));
        assert!(!vram(false, None));
    }
}
