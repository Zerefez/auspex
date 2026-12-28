use super::header::{self, HEADER};
use super::{notice, Snapshot, Style};
use crate::design_system::tokens::size;
use crate::design_system::Canvas;
use tiny_skia::Pixmap;

/// The full panel: a title, then every section the user wants to see.
pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    let missing_driver = snapshot.problem.filter(|problem| problem.needs_driver());
    let notice_height = missing_driver.map_or(0.0, |_| notice::HEIGHT);
    let mut height = HEADER + notice_height;
    snapshot.visit_sections(style.shown, |section| height += section.height());
    let mut c = Canvas::new(size::PANEL_WIDTH, height, style.scale, style.theme);
    header::draw_status(&mut c, snapshot, style);
    if let Some(problem) = missing_driver {
        notice::draw(&mut c, problem, style.installing);
    }
    let mut y = HEADER + notice_height;
    snapshot.visit_sections(style.shown, |section| {
        section.draw(&mut c, y);
        y += section.height();
    });
    c.frame(style.side);
    c.into_pixels()
}
