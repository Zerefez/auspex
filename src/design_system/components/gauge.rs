use super::block::{background, heading};
use super::graph::{graph, Sample};
use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Palette, Tone};

pub struct Stat {
    pub name: &'static str,
    pub value: String,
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

    pub fn draw(&self, c: &mut Canvas, y: f32) {
        let p = background(c, y, size::PANEL_WIDTH, Self::HEIGHT, self.tone);
        heading(c, y + 30.0, self.title, self.model, &p);
        // Large digits carry their own side space, so they start a little further left.
        c.text(size::MARGIN - 2.5, y + 91.5, &self.temperature, text::DISPLAY, p.number);
        self.draw_stats(c, y, &p);
        graph(c, y + 113.0, self.history, &p);
    }

    /// Columns end at the right margin, each as wide as its widest text.
    fn draw_stats(&self, c: &mut Canvas, y: f32, p: &Palette) {
        const NARROWEST: f32 = 42.0;
        const GAP: f32 = 16.0;
        let mut right = size::PANEL_WIDTH - size::MARGIN;
        for stat in self.stats.iter().rev() {
            let width = Canvas::text_width(&stat.value, text::VALUE_SMALL)
                .max(Canvas::text_width(stat.name, text::CAPTION))
                .max(NARROWEST);
            c.text(right - width, y + 75.0, &stat.value, text::VALUE_SMALL, p.ink);
            c.text(right - width, y + 92.5, stat.name, text::CAPTION, p.muted);
            right -= width + GAP;
        }
    }
}
