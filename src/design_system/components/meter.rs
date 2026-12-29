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

/// A `meter` that fills from the bottom. It is so short that any load shows as a dot at least,
/// and so thin that its sides have to lie on whole pixels.
pub fn meter_up(c: &mut Canvas, x: f32, y: f32, height: f32, fill: f32, track: Color, mark: Color) {
    let (left, top, bottom) = (c.snap(x), c.snap(y), c.snap(y + height));
    let width = c.snap(x + size::METER) - left;
    c.round_rect(left, top, width, bottom - top, width / 2.0, track);
    if fill > 0.0 {
        let filled = ((bottom - top) * fill).max(width);
        c.round_rect(left, bottom - filled, width, filled, width / 2.0, mark);
    }
}

/// A row of ticks; the last filled one carries the mark colour.
pub fn ticks(c: &mut Canvas, x: f32, y: f32, width: f32, fill: f32, p: &Palette) {
    const STEP: f32 = 9.5;
    const WIDTH: f32 = 6.0;
    const HEIGHT: f32 = 16.0;
    let gaps = ((width - WIDTH) / STEP).round();
    let step = (width - WIDTH) / gaps;
    let count = gaps as usize + 1;
    let filled = (fill * count as f32).round() as usize;
    for i in 0..count {
        let ink = match (i + 1).cmp(&filled) {
            std::cmp::Ordering::Less => p.ink,
            std::cmp::Ordering::Equal => p.mark,
            std::cmp::Ordering::Greater => p.track,
        };
        c.rect(x + i as f32 * step, y, WIDTH, HEIGHT, ink);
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
