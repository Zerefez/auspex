use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Palette, Tone};

const RIGHT: f32 = size::PANEL_WIDTH - size::MARGIN;

/// Fills a block's area and separates it from the one above.
pub fn background(c: &mut Canvas, y: f32, width: f32, height: f32, tone: Tone) -> Palette {
    let palette = tone.palette(c.colors());
    c.rect(0.0, y, width, height, palette.fill);
    if tone != Tone::Hot {
        c.rect(0.0, y, width, size::HAIRLINE, c.colors().line);
    }
    palette
}

/// A title on the left and a small note on the right.
pub fn heading(c: &mut Canvas, baseline: f32, title: &str, note: &str, p: &Palette) {
    c.text(size::MARGIN, baseline, title, text::TITLE, p.ink);
    c.text_right(RIGHT, baseline, note, text::CAPTION, p.muted);
}

/// A title on the left; a large value followed by a small note on the right.
pub fn value_with_note(c: &mut Canvas, baseline: f32, title: &str, value: &str, note: &str, p: &Palette) {
    const GAP: f32 = 5.0;
    heading(c, baseline, title, note, p);
    let end = RIGHT - Canvas::text_width(note, text::CAPTION) - GAP;
    c.text_right(end, baseline, value, text::VALUE, p.number);
}
