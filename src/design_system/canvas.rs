use super::fonts;
use super::tokens::{size, Color, Colors, TextStyle, Theme};
use tiny_skia::{
    FillRule, GradientStop, IntSize, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, Point,
    Rect, SpreadMode, Stroke, Transform,
};

/// For each pixel.
const BYTES: usize = 4;

/// Which screen edge the widget sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const ALL: [Side; 2] = [Side::Left, Side::Right];

    pub fn name(self) -> &'static str {
        match self {
            Side::Left => "Left",
            Side::Right => "Right",
        }
    }
}

/// A picture with basic shapes. Positions are in design pixels; `scale` turns
/// them into screen pixels (1.0 at 100 % display scaling).
pub struct Canvas {
    pixels: Pixmap,
    scale: f32,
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
        let size = IntSize::from_wh(whole(width), whole(height)).expect("the size is never zero");
        // With room for the curves of a panel, which then needs no second picture.
        let bytes = |height: u32| (size.width() * height) as usize * BYTES;
        let mut data = vec![0; bytes(whole(height + 2.0 * size::FLARE))];
        data.truncate(bytes(size.height()));
        let pixels = Pixmap::from_vec(data, size).expect("the data has that size");
        Canvas { pixels, scale, height, colors: theme.colors() }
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

    /// The nearest place on a whole pixel. Things that repeat look the same from there.
    pub fn snap(&self, place: f32) -> f32 {
        (place * self.scale).round() / self.scale
    }

    /// Snapped to whole pixels, so edges stay sharp at any scaling. A thin line keeps at
    /// least one pixel, or it would be missing at some places when things are small.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        let snap = |v: f32| (v * self.scale).round();
        let end = |from: f32, length: f32| match snap(from + length) {
            end if length > 0.0 => end.max(snap(from) + 1.0),
            end => end,
        };
        if let Some(rect) = Rect::from_ltrb(snap(x), snap(y), end(x, w), end(y, h)) {
            self.pixels.fill_rect(rect, &paint(c, 1.0), Transform::identity(), None);
        }
    }

    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Color) {
        if let Some(path) = round_path(x, y, w, h, radius) {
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
        let scale = self.scale;
        let baseline = (y * scale).round() as i32;
        let draw = |x, y, cover| self.blend(x, y, c, cover);
        let end = fonts::layout(text, style, scale, x * scale, baseline, draw);
        end / scale
    }

    /// Frees the memory that makes the next text cheaper.
    pub fn forget_letters() {
        fonts::forget_stamps();
    }

    pub fn text_right(&mut self, right: f32, y: f32, text: &str, style: TextStyle, c: Color) {
        self.text(right - Self::text_width(text, style), y, text, style, c);
    }

    pub fn text_width(text: &str, style: TextStyle) -> f32 {
        fonts::width(text, style)
    }

    /// Text from outside Zervitor can have letters that the built-in fonts lack.
    pub fn can_draw(text: &str) -> bool {
        fonts::has_all(text)
    }

    /// As much of a text as fits, with dots where something is cut off.
    pub fn text_within(text: &str, style: TextStyle, width: f32) -> String {
        const CUT: &str = "...";
        if Self::text_width(text, style) <= width {
            return text.into();
        }
        let mut left = width - Self::text_width(CUT, style);
        let fits = |letter: &char| {
            left -= Self::text_width(letter.encode_utf8(&mut [0; 4]), style);
            left >= 0.0
        };
        let start: String = text.chars().take_while(fits).collect();
        start.trim_end().to_string() + CUT
    }

    fn blend(&mut self, x: i32, y: i32, c: Color, cover: f32) {
        let (w, h) = (self.pixels.width() as i32, self.pixels.height() as i32);
        if cover <= 0.0 || !(0..w).contains(&x) || !(0..h).contains(&y) {
            return;
        }
        let cover = cover.clamp(0.0, 1.0);
        let at = (y * w + x) as usize * BYTES;
        for (under, over) in self.pixels.data_mut()[at..at + BYTES].iter_mut().zip([c.0, c.1, c.2, 255]) {
            // Rounds to the nearest. `round` is a call into a library for most processors.
            *under = (f32::from(over) * cover + f32::from(*under) * (1.0 - cover) + 0.5) as u8;
        }
    }

    /// A notch in the size for panels.
    pub fn into_panel(self, side: Side) -> Pixmap {
        self.into_notch(side, size::RADIUS, size::FLARE)
    }

    /// Lets the picture grow out of the screen edge like a notch: round corners towards the
    /// desktop, and curves above and below that run into the edge. They make the picture
    /// `flare` taller at either end. A hairline keeps the shape visible on a dark wallpaper.
    pub fn into_notch(self, side: Side, radius: f32, flare: f32) -> Pixmap {
        let to_screen = self.to_screen();
        let Canvas { pixels, scale, height: design_height, colors } = self;
        let (width, body) = (pixels.width(), pixels.height());
        let whole = ((design_height + 2.0 * flare) * scale).round() as u32;
        let above = whole.saturating_sub(body) / 2;
        let height = whole.max(body);
        let line = (size::HAIRLINE * scale).ceil() as u32;

        let row = |y: u32| (y * width) as usize * BYTES;
        let mut data = pixels.take();
        data.resize(row(height), 0);
        data.copy_within(..row(body), row(above));
        // The curves continue the first and the last block, without the line above the first.
        let (first, last) = (above + line.min(body - 1), above + body - 1);
        for (from, to) in [(first, 0..first), (last, last + 1..height)] {
            to.for_each(|y| data.copy_within(row(from)..row(from + 1), row(y)));
        }
        let size = IntSize::from_wh(width, height).expect("the size is never zero");
        let mut panel = Pixmap::from_vec(data, size).expect("the data has that size");

        let edges = |inset: f32| {
            let design = |pixels: u32| pixels as f32 / scale;
            notch(side, design(width), [design(above), design(above + body), design(height)], radius, inset)
        };
        if let (Some(mut mask), Some(shape)) = (Mask::new(width, height), edges(0.0)) {
            mask.fill_path(&shape, FillRule::Winding, true, to_screen);
            cut_out(&mut panel, &mask);
        }
        let half = 0.5 / scale;
        if let Some(outline) = edges(half) {
            let stroke = Stroke { width: 2.0 * half, ..Default::default() };
            panel.stroke_path(&outline, &paint(colors.ink, 0.14), &stroke, to_screen, None);
        }
        panel
    }
}

