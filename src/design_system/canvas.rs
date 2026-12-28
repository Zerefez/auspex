use super::fonts;
use super::tokens::{size, Color, Colors, TextStyle, Theme};
use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, Point, Rect,
    SpreadMode, Stroke, Transform,
};

/// Which screen edge the widget sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A picture with basic shapes. Positions are in design pixels; `scale` turns
/// them into screen pixels (1.0 at 100 % display scaling).
pub struct Canvas {
    pixels: Pixmap,
    scale: f32,
    width: f32,
    height: f32,
    colors: &'static Colors,
}

fn paint(c: Color, alpha: f32) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    paint.set_color_rgba8(c.0, c.1, c.2, (alpha * 255.0).round() as u8);
    paint
}

impl Canvas {
    pub fn new(width: f32, height: f32, scale: f32, theme: Theme) -> Self {
        let whole = |v: f32| ((v * scale).round() as u32).max(1);
        let pixels = Pixmap::new(whole(width), whole(height)).expect("the size is never zero");
        Canvas { pixels, scale, width, height, colors: theme.colors() }
    }

    /// The colours to draw this picture with.
    pub fn colors(&self) -> &'static Colors {
        self.colors
    }

    pub fn into_pixels(self) -> Pixmap {
        self.pixels
    }

    fn to_screen(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    /// Snapped to whole pixels, so edges stay sharp at any scaling.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        let snap = |v: f32| (v * self.scale).round();
        if let Some(rect) = Rect::from_ltrb(snap(x), snap(y), snap(x + w), snap(y + h)) {
            self.pixels.fill_rect(rect, &paint(c, 1.0), Transform::identity(), None);
        }
    }

    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Color) {
        if let Some(path) = round_path(x, y, w, h, [radius; 4]) {
            self.fill(&path, c, 1.0);
        }
    }

    pub fn dot(&mut self, x: f32, y: f32, radius: f32, c: Color) {
        if let Some(path) = PathBuilder::from_circle(x, y, radius) {
            self.fill(&path, c, 1.0);
        }
    }

    pub fn fill(&mut self, path: &Path, c: Color, alpha: f32) {
        self.pixels.fill_path(path, &paint(c, alpha), FillRule::Winding, self.to_screen(), None);
    }

    /// Fills with colours running down from `top` to `bottom`, each at its share of the way.
    pub fn fill_down(&mut self, path: &Path, top: f32, bottom: f32, colors: &[(f32, Color)]) {
        let stop = |&(at, c): &(f32, Color)| GradientStop::new(at, tiny_skia::Color::from_rgba8(c.0, c.1, c.2, 255));
        let (from, to) = (Point::from_xy(0.0, top), Point::from_xy(0.0, bottom));
        let stops = colors.iter().map(stop).collect();
        if let Some(shader) = LinearGradient::new(from, to, stops, SpreadMode::Pad, Transform::identity()) {
            let paint = Paint { shader, anti_alias: true, ..Default::default() };
            self.pixels.fill_path(path, &paint, FillRule::Winding, self.to_screen(), None);
        }
    }

    pub fn stroke(&mut self, path: &Path, width: f32, c: Color) {
        self.stroke_with(path, width, c, Transform::identity());
    }

    pub fn stroke_with(&mut self, path: &Path, width: f32, c: Color, placed: Transform) {
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let transform = placed.post_concat(self.to_screen());
        self.pixels.stroke_path(path, &paint(c, 1.0), &stroke, transform, None);
    }

    /// Draws text on the baseline `y` and returns where it ends.
    pub fn text(&mut self, x: f32, y: f32, text: &str, style: TextStyle, c: Color) -> f32 {
        let baseline = (y * self.scale).round();
        let end = fonts::layout(text, style, self.scale, x * self.scale, baseline, |glyph| {
            let corner = glyph.px_bounds().min;
            glyph.draw(|gx, gy, cover| self.blend(corner.x as i32 + gx as i32, corner.y as i32 + gy as i32, c, cover));
        });
        end / self.scale
    }

    pub fn text_right(&mut self, right: f32, y: f32, text: &str, style: TextStyle, c: Color) {
        self.text(right - Self::text_width(text, style), y, text, style, c);
    }

    pub fn text_width(text: &str, style: TextStyle) -> f32 {
        fonts::width(text, style)
    }

    fn blend(&mut self, x: i32, y: i32, c: Color, cover: f32) {
        let (w, h) = (self.pixels.width() as i32, self.pixels.height() as i32);
        if !(0..w).contains(&x) || !(0..h).contains(&y) {
            return;
        }
        let cover = cover.clamp(0.0, 1.0);
        let at = (y * w + x) as usize * 4;
        for (under, over) in self.pixels.data_mut()[at..at + 4].iter_mut().zip([c.0, c.1, c.2, 255]) {
            *under = (f32::from(over) * cover + f32::from(*under) * (1.0 - cover)).round() as u8;
        }
    }

    /// Rounds the corners that face the desktop and adds a hairline, so the panel
    /// keeps an edge on a dark wallpaper.
    pub fn frame(&mut self, side: Side) {
        let r = size::RADIUS;
        let corners = if side == Side::Right { [r, 0.0, 0.0, r] } else { [0.0, r, r, 0.0] };
        self.clip(corners);
        self.outline(side, corners);
    }

    fn clip(&mut self, corners: [f32; 4]) {
        let mask = Mask::new(self.pixels.width(), self.pixels.height());
        let path = round_path(0.0, 0.0, self.width, self.height, corners);
        if let (Some(mut mask), Some(path)) = (mask, path) {
            mask.fill_path(&path, FillRule::Winding, true, self.to_screen());
            self.pixels.apply_mask(&mask);
        }
    }

    /// One screen pixel wide. The side on the screen edge is pushed out of view.
    fn outline(&mut self, side: Side, corners: [f32; 4]) {
        const OUTSIDE: f32 = 2.0;
        let half = 0.5 / self.scale;
        let left = if side == Side::Right { half } else { -OUTSIDE };
        let width = self.width + OUTSIDE - half;
        if let Some(path) = round_path(left, half, width, self.height - 2.0 * half, corners) {
            let stroke = Stroke { width: 2.0 * half, ..Default::default() };
            self.pixels.stroke_path(&path, &paint(self.colors.ink, 0.14), &stroke, self.to_screen(), None);
        }
    }
}

/// Corner radii go clockwise from the top left.
fn round_path(x: f32, y: f32, w: f32, h: f32, [tl, tr, br, bl]: [f32; 4]) -> Option<Path> {
    // Distance from the corner to the curve's control point, for a circular arc.
    const K: f32 = 0.447_715;
    let (right, bottom) = (x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + tl, y);
    p.line_to(right - tr, y);
    p.cubic_to(right - tr * K, y, right, y + tr * K, right, y + tr);
    p.line_to(right, bottom - br);
    p.cubic_to(right, bottom - br * K, right - br * K, bottom, right - br, bottom);
    p.line_to(x + bl, bottom);
    p.cubic_to(x + bl * K, bottom, x, bottom - bl * K, x, bottom - bl);
    p.line_to(x, y + tl);
    p.cubic_to(x, y + tl * K, x + tl * K, y, x + tl, y);
    p.close();
    p.finish()
}
