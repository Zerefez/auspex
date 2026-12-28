use super::header::{self, HEADER};
use super::{notice, Problem, Shown, Snapshot, Style};
use crate::design_system::tokens::size;
use crate::design_system::Canvas;
use tiny_skia::Pixmap;

/// A missing driver gets a notice below the title.
fn notice_height(snapshot: &Snapshot) -> f32 {
    if snapshot.problem.is_some_and(Problem::needs_driver) {
        notice::HEIGHT
    } else {
        0.0
    }
}

pub fn height(snapshot: &Snapshot, shown: Shown) -> f32 {
    let mut height = HEADER + notice_height(snapshot);
    snapshot.visit_sections(shown, |section| height += section.height());
    height
}

/// The full panel: a title, then every section the user wants to see.
pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    let height = height(snapshot, style.shown);
    let mut c = Canvas::new(size::PANEL_WIDTH, height, style.scale, style.theme);
    header::draw_status(&mut c, snapshot, style);
    if let Some(problem) = snapshot.problem.filter(|problem| problem.needs_driver()) {
        notice::draw(&mut c, problem, style.installing);
    }
    let mut y = HEADER + notice_height(snapshot);
    snapshot.visit_sections(style.shown, |section| {
        section.draw(&mut c, y);
        y += section.height();
    });
    c.into_panel(style.side)
}
