use super::{Snapshot, Style};
use crate::design_system::tokens::{color, size, text};
use crate::design_system::{icons, Canvas, Side};
use tiny_skia::Pixmap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Pin,
    Hide,
}

const BUTTON_TOP: f32 = (size::PANEL_HEADER - size::BUTTON) / 2.0;
const HIDE_LEFT: f32 = size::PANEL_WIDTH - size::BUTTON - 8.0;
const PIN_LEFT: f32 = HIDE_LEFT - size::BUTTON;

/// Which button is at a point, in design pixels.
pub fn button_at(x: f32, y: f32) -> Option<Button> {
    let within = |left: f32| (left..left + size::BUTTON).contains(&x);
    match (BUTTON_TOP..BUTTON_TOP + size::BUTTON).contains(&y) {
        true if within(PIN_LEFT) => Some(Button::Pin),
        true if within(HIDE_LEFT) => Some(Button::Hide),
        _ => None,
    }
}

/// The full panel: a title, then every section.
pub fn draw(snapshot: &Snapshot, style: Style) -> Pixmap {
    let mut height = size::PANEL_HEADER;
    snapshot.visit_sections(|section| height += section.height());
    let mut c = Canvas::new(size::PANEL_WIDTH, height, style.scale);
    draw_header(&mut c, snapshot, style);
    let mut y = size::PANEL_HEADER;
    snapshot.visit_sections(|section| {
        section.draw(&mut c, y);
        y += section.height();
    });
    c.frame(style.side);
    c.into_pixels()
}

fn draw_header(c: &mut Canvas, snapshot: &Snapshot, style: Style) {
    let (tone, title) = snapshot.status();
    let middle = size::PANEL_HEADER / 2.0;
    c.rect(0.0, 0.0, size::PANEL_WIDTH, size::PANEL_HEADER, color::SURFACE);
    c.dot(size::MARGIN + 5.0, middle, 5.0, tone.color());
    c.text(size::MARGIN + 20.0, middle + 5.2, title, text::TITLE, color::INK);

    let center = size::BUTTON / 2.0;
    if style.pinned {
        c.round_rect(PIN_LEFT + 4.0, BUTTON_TOP + 4.0, 36.0, 36.0, 9.0, color::INK);
    }
    let pin_ink = if style.pinned { color::SURFACE } else { color::INK };
    icons::pin(c, PIN_LEFT + center, middle, pin_ink);
    let direction = if style.side == Side::Right { 1.0 } else { -1.0 };
    icons::hide(c, HIDE_LEFT + center, middle, direction, color::INK);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_where_they_are_drawn() {
        assert_eq!(button_at(266.0, 28.0), Some(Button::Pin));
        assert_eq!(button_at(310.0, 28.0), Some(Button::Hide));
        assert_eq!(button_at(100.0, 28.0), None);
        assert_eq!(button_at(310.0, 60.0), None);
    }
}
