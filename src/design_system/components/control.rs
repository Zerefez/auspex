use crate::design_system::tokens::{size, text};
use crate::design_system::Canvas;

/// A sliding on/off switch that ends at `right`. A locked one can't be changed now.
pub fn switch(c: &mut Canvas, right: f32, middle: f32, on: bool, locked: bool) {
    const WIDTH: f32 = 36.0;
    const HEIGHT: f32 = 20.0;
    const INSET: f32 = 3.0;
    let colors = c.colors();
    let radius = HEIGHT / 2.0;
    let left = right - WIDTH;
    let (body, knob) = match (on, locked) {
        (true, false) => (colors.ink, colors.surface),
        (true, true) => (colors.second, colors.surface),
        (false, _) => (colors.track, colors.muted),
    };
    c.round_rect(left, middle - radius, WIDTH, HEIGHT, radius, body);
    c.dot(if on { right - radius } else { left + radius }, middle, radius - INSET, knob);
}

/// Side by side choices, of which one is picked.
pub fn segments(c: &mut Canvas, left: f32, middle: f32, names: &[&str], picked: usize) {
    const INSET: f32 = 2.0;
    const RADIUS: f32 = 8.0;
    let colors = c.colors();
    let top = middle - size::SEGMENT_HEIGHT / 2.0;
    c.round_rect(left, top, names.len() as f32 * size::SEGMENT_WIDTH, size::SEGMENT_HEIGHT, RADIUS, colors.track);
    for (i, name) in names.iter().enumerate() {
        let x = left + i as f32 * size::SEGMENT_WIDTH;
        if i == picked {
            let (w, h) = (size::SEGMENT_WIDTH - 2.0 * INSET, size::SEGMENT_HEIGHT - 2.0 * INSET);
            c.round_rect(x + INSET, top + INSET, w, h, RADIUS - INSET, colors.ink);
        }
        let ink = if i == picked { colors.surface } else { colors.muted };
        let indent = (size::SEGMENT_WIDTH - Canvas::text_width(name, text::CAPTION)) / 2.0;
        c.text(x + indent, middle + 4.6, name, text::CAPTION, ink);
    }
}

const PUSH_WIDTH: f32 = 84.0;
const PUSH_HEIGHT: f32 = 32.0;

/// How much a push button stands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    /// What the user most likely wants now.
    Main,
    Quiet,
    /// Can't be used now.
    Busy,
}

/// A push button that ends at `right`.
pub fn push_button(c: &mut Canvas, right: f32, middle: f32, name: &str, push: Push) {
    const RADIUS: f32 = 8.0;
    let colors = c.colors();
    let (body, ink) = match push {
        Push::Main => (colors.ink, colors.surface),
        Push::Quiet => (colors.track, colors.ink),
        Push::Busy => (colors.track, colors.muted),
    };
    let left = right - PUSH_WIDTH;
    c.round_rect(left, middle - PUSH_HEIGHT / 2.0, PUSH_WIDTH, PUSH_HEIGHT, RADIUS, body);
    let indent = (PUSH_WIDTH - Canvas::text_width(name, text::BODY)) / 2.0;
    c.text(left + indent, middle + 5.0, name, text::BODY, ink);
}

/// Whether a point is on the push button drawn at the same place.
pub fn on_push_button(right: f32, middle: f32, x: f32, y: f32) -> bool {
    (right - PUSH_WIDTH..right).contains(&x) && (y - middle).abs() < PUSH_HEIGHT / 2.0
}
