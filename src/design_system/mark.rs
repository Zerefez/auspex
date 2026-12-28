//! The app's icon: a scanner's sweep inside a ring, in chrome on black.

use super::icons::polyline;
use super::tokens::{Theme, CHROME};
use super::Canvas;

const GRID: f32 = 48.0;
const CENTER: f32 = GRID / 2.0;
const CORNER: f32 = 10.5;
const STRAIGHT_UP: f32 = -90.0;
const OUTER: f32 = 18.0;
const INNER: f32 = 13.75;
const SWEEP: f32 = 60.0;

/// `size` is the width and height in screen pixels.
pub fn mark(size: u32) -> Canvas {
    let mut c = Canvas::new(GRID, GRID, size as f32 / GRID, Theme::Dark);
    let black = c.colors().surface;
    c.round_rect(0.0, 0.0, GRID, GRID, CORNER, black);
    chrome(&mut c, &arc(OUTER, 0.0, 360.0));
    c.dot(CENTER, CENTER, INNER, black);
    // Ends inside the ring, so no seam shows between them.
    let mut sweep = arc((OUTER + INNER) / 2.0, STRAIGHT_UP, SWEEP);
    sweep.push((CENTER, CENTER));
    chrome(&mut c, &sweep);
    c
}

fn arc(radius: f32, from: f32, turn: f32) -> Vec<(f32, f32)> {
    const STEPS: u8 = 180;
    (0..=STEPS).map(|i| at(radius, from + turn * f32::from(i) / f32::from(STEPS))).collect()
}

/// A point `radius` from the middle. Degrees run clockwise from the right.
fn at(radius: f32, degrees: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (CENTER + radius * cos, CENTER + radius * sin)
}

/// Both parts share one reflection, so they look like a single piece of metal.
fn chrome(c: &mut Canvas, points: &[(f32, f32)]) {
    const MARGIN: f32 = 5.0;
    if let Some(path) = polyline(points) {
        c.fill_down(&path, MARGIN, GRID - MARGIN, &CHROME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_colour_at_the_exact_size() {
        /// Chrome is slightly cool, but never enough to look blue.
        const TINT: u8 = 8;
        for size in [16, 20, 24, 32, 256] {
            let pixels = mark(size).into_pixels();
            assert_eq!((pixels.width(), pixels.height()), (size, size));
            assert!(pixels.pixels().iter().all(|p| p.red().abs_diff(p.blue()) <= TINT));
        }
    }
}
