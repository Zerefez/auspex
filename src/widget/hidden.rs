use super::{Snapshot, Style};
use crate::design_system::components::{background, meter_up};
use crate::design_system::tokens::size;
use crate::design_system::Canvas;
use tiny_skia::Pixmap;

/// The peek rail made thin: the same shape and cells, with only a bar in each.
pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    const X: f32 = (size::STRIP_WIDTH - size::METER) / 2.0;
    const ABOVE: f32 = 4.0;
    const BAR: f32 = 9.0;
    let cells = snapshot.cells(style.shown);
    let mut c = Canvas::new(size::STRIP_WIDTH, cells.len() as f32 * size::STRIP_CELL, style.scale, style.theme);
    for (i, cell) in cells.iter().enumerate() {
        let y = i as f32 * size::STRIP_CELL;
        let p = background(&mut c, y, size::STRIP_WIDTH, size::STRIP_CELL, cell.tone);
        meter_up(&mut c, X, y + ABOVE, BAR, cell.fill, p.track, p.mark);
    }
    c.into_notch(style.side, size::STRIP_RADIUS, size::STRIP_FLARE)
}

#[cfg(test)]
mod tests {
    use crate::design_system::tokens::size;
    use crate::design_system::{Side, Theme, Tone, Zoom};
    use crate::features::programs::List;
    use crate::features::update::Status;
    use crate::widget::{render, Shown, Snapshot, Style, View};
    use tiny_skia::Pixmap;

    fn strip(snapshot: &Snapshot, side: Side) -> Pixmap {
        let style = Style {
            side,
            scale: 1.0,
            pinned: false,
            theme: Theme::Dark,
            zoom: Zoom::default(),
            shown: Shown::default(),
            starts_with_windows: false,
            over_full_screen: false,
            installing: false,
            update: Status::Unknown,
            first_row: 0,
        };
        render(View::Hidden, snapshot, &List::default(), style)
    }

    #[test]
    fn the_strip_is_one_piece_with_every_reading() {
        let snapshot = Snapshot::default();
        let cells = snapshot.cells(Shown::default()).len() as f32;
        for (side, edge, desktop) in [(Side::Right, 6, 0), (Side::Left, 0, 6)] {
            let strip = strip(&snapshot, side);
            assert_eq!(strip.width() as f32, size::STRIP_WIDTH);
            assert_eq!(strip.height() as f32, cells * size::STRIP_CELL + 2.0 * size::STRIP_FLARE);
            let alpha = |x, y| strip.pixel(x, y).unwrap().alpha();
            let body = size::STRIP_FLARE as u32..strip.height() - size::STRIP_FLARE as u32;
            assert!(body.clone().all(|y| alpha(edge, y) == 255), "{side:?}: no gaps between the cells");
            assert!(alpha(desktop, body.start) < 128 && alpha(desktop, body.end - 1) < 128, "{side:?}: round corners");
        }
    }

    #[test]
    fn a_hot_reading_fills_its_cell_like_in_the_rail() {
        let mut snapshot = Snapshot::default();
        snapshot.gpu.tone = Tone::Hot;
        let strip = strip(&snapshot, Side::Right);
        let red = Theme::Dark.colors().hot;
        let is_red = |cell: f32| {
            let pixel = strip.pixel(5, (size::STRIP_FLARE + (cell + 0.5) * size::STRIP_CELL) as u32).unwrap();
            (pixel.red(), pixel.green(), pixel.blue()) == (red.0, red.1, red.2)
        };
        assert_eq!([0.0, 1.0, 2.0].map(is_red), [false, true, false]);
    }
}
