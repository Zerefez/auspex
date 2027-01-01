use super::header::HEADER;
use super::{Button, Missing};
use crate::design_system::components::{background, on_push_button, push_button, Push};
use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Tone};

pub const HEIGHT: f32 = 68.0;

const RIGHT: f32 = size::PANEL_WIDTH - size::MARGIN;
const MIDDLE: f32 = HEADER + HEIGHT / 2.0;

/// Below the title bar: what is missing, and a button to get it.
pub fn draw(c: &mut Canvas, missing: Missing, installing: bool) {
    let p = background(c, HEADER, size::PANEL_WIDTH, HEIGHT, Tone::Cool);
    let (reading, needs, button, busy) = match missing {
        Missing::Driver => ("CPU temperature and fans", "need this free driver", "Install", "Installing"),
        Missing::FanDriver => ("Motherboard fans", "need this free driver", "Install", "Installing"),
        Missing::PowerPermission => ("CPU power", "needs your permission", "Allow", "Asking"),
    };
    c.text(size::MARGIN, HEADER + 30.0, reading, text::BODY, p.ink);
    c.text(size::MARGIN, HEADER + 48.0, needs, text::BODY, p.ink);
    let (name, push) = if installing { (busy, Push::Busy) } else { (button, Push::Main) };
    push_button(c, RIGHT, MIDDLE, name, push);
}

pub fn button_at(x: f32, y: f32) -> Option<Button> {
    on_push_button(RIGHT, MIDDLE, x, y).then_some(Button::GetMissing)
}
