use crate::design_system::tokens::{size, text, Color};
use crate::design_system::{Canvas, Palette};

/// `value` as a part of `whole`, from 0 to 1. A missing value draws as empty.
pub fn fraction(value: Option<f64>, whole: f64) -> f32 {
    value.map_or(0.0, |v| (v / whole).clamp(0.0, 1.0) as f32)
}

/// A thin rounded bar.
pub fn meter(c: &mut Canvas, x: f32, y: f32, width: f32, fill: f32, track: Color, mark: Color) {
    let radius = size::METER / 2.0;
    c.round_rect(x, y, width, size::METER, radius, track);
    let filled = width * fill;
    if filled > 0.0 {
        c.round_rect(x, y, filled, size::METER, radius.min(filled / 2.0), mark);
    }
}

/// A row of ticks across the panel; the last filled one carries the mark colour.
pub fn ticks(c: &mut Canvas, y: f32, fill: f32, p: &Palette) {
    const COUNT: usize = 32;
    const WIDTH: f32 = 6.0;
    const HEIGHT: f32 = 16.0;
    let step = (size::CONTENT - WIDTH) / (COUNT - 1) as f32;
    let filled = (fill * COUNT as f32).round() as usize;
    for i in 0..COUNT {
        let ink = match (i + 1).cmp(&filled) {
            std::cmp::Ordering::Less => p.ink,
            std::cmp::Ordering::Equal => p.mark,
            std::cmp::Ordering::Greater => p.track,
        };
        c.rect(size::MARGIN + i as f32 * step, y, WIDTH, HEIGHT, ink);
    }
}

pub struct Part {
    pub name: &'static str,
    pub value: String,
    pub fill: f32,
    pub color: Color,
}

/// Several amounts in one bar, with a legend below.
pub fn stacked(c: &mut Canvas, y: f32, parts: &[Part]) {
    const HEIGHT: f32 = 10.0;
    const GAP: f32 = 2.0;
    c.rect(size::MARGIN, y, size::CONTENT, HEIGHT, c.colors().track);
    let (mut bar_x, mut legend_x) = (size::MARGIN, size::MARGIN);
    for part in parts {
        let width = size::CONTENT * part.fill;
        c.rect(bar_x, y, width, HEIGHT, part.color);
        bar_x += width + GAP;
        legend_x = legend(c, legend_x, y + 31.5, part);
    }
}

fn legend(c: &mut Canvas, x: f32, baseline: f32, part: &Part) -> f32 {
    const SWATCH: f32 = 8.0;
    let colors = c.colors();
    c.rect(x, baseline - 8.5, SWATCH, SWATCH, part.color);
    let end = c.text(x + SWATCH + 6.0, baseline, part.name, text::CAPTION, colors.muted);
    c.text(end + 5.0, baseline, &part.value, text::CAPTION, colors.ink) + 18.0
}
