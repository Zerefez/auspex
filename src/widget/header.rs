use super::{Button, Snapshot, Style, View};
use crate::design_system::tokens::{size, text};
use crate::design_system::Tone;
use crate::design_system::{icons, Canvas, Side};

pub const HEADER: f32 = size::PANEL_HEADER;

const MIDDLE: f32 = HEADER / 2.0;
const BUTTON_TOP: f32 = (HEADER - size::BUTTON) / 2.0;
const EDGE: f32 = 8.0;
const BACK_LEFT: f32 = EDGE;
const HIDE_LEFT: f32 = size::PANEL_WIDTH - size::BUTTON - EDGE;
const PIN_LEFT: f32 = HIDE_LEFT - size::BUTTON;
const SETTINGS_LEFT: f32 = PIN_LEFT - size::BUTTON;
const TITLE_LEFT: f32 = size::MARGIN + 20.0;

/// Which button in the title bar of `view` is at a point.
pub fn button_at(view: View, x: f32, y: f32) -> Option<Button> {
    let extra = match view {
        View::Open => (SETTINGS_LEFT, Button::Settings),
        View::Settings | View::Programs => (BACK_LEFT, Button::Back),
        View::Hidden | View::Peek => return None,
    };
    if !(BUTTON_TOP..BUTTON_TOP + size::BUTTON).contains(&y) {
        return None;
    }
    let buttons = [extra, (PIN_LEFT, Button::Pin), (HIDE_LEFT, Button::Hide)];
    buttons.into_iter().find(|(left, _)| (*left..left + size::BUTTON).contains(&x)).map(|(_, button)| button)
}

/// The most serious reading in words, then the buttons.
pub fn draw_status(c: &mut Canvas, snapshot: &Snapshot, style: Style) {
    let (tone, title) = snapshot.status();
    let colors = c.colors();
    draw_shared(c, style);
    // Teal would say that all is well.
    let unsure = snapshot.problem.is_some() && tone == Tone::Cool;
    c.dot(size::MARGIN + 5.0, MIDDLE, 5.0, if unsure { colors.muted } else { tone.color(colors) });
    c.text(TITLE_LEFT, MIDDLE + 5.2, title, text::TITLE, colors.ink);
    icons::sliders(c, SETTINGS_LEFT + size::BUTTON / 2.0, MIDDLE, colors.ink);
}

/// For the pages that the user opens from the main one.
pub fn draw_page(c: &mut Canvas, title: &str, style: Style) {
    let colors = c.colors();
    draw_shared(c, style);
    icons::back(c, BACK_LEFT + size::BUTTON / 2.0, MIDDLE, colors.ink);
    c.text(BACK_LEFT + size::BUTTON, MIDDLE + 5.2, title, text::TITLE, colors.ink);
}

fn draw_shared(c: &mut Canvas, style: Style) {
    let colors = c.colors();
    let center = size::BUTTON / 2.0;
    c.rect(0.0, 0.0, size::PANEL_WIDTH, HEADER, colors.surface);
    if style.pinned {
        c.round_rect(PIN_LEFT + 4.0, BUTTON_TOP + 4.0, 36.0, 36.0, 9.0, colors.ink);
    }
    let pin_ink = if style.pinned { colors.surface } else { colors.ink };
    icons::pin(c, PIN_LEFT + center, MIDDLE, pin_ink);
    let direction = if style.side == Side::Right { 1.0 } else { -1.0 };
    icons::hide(c, HIDE_LEFT + center, MIDDLE, direction, colors.ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::Problem;

    #[test]
    fn buttons_are_where_they_are_drawn() {
        let open = |x, y| button_at(View::Open, x, y);
        assert_eq!(open(222.0, 28.0), Some(Button::Settings));
        assert_eq!(open(266.0, 28.0), Some(Button::Pin));
        assert_eq!(open(310.0, 28.0), Some(Button::Hide));
        assert_eq!(open(100.0, 28.0), None);
        assert_eq!(open(310.0, 60.0), None);
        assert_eq!(button_at(View::Settings, 30.0, 28.0), Some(Button::Back));
        assert_eq!(button_at(View::Programs, 30.0, 28.0), Some(Button::Back));
        assert_eq!(button_at(View::Settings, 222.0, 28.0), None);
        assert_eq!(button_at(View::Peek, 30.0, 28.0), None);
    }

    #[test]
    fn every_title_fits_beside_the_buttons() {
        let mut titles = vec![Problem::NoDriver.title(), Problem::NoCpuSensors.title(), Snapshot::default().status().1];
        for tone in [Tone::Warm, Tone::Hot] {
            let mut each = [(); 4].map(|()| Snapshot::default());
            each[0].cpu.tone = tone;
            each[1].gpu.tone = tone;
            each[2].memory.tone = tone;
            each[3].built_in_gpu.tone = tone;
            titles.extend(each.iter().map(|s| s.status().1));
        }
        for title in titles {
            let end = TITLE_LEFT + Canvas::text_width(title, text::TITLE);
            assert!(end <= SETTINGS_LEFT + 8.0, "{title} ends at {end}");
        }
    }
}
