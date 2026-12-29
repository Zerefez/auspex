use super::header::HEADER;
use super::{Button, Problem};
use crate::design_system::components::{background, on_push_button, push_button, Push};
use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Tone};

pub const HEIGHT: f32 = 68.0;

const RIGHT: f32 = size::PANEL_WIDTH - size::MARGIN;
const MIDDLE: f32 = HEADER + HEIGHT / 2.0;

/// Below the title bar: which driver is missing, and a button that installs it.
pub fn draw(c: &mut Canvas, problem: Problem, installing: bool) {
    let p = background(c, HEADER, size::PANEL_WIDTH, HEIGHT, Tone::Cool);
    let sensors = if problem == Problem::NoFanDriver { "Motherboard fans" } else { "CPU temperature and fans" };
    c.text(size::MARGIN, HEADER + 30.0, sensors, text::BODY, p.ink);
    c.text(size::MARGIN, HEADER + 48.0, "need this free driver", text::BODY, p.ink);
    let (name, push) = if installing { ("Installing", Push::Busy) } else { ("Install", Push::Main) };
    push_button(c, RIGHT, MIDDLE, name, push);
}

pub fn button_at(x: f32, y: f32) -> Option<Button> {
    on_push_button(RIGHT, MIDDLE, x, y).then_some(Button::InstallDriver)
}
