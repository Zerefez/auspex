use super::placement::Placement;
use crate::design_system::Side;
use std::ptr::null_mut;
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

/// The picture Windows shows for the widget, with see-through parts.
pub struct Surface {
    context: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut u8,
    size: (i32, i32),
}

impl Surface {
    pub fn new(width: i32, height: i32) -> Option<Self> {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // rows from top to bottom
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut pixels = null_mut();
        unsafe {
            let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            if bitmap.is_null() {
                return None;
            }
            let context = CreateCompatibleDC(null_mut());
            let before = SelectObject(context, bitmap);
            Some(Surface { context, bitmap, before, pixels: pixels.cast(), size: (width, height) })
        }
    }

    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    /// Copies a picture of the same size and says whether anything changed.
    ///
    /// The mouse falls through parts that are fully clear. With `solid_to_mouse` they
    /// become one step from clear, so the thin strip is easy to hit.
    pub fn draw(&mut self, picture: &Pixmap, solid_to_mouse: bool) -> bool {
        let length = (self.size.0 * self.size.1 * 4) as usize;
        // SAFETY: the bitmap has this many bytes and lives as long as `self`.
        let target = unsafe { std::slice::from_raw_parts_mut(self.pixels, length) };
        let lowest_alpha = u8::from(solid_to_mouse);
        let mut changed = false;
        for (to, from) in target.as_chunks_mut::<4>().0.iter_mut().zip(picture.data().as_chunks::<4>().0) {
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
        if self.size != whole.size {
            return;
        }
        let (width, height) = (self.size.0 as usize, self.size.1 as usize);
        let (flare, visible) = (flare as usize, (visible as usize).min(width));
        let length = width * height * 4;
        // SAFETY: both bitmaps have this many bytes, and they are not the same one.
        let (to, from) = unsafe {
            (std::slice::from_raw_parts_mut(self.pixels, length), std::slice::from_raw_parts(whole.pixels, length))
        };
        let rows = to.chunks_exact_mut(width * 4).zip(from.chunks_exact(width * 4)).enumerate();
        for (y, (to, from)) in rows {
            let is_curve = y < flare || y >= height - flare;
            // On the right edge the body comes in with its left side first.
            let start = if is_curve == (side == Side::Right) { width - visible } else { 0 };
            to[..visible * 4].copy_from_slice(&from[start * 4..(start + visible) * 4]);
        }
    }

    pub fn show(&self, window: HWND, at: Placement, visible_width: i32) {
        let position = POINT { x: at.x, y: at.y };
        let size = SIZE { cx: visible_width, cy: self.size.1 };
        let source = POINT { x: at.picture_x, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(window, null_mut(), &position, &size, self.context, &source, 0, &blend, ULW_ALPHA)
        };
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.context, self.before);
            DeleteDC(self.context);
            DeleteObject(self.bitmap);
        }
    }
}