/// Like `Pixmap::apply_mask`, but without any work on what is not cut off, which is nearly
/// all of a panel.
fn cut_out(picture: &mut Pixmap, mask: &Mask) {
    let (pixels, _) = picture.data_mut().as_chunks_mut::<4>();
    const SOME: usize = 16;
    for (pixels, covers) in pixels.chunks_mut(SOME).zip(mask.data().chunks(SOME)) {
        if covers == [u8::MAX; SOME] {
            continue;
        }
        for (pixel, &cover) in pixels.iter_mut().zip(covers).filter(|(_, cover)| **cover < u8::MAX) {
            for part in pixel {
                *part = ((u16::from(*part) * u16::from(cover) + 255) >> 8) as u8;
            }
        }
    }
}

/// Distance from a corner to a curve's control point, as a part of the radius, for a
/// circular arc.
const K: f32 = 0.447_715;

/// The edge of a notch, from the screen edge around and back, `inset` further inside. The
/// body lies between `top` and `bottom`, and the curves reach from 0 to `end`.
fn notch(side: Side, width: f32, [top, bottom, end]: [f32; 3], radius: f32, inset: f32) -> Option<Path> {
    let x = |x: f32| if side == Side::Right { x } else { width - x };
    let (left, right, r) = (inset, width + inset, radius - inset);
    let (above, below) = (top + inset, end - bottom + inset);
    let (top, bottom) = (top + inset, bottom - inset);
    let mut p = PathBuilder::new();
    p.move_to(x(right), 0.0);
    p.cubic_to(x(right), above * (1.0 - K), x(right - above * K), top, x(right - above), top);
    p.line_to(x(left + r), top);
    p.cubic_to(x(left + r * K), top, x(left), top + r * K, x(left), top + r);
    p.line_to(x(left), bottom - r);
    p.cubic_to(x(left), bottom - r * K, x(left + r * K), bottom, x(left + r), bottom);
    p.line_to(x(right - below), bottom);
    p.cubic_to(x(right - below * K), bottom, x(right), end - below * (1.0 - K), x(right), end);
    p.finish()
}

