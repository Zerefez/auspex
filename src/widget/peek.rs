use super::{Snapshot, Style};
use crate::design_system::components::{background, meter};
use crate::design_system::tokens::{size, text};
use crate::design_system::Canvas;
use crate::features::format::MISSING;
use crate::features::Cell;
use tiny_skia::Pixmap;

/// A narrow rail with one number per feature.
pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    let cells = snapshot.cells(style.shown);
    let mut c = Canvas::new(size::RAIL_WIDTH, cells.len() as f32 * size::RAIL_CELL, style.scale, style.theme);
    for (i, cell) in cells.iter().enumerate() {
        draw_cell(&mut c, i as f32 * size::RAIL_CELL, cell);
    }
    c.frame(style.side);
    c.into_pixels()
}

fn draw_cell(c: &mut Canvas, y: f32, cell: &Cell) {
    let p = background(c, y, size::RAIL_WIDTH, size::RAIL_CELL, cell.tone);
    let x = size::RAIL_MARGIN;
    c.text(x, y + 25.5, cell.label, text::CAPTION, p.muted);
    let end = c.text(x, y + 53.0, &cell.value, text::VALUE_LARGE, p.number);
    if cell.value != MISSING {
        c.text(end + 2.0, y + 53.0, cell.unit, text::UNIT, p.number);
    }
    meter(c, x, y + 67.0, size::RAIL_WIDTH - x - 10.0, cell.fill, p.track, p.mark);
}
