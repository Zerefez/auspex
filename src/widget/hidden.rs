use super::{Snapshot, Style};
use crate::design_system::tokens::size;
use crate::design_system::{Canvas, Side, Tone};
use tiny_skia::Pixmap;

const MOST_BARS: usize = 4;

/// Short bars on the screen edge that fill with load. A hot one is wider.
pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    let mut cells = snapshot.cells(style.shown);
    cells.truncate(MOST_BARS);
    let height = cells.len() as f32 * (size::STRIP_BAR + size::STRIP_GAP) - size::STRIP_GAP;
    let mut c = Canvas::new(size::STRIP_WIDTH_HOT, height, style.scale, style.theme);
    let colors = c.colors();
    for (i, cell) in cells.iter().enumerate() {
        let width = if cell.tone == Tone::Hot { size::STRIP_WIDTH_HOT } else { size::STRIP_WIDTH };
        let x = if style.side == Side::Right { size::STRIP_WIDTH_HOT - width } else { 0.0 };
        let y = i as f32 * (size::STRIP_BAR + size::STRIP_GAP);
        let filled = (size::STRIP_BAR * cell.fill).max(1.0);
        c.rect(x, y, width, size::STRIP_BAR, colors.surface);
        c.rect(x, y + size::STRIP_BAR - filled, width, filled, cell.tone.color(colors));
    }
    c.into_pixels()
}