fn round_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let (right, bottom) = (x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(right - r, y);
    p.cubic_to(right - r * K, y, right, y + r * K, right, y + r);
    p.line_to(right, bottom - r);
    p.cubic_to(right, bottom - r * K, right - r * K, bottom, right - r, bottom);
    p.line_to(x + r, bottom);
    p.cubic_to(x + r * K, bottom, x, bottom - r * K, x, bottom - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + r * K, x + r * K, y, x + r, y);
    p.close();
    p.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_to_fit() {
        use crate::design_system::tokens::text::BODY;
        assert_eq!(Canvas::text_within("Short", BODY, 200.0), "Short");
        let cut = Canvas::text_within("A name that goes on and on and on", BODY, 100.0);
        assert!(cut.starts_with("A name") && cut.ends_with("...") && !cut.ends_with(" ..."), "{cut}");
        assert!(Canvas::text_width(&cut, BODY) <= 100.0);
        assert!(Canvas::can_draw("Tool (x64) - 2nd") && !Canvas::can_draw("聊天") && !Canvas::can_draw("Tool®"));
    }

    #[test]
    fn remembered_letters_look_the_same() {
        use crate::design_system::tokens::text::BODY;
        let draw = |x: f32| {
            let mut c = Canvas::new(80.0, 30.0, 1.35, Theme::Dark);
            c.text(x, 20.0, "57.6 %", BODY, Color(0xFF, 0xFF, 0xFF));
            c.into_pixels()
        };
        Canvas::forget_letters();
        // One pixel further is the same place between two pixels, and a third of one is not.
        let places = [0.0, 1.0 / 1.35, 0.25];
        let first = places.map(draw);
        assert!(first == places.map(draw));
        Canvas::forget_letters();
        assert!(first == places.map(draw));
        assert!(first[0] != first[2]);
    }

    #[test]
    fn thin_lines_never_disappear() {
        for place in 0..20 {
            let mut c = Canvas::new(10.0, 30.0, 0.6, Theme::Dark);
            c.rect(0.0, place as f32, 10.0, 1.0, Color(0xFF, 0xFF, 0xFF));
            c.rect(0.0, 25.0, 0.0, 2.0, Color(0xFF, 0xFF, 0xFF));
            let drawn = c.into_pixels().pixels().iter().filter(|pixel| pixel.alpha() > 0).count();
            assert_eq!(drawn, 6, "a line at {place} is one pixel high, and one without a width is not there");
        }
    }

    #[test]
    fn a_panel_curves_out_of_the_screen_edge() {
        for (side, edge, desktop) in [(Side::Right, 99, 0), (Side::Left, 0, 99)] {
            let mut c = Canvas::new(100.0, 200.0, 1.0, Theme::Dark);
            c.rect(0.0, 0.0, 100.0, 200.0, Color(0, 0, 0));
            let panel = c.into_panel(side);
            let flare = size::FLARE as u32;
            assert_eq!(panel.height(), 200 + 2 * flare);
            let solid = |x, y| panel.pixel(x, y).is_some_and(|pixel| pixel.alpha() > 200);
            for from_end in [flare / 2, flare - 2] {
                for y in [from_end, panel.height() - 1 - from_end] {
                    assert!(solid(edge, y), "{side:?}: the curve is there at the edge, at {y}");
                    assert!(!solid(50, y), "{side:?}: and only there, at {y}");
                }
            }
            assert!(!solid(desktop, flare + 1), "{side:?}: the other corners are round");
            assert!(solid(desktop, 100 + flare));
        }
    }
}
