//! The app's icon: a black hole with its disc of light, in chrome on black.

use super::icons::polyline;
use super::tokens::{Color, Theme, CHROME};
use super::Canvas;
use tiny_skia::{Path, PathBuilder};

type Point = (f32, f32);

const GRID: f32 = 48.0;
const CENTER: f32 = GRID / 2.0;
const CORNER: f32 = 10.5;
/// Up to this many screen pixels, the fine parts would only blur.
const SMALL_SIZE: u32 = 24;
const WHITE: Color = CHROME[0].1;

struct Drawing {
    /// The left half of the light bent over the hole, from its tip to the top: a
    /// start, then two handles and an end for each curve.
    light: [Point; 7],
    /// How far down the hole's middle is, and its radius.
    hole: (f32, f32),
    below: Below,
    /// How far down the disc's middle is, then its width and height to one side.
    disc: (f32, f32, f32),
    /// The same for the dark gap around the disc.
    gap: Option<(f32, f32, f32)>,
    metal: &'static [(f32, Color)],
}

/// The part of the ring that shows under the disc.
struct Below {
    middle: f32,
    outer: f32,
    inner: f32,
    /// Where it starts, in degrees below the horizontal.
    from: f32,
}

const LARGE: Drawing = Drawing {
    light: [(1.4, 27.2), (7.6, 26.5), (8.8, 22.9), (10.0, 19.6), (12.2, 13.2), (17.4, 8.6), (CENTER, 8.6)],
    hole: (23.1, 10.1),
    below: Below { middle: 26.34, outer: 13.8, inner: 10.2, from: 22.3 },
    disc: (27.4, 22.6, 1.9),
    gap: Some((27.6, 22.9, 3.2)),
    metal: &CHROME,
};

const SMALL: Drawing = Drawing {
    light: [(1.0, 27.6), (7.4, 26.6), (8.4, 22.6), (9.6, 19.0), (11.8, 12.4), (17.2, 8.0), (CENTER, 8.0)],
    hole: (21.25, 9.2),
    below: Below { middle: 25.77, outer: 14.2, inner: 9.8, from: 25.8 },
    disc: (27.6, 23.0, 3.9),
    gap: None,
    metal: &[(0.0, WHITE), (1.0, CHROME[1].1)],
};

/// `size` is the width and height in screen pixels.
pub fn mark(size: u32) -> Canvas {
    let drawing = if size <= SMALL_SIZE { &SMALL } else { &LARGE };
    let mut c = Canvas::new(GRID, GRID, size as f32 / GRID, Theme::Dark);
    let black = c.colors().surface;
    c.round_rect(0.0, 0.0, GRID, GRID, CORNER, black);
    // Each part hides what the one before must not show.
    metal(&mut c, drawing, below(&drawing.below));
    metal(&mut c, drawing, light(&drawing.light));
    c.dot(CENTER, drawing.hole.0, drawing.hole.1, black);
    for (place, color) in drawing.gap.map(|gap| (gap, black)).into_iter().chain([(drawing.disc, WHITE)]) {
        if let Some(path) = disc(place) {
            c.fill(&path, color, 1.0);
        }
    }
    c
}

/// All metal parts share one reflection, so they look like a single piece.
fn metal(c: &mut Canvas, drawing: &Drawing, part: Option<Path>) {
    const MARGIN: f32 = 8.0;
    if let Some(path) = part {
        c.fill_down(&path, MARGIN, GRID - MARGIN, drawing.metal);
    }
}

fn light(left: &[Point; 7]) -> Option<Path> {
    let right = left.map(|(x, y)| (GRID - x, y));
    let mut path = PathBuilder::new();
    path.move_to(left[0].0, left[0].1);
    curve(&mut path, left[1], left[2], left[3]);
    curve(&mut path, left[4], left[5], left[6]);
    curve(&mut path, right[5], right[4], right[3]);
    curve(&mut path, right[2], right[1], right[0]);
    path.close();
    path.finish()
}

/// Seen from the side, so it is thin and ends in two points.
fn disc((middle, width, height): (f32, f32, f32)) -> Option<Path> {
    const FULLNESS: f32 = 0.45;
    let (left, right, bend) = (CENTER - width, CENTER + width, width * FULLNESS);
    let mut path = PathBuilder::new();
    path.move_to(left, middle);
    for (side, end) in [(-1.0, right), (1.0, left)] {
        // The way there runs left to right over the top, the way back underneath.
        let (first, second) = (CENTER + side * bend, CENTER - side * bend);
        let y = middle + side * height;
        curve(&mut path, (first, y), (second, y), (end, middle));
    }
    path.close();
    path.finish()
}

fn curve(path: &mut PathBuilder, first: Point, second: Point, end: Point) {
    path.cubic_to(first.0, first.1, second.0, second.1, end.0, end.1);
}

fn below(b: &Below) -> Option<Path> {
    const STEPS: u8 = 90;
    const HALF_TURN: f32 = 180.0;
    let turn = HALF_TURN - 2.0 * b.from;
    let along = |radius: f32, i: u8| {
        let (sin, cos) = (b.from + turn * f32::from(i) / f32::from(STEPS)).to_radians().sin_cos();
        (CENTER + radius * cos, b.middle + radius * sin)
    };
    let outside = (0..=STEPS).map(|i| along(b.outer, i));
    let inside = (0..=STEPS).rev().map(|i| along(b.inner, i));
    polyline(&outside.chain(inside).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [u32; 6] = [16, 20, 24, 32, 48, 256];

    #[test]
    fn no_colour_at_the_exact_size() {
        /// Chrome is slightly cool, but never enough to look blue.
        const TINT: u8 = 8;
        for size in SIZES {
            let pixels = mark(size).into_pixels();
            assert_eq!((pixels.width(), pixels.height()), (size, size));
            assert!(pixels.pixels().iter().all(|p| p.red().abs_diff(p.blue()) <= TINT));
        }
    }

    #[test]
    fn a_dark_hole_between_light_at_every_size() {
        for size in SIZES {
            let pixels = mark(size).into_pixels();
            let middle = |y: f32| {
                let row = (y / GRID * size as f32) as u32;
                pixels.pixel(size / 2, row).expect("inside the picture").red()
            };
            let (top, hole, disc) = (middle(10.5), middle(20.0), middle(27.4));
            assert!(top > 150 && disc > 150 && hole < 30, "{size}: {top} {hole} {disc}");
        }
    }

    #[test]
    fn both_sides_are_the_same() {
        /// An edge is measured in 16 steps, and rounding can move it by one.
        const ROUNDING: u8 = 16;
        for size in SIZES {
            let pixels = mark(size).into_pixels();
            for (x, y) in (0..size / 2).flat_map(|x| (0..size).map(move |y| (x, y))) {
                let [left, right] = [x, size - 1 - x].map(|x| pixels.pixel(x, y).expect("inside the picture").red());
                assert!(left.abs_diff(right) <= ROUNDING, "{size}: {x} {y}, {left} {right}");
            }
        }
    }
}
