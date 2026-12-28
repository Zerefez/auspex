use crate::design_system::icons::polyline;
use crate::design_system::tokens::size;
use crate::design_system::{Canvas, Palette};

/// One temperature, and how many seconds ago it was read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub age: f32,
    pub celsius: f32,
}

const SPAN_SECONDS: f32 = 60.0;
const LOWEST: f32 = 30.0;
const HIGHEST: f32 = 100.0;
const HEIGHT: f32 = 40.0;
const DOT: f32 = 4.0;

/// The last minute as a line, oldest on the left.
pub fn graph(c: &mut Canvas, top: f32, samples: &[Sample], p: &Palette) {
    let points: Vec<_> = samples.iter().map(|s| place(*s, top)).collect();
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else { return };
    let floor = top + HEIGHT;
    let area = [points.as_slice(), &[(last.0, floor), (first.0, floor)]].concat();
    if let (Some(area), Some(line)) = (polyline(&area), polyline(&points)) {
        c.fill(&area, p.ink, 0.10);
        c.stroke(&line, 1.75, p.ink);
    }
    c.dot(last.0, last.1, DOT, p.mark);
}

fn place(s: Sample, top: f32) -> (f32, f32) {
    let across = 1.0 - (s.age / SPAN_SECONDS).clamp(0.0, 1.0);
    let up = (s.celsius.clamp(LOWEST, HIGHEST) - LOWEST) / (HIGHEST - LOWEST);
    (size::MARGIN + (size::CONTENT - DOT) * across, top + 38.0 - 36.0 * up)
}
