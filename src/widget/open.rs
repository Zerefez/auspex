use super::header::{self, HEADER};
use super::{Snapshot, Style};
use crate::design_system::tokens::size;
use crate::design_system::Canvas;
use tiny_skia::Pixmap;

/// The full panel: a title, then every section the user wants to see.
pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    let mut height = HEADER;
    snapshot.visit_sections(style.shown, |section| height += section.height());
    let mut c = Canvas::new(size::PANEL_WIDTH, height, style.scale, style.theme);
    header::draw_status(&mut c, snapshot, style);
    let mut y = HEADER;
    snapshot.visit_sections(style.shown, |section| {
        section.draw(&mut c, y);
        y += section.height();
    });
    c.frame(style.side);
    c.into_pixels()
}
