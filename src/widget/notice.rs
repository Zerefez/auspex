use super::header::HEADER;
use super::{Button, Problem};
use crate::design_system::components::background;
use crate::design_system::tokens::{size, text};
use crate::design_system::{Canvas, Tone};

pub const HEIGHT: f32 = 68.0;

const BUTTON_WIDTH: f32 = 84.0;
const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_LEFT: f32 = size::PANEL_WIDTH - size::MARGIN - BUTTON_WIDTH;
const BUTTON_TOP: f32 = HEADER + (HEIGHT - BUTTON_HEIGHT) / 2.0;

/// Below the title bar: which driver is missing, and a button that installs it.
pub fn draw(c: &mut Canvas, problem: Problem, installing: bool) {
    let p = background(c, HEADER, size::PANEL_WIDTH, HEIGHT, Tone::Cool);
    let sensors = if problem == Problem::NoFanDriver { "Motherboard fans" } else { "CPU and fan sensors" };
    c.text(size::MARGIN, HEADER + 30.0, sensors, text::BODY, p.ink);
    c.text(size::MARGIN, HEADER + 48.0, "need this free driver", text::BODY, p.ink);
    let (name, body, ink) = if installing { ("Installing", p.track, p.muted) } else { ("Install", p.ink, p.fill) };
    c.round_rect(BUTTON_LEFT, BUTTON_TOP, BUTTON_WIDTH, BUTTON_HEIGHT, 8.0, body);
    let indent = (BUTTON_WIDTH - Canvas::text_width(name, text::BODY)) / 2.0;
    c.text(BUTTON_LEFT + indent, BUTTON_TOP + BUTTON_HEIGHT / 2.0 + 5.0, name, text::BODY, ink);
}

pub fn button_at(x: f32, y: f32) -> Option<Button> {
    let inside =
        (BUTTON_LEFT..BUTTON_LEFT + BUTTON_WIDTH).contains(&x) && (BUTTON_TOP..BUTTON_TOP + BUTTON_HEIGHT).contains(&y);
    inside.then_some(Button::InstallDriver)
}
