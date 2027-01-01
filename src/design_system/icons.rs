//! Line icons on a 24 by 24 grid.

use super::tokens::Color;
use super::Canvas;
use tiny_skia::{Path, PathBuilder, Transform};

const STROKE: f32 = 2.0;
const DRAWN_SIZE: f32 = 18.0;
const GRID: f32 = 24.0;

type Line = &'static [(f32, f32)];

const PIN: &[Line] = &[
    &[
        (9.0, 4.0),
        (15.0, 4.0),
        (14.0, 10.0),
        (17.0, 13.0),
        (17.0, 15.0),
        (7.0, 15.0),
        (7.0, 13.0),
        (10.0, 10.0),
        (9.0, 4.0),
    ],
    &[(12.0, 15.0), (12.0, 21.0)],
];
const HIDE: &[Line] =
    &[&[(4.0, 12.0), (15.0, 12.0)], &[(11.0, 7.0), (16.0, 12.0), (11.0, 17.0)], &[(20.0, 5.0), (20.0, 19.0)]];

const SLIDERS: &[Line] = &[
    &[(4.0, 8.0), (20.0, 8.0)],
    &[(15.0, 5.0), (15.0, 11.0)],
    &[(4.0, 16.0), (20.0, 16.0)],
    &[(9.0, 13.0), (9.0, 19.0)],
];
const BACK: &[Line] = &[&[(14.0, 6.0), (8.0, 12.0), (14.0, 18.0)]];
const NEXT: &[Line] = &[&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)]];
const TICK: &[Line] = &[&[(5.0, 12.5), (10.0, 17.5), (19.0, 7.5)]];
const UP: &[Line] = &[&[(6.0, 15.0), (12.0, 9.0), (18.0, 15.0)]];
const DOWN: &[Line] = &[&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]];

/// Centred on (`x`, `y`).
pub fn pin(c: &mut Canvas, x: f32, y: f32, color: Color) {
    draw(c, PIN, x, y, 1.0, color);
}

/// An arrow into the screen edge; `direction` is 1.0 for right and -1.0 for left.
pub fn hide(c: &mut Canvas, x: f32, y: f32, direction: f32, color: Color) {
    draw(c, HIDE, x, y, direction, color);
}

pub fn sliders(c: &mut Canvas, x: f32, y: f32, color: Color) {
    draw(c, SLIDERS, x, y, 1.0, color);
}

pub fn back(c: &mut Canvas, x: f32, y: f32, color: Color) {
    draw(c, BACK, x, y, 1.0, color);
}

/// This is switched on.
pub fn tick(c: &mut Canvas, x: f32, y: f32, color: Color) {
    draw(c, TICK, x, y, 1.0, color);
}

/// Something opens when this is pressed.
pub fn next(c: &mut Canvas, x: f32, y: f32, color: Color) {
    draw(c, NEXT, x, y, 1.0, color);
}

pub fn up(c: &mut Canvas, x: f32, y: f32, color: Color) {
    draw(c, UP, x, y, 1.0, color);
}

pub fn down(c: &mut Canvas, x: f32, y: f32, color: Color) {
    draw(c, DOWN, x, y, 1.0, color);
}

fn draw(c: &mut Canvas, icon: &[Line], x: f32, y: f32, direction: f32, color: Color) {
    let scale = DRAWN_SIZE / GRID;
    let placed =
        Transform::from_translate(-GRID / 2.0, -GRID / 2.0).post_scale(scale * direction, scale).post_translate(x, y);
    for path in icon.iter().filter_map(|line| polyline(line)) {
        c.stroke_with(&path, STROKE, color, placed);
    }
}

pub fn polyline(points: &[(f32, f32)]) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    let mut path = PathBuilder::new();
    path.move_to(first.0, first.1);
    rest.iter().for_each(|p| path.line_to(p.0, p.1));
    path.finish()
}
