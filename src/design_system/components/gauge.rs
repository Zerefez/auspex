use super::block::{background, heading};
use super::graph::{graph, Sample};
use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Palette, Tone};

pub struct Stat {
    pub name: &'static str,
    pub value: String,
}

impl Stat {
    const GAP: f32 = 16.0;

    /// As wide as the wider text, but not so narrow that a changing number moves its neighbours.
    fn width(&self) -> f32 {
        const NARROWEST: f32 = 42.0;
        let value = Canvas::text_width(&self.value, text::VALUE_SMALL);
        value.max(Canvas::text_width(self.name, text::CAPTION)).max(NARROWEST)
    }
}

/// A chip's block: big temperature, three figures and the last minute.
pub struct Gauge<'a> {
    pub title: &'static str,
    pub model: &'a str,
    pub temperature: String,
    pub stats: [Stat; 3],
    pub history: &'a [Sample],
    pub tone: Tone,
}

impl Gauge<'_> {
    pub const HEIGHT: f32 = 169.0;
    /// Large digits carry their own side space, so they start a little further left.
    const TEMPERATURE_LEFT: f32 = size::MARGIN - 2.5;

    pub fn draw(&self, c: &mut Canvas, y: f32) {
        let p = background(c, y, size::PANEL_WIDTH, Self::HEIGHT, self.tone);
        heading(c, y + 30.0, self.title, self.model, &p);
        c.text(Self::TEMPERATURE_LEFT, y + 91.5, &self.temperature, text::DISPLAY, p.number);
        self.draw_stats(c, y, &p);
        graph(c, y + 113.0, self.history, &p);
    }

    /// Columns end at the right margin, each as wide as its widest text.
    fn draw_stats(&self, c: &mut Canvas, y: f32, p: &Palette) {
        let mut right = size::PANEL_WIDTH - size::MARGIN;
        for stat in self.stats.iter().rev() {
            let width = stat.width();
            c.text(right - width, y + 75.0, &stat.value, text::VALUE_SMALL, p.ink);
            c.text(right - width, y + 92.5, stat.name, text::CAPTION, p.muted);
            right -= width + Stat::GAP;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_widest_numbers_stay_apart() {
        let stats = [("Load", "100%"), ("Power", "250 W"), ("MHz", "5225.0")];
        let widths = stats.map(|(name, value)| Stat { name, value: value.into() }.width());
        let left = size::PANEL_WIDTH - size::MARGIN - widths.iter().sum::<f32>() - 2.0 * Stat::GAP;
        let end = Gauge::TEMPERATURE_LEFT + Canvas::text_width("100°", text::DISPLAY);
        assert!(end < left, "the temperature ends at {end}, the figures start at {left}");
    }
}
