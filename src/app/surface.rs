use crate::design_system::Side;
use crate::platform::Bitmap;
use tiny_skia::Pixmap;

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
    /// wide. The body moves, while the first and last `flare` rows, which hold the curves
    /// into the edge, stay where they are.
    pub fn fill_with_slide(&mut self, whole: &Surface, side: Side, flare: i32, visible: i32) {
        if self.size() != whole.size() {
            return;
        }
        let (width, height) = (self.size().0 as usize, self.size().1 as usize);
        let (flare, visible) = (flare as usize, (visible as usize).min(width));
        let (to, from) = (self.0.pixels_mut(), whole.0.pixels());
        let rows = to.chunks_exact_mut(width * 4).zip(from.chunks_exact(width * 4)).enumerate();
        for (y, (to, from)) in rows {
            let is_curve = y < flare || y >= height - flare;
            // On the right edge the body comes in with its left side first.
            let start = if is_curve == (side == Side::Right) { width - visible } else { 0 };
            to[..visible * 4].copy_from_slice(&from[start * 4..(start + visible) * 4]);
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use tiny_skia::IntSize;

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
}
