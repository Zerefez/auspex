use super::{Snapshot, Style};
use crate::design_system::tokens::{color, size};
use crate::design_system::{Canvas, Side, Tone};
use tiny_skia::Pixmap;

const BARS: usize = 4;
const HEIGHT: f32 = BARS as f32 * (size::STRIP_BAR + size::STRIP_GAP) - size::STRIP_GAP;

/// Four short bars on the screen edge that fill with load. A hot one is wider.
pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    let mut c = Canvas::new(size::STRIP_WIDTH_HOT, HEIGHT, style.scale);
    for (i, cell) in snapshot.cells().iter().take(BARS).enumerate() {
        let width = if cell.tone == Tone::Hot { size::STRIP_WIDTH_HOT } else { size::STRIP_WIDTH };
        let x = if style.side == Side::Right { size::STRIP_WIDTH_HOT - width } else { 0.0 };
        let y = i as f32 * (size::STRIP_BAR + size::STRIP_GAP);
        let filled = (size::STRIP_BAR * cell.fill).max(1.0);
        c.rect(x, y, width, size::STRIP_BAR, color::SURFACE);
        c.rect(x, y + size::STRIP_BAR - filled, width, filled, cell.tone.color());
    }
    c.into_pixels()
}
