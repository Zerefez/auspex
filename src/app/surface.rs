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
        let lowest_alpha = u8::from(solid_to_mouse);
        let mut changed = false;
        let target = self.0.pixels_mut().as_chunks_mut::<4>().0;
        for (to, from) in target.iter_mut().zip(picture.data().as_chunks::<4>().0) {
            let pixel = [from[2], from[1], from[0], from[3].max(lowest_alpha)];
            changed |= *to != pixel;
            *to = pixel;
        }
        changed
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
