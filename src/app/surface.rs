use crate::design_system::tokens::size;
use crate::design_system::Side;
use crate::platform::Bitmap;
use tiny_skia::Pixmap;

/// How far the curves of a panel reach, in screen pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct Curves {
    /// Of the round corners towards the desktop.
    pub radius: usize,
    /// Of the curves into the screen edge, above and below the body.
    pub flare: usize,
}

impl Curves {
    pub fn of_panel(scale: f32) -> Self {
        let whole = |length: f32| (length * scale).ceil() as usize;
        Curves { radius: whole(size::RADIUS), flare: whole(size::FLARE) }
    }
}

/// The picture on the screen for the widget, with see-through parts.
pub struct Surface(Bitmap);

impl Surface {
    pub fn new(width: i32, height: i32) -> Option<Self> {
        Bitmap::new(width, height).map(Surface)
    }

    pub fn size(&self) -> (i32, i32) {
        self.0.size()
    }

    pub fn bitmap(&self) -> &Bitmap {
        &self.0
    }

    /// Copies a picture of the same size and says whether anything changed.
    ///
    /// The mouse falls through parts that are fully clear. With `solid_to_mouse` they
    /// become one step from clear, so the thin strip is easy to hit.
    pub fn draw(&mut self, picture: &Pixmap, solid_to_mouse: bool) -> bool {
        let lowest_alpha = u32::from(solid_to_mouse) << 24;
        let mut changed = 0;
        let target = self.0.pixels_mut().as_chunks_mut::<4>().0;
        // In whole numbers and without branches, so that the processor does several at once.
        for (to, from) in target.iter_mut().zip(picture.data().as_chunks::<4>().0) {
            let from = u32::from_le_bytes(*from);
            let swapped = from & 0xFF00_FF00 | (from & 0xFF) << 16 | from >> 16 & 0xFF;
            let pixel = if from >> 24 == 0 { swapped | lowest_alpha } else { swapped };
            changed |= u32::from_le_bytes(*to) ^ pixel;
            *to = pixel.to_le_bytes();
        }
        changed != 0
    }

    /// Fills this with one moment of `whole` sliding out of the screen edge, `visible` pixels
    /// wide. The curves into the edge stay there while the body moves. Where the body is so
    /// narrow that its round corners reach them, they move with it, or the two would come apart.
    pub fn fill_with_slide(&mut self, whole: &Surface, side: Side, curves: Curves, visible: i32) {
        if self.size() != whole.size() {
            return;
        }
        let (width, height) = (self.size().0 as usize, self.size().1 as usize);
        let visible = (visible as usize).min(width);
        let flare = curves.flare.min(width);
        let tucked = (curves.radius + flare).saturating_sub(visible).min(flare);
        let (body, curve, edge) = match side {
            Side::Right => (0, width - flare, visible.saturating_sub(flare - tucked)),
            Side::Left => (width - visible, tucked, 0),
        };
        let (to, from) = (self.0.pixels_mut(), whole.0.pixels());
        let rows = to.chunks_exact_mut(width * 4).zip(from.chunks_exact(width * 4)).enumerate();
        for (y, (to, from)) in rows {
            to[..visible * 4].copy_from_slice(&from[body * 4..(body + visible) * 4]);
            // One row further than the curves, as the line around the body ends where they begin.
            if y <= flare || y + flare + 1 >= height {
                let length = (flare - tucked).min(visible);
                to[edge * 4..(edge + length) * 4].copy_from_slice(&from[curve * 4..(curve + length) * 4]);
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::design_system::{Canvas, Theme};
    use tiny_skia::IntSize;

    fn panel(width: f32, side: Side, scale: f32) -> Surface {
        let mut c = Canvas::new(width, 150.0, scale, Theme::Dark);
        let color = c.colors().surface;
        c.rect(0.0, 0.0, width, 150.0, color);
        let picture = c.into_panel(side);
        let mut surface = Surface::new(picture.width() as i32, picture.height() as i32).unwrap();
        surface.draw(&picture, false);
        surface
    }

    fn slid(whole: &Surface, side: Side, scale: f32, visible: i32) -> Surface {
        let mut frame = Surface::new(whole.size().0, whole.size().1).unwrap();
        frame.fill_with_slide(whole, side, Curves::of_panel(scale), visible);
        frame
    }

    /// The alpha of one column from top to bottom.
    fn column(surface: &Surface, x: i32) -> Vec<u8> {
        let (width, height) = surface.size();
        (0..height).map(|y| surface.0.pixels()[((y * width + x) * 4 + 3) as usize]).collect()
    }

    #[test]
    fn a_picture_arrives_in_the_order_of_windows() {
        // Solid, half clear, one step from clear, and fully clear.
        let data = vec![10, 20, 30, 255, 1, 2, 3, 128, 1, 0, 1, 1, 0, 0, 0, 0];
        let picture = Pixmap::from_vec(data, IntSize::from_wh(4, 1).unwrap()).unwrap();
        let mut surface = Surface::new(4, 1).unwrap();
        for (solid_to_mouse, lowest) in [(false, 0), (true, 1)] {
            assert!(surface.draw(&picture, solid_to_mouse));
            assert_eq!(surface.0.pixels(), [30, 20, 10, 255, 3, 2, 1, 128, 1, 0, 1, 1, 0, 0, 0, lowest]);
            assert!(!surface.draw(&picture, solid_to_mouse), "nothing changed");
        }
    }

    #[test]
    fn a_sliding_panel_stays_in_one_piece() {
        for scale in [0.7, 0.8, 1.0, 1.2, 1.35, 1.8] {
            for side in Side::ALL {
                let whole = panel(size::RAIL_WIDTH, side, scale);
                for visible in 1..=whole.size().0 {
                    let frame = slid(&whole, side, scale, visible);
                    for x in 0..visible {
                        let solid: Vec<bool> = column(&frame, x).iter().map(|alpha| *alpha > 128).collect();
                        let pieces = solid.chunk_by(|a, b| a == b).filter(|piece| piece[0]).count();
                        assert!(pieces <= 1, "{side:?} at {scale}: {pieces} pieces at {x} of {visible}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_slide_ends_with_what_stays() {
        for scale in [0.8, 1.0, 1.35] {
            for side in Side::ALL {
                let whole = panel(size::RAIL_WIDTH, side, scale);
                let width = whole.size().0;
                assert!(slid(&whole, side, scale, width).0.pixels() == whole.0.pixels());
                let strip = (size::STRIP_WIDTH * scale).round() as i32;
                let first = if side == Side::Right { 0 } else { width - strip };
                let frame = slid(&whole, side, scale, strip);
                for x in 0..strip {
                    assert_eq!(column(&frame, x), column(&whole, first + x), "{side:?} at {scale}: column {x}");
                }
            }
        }
    }
}
