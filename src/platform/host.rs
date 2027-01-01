use super::screen::{self, Screen};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ShowWindow, UpdateLayeredWindow, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA,
};

/// A picture that Windows can show. Each pixel is blue, green, red and alpha, with the colours
/// multiplied by alpha, in rows from top to bottom.
pub struct Bitmap {
    context: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut u8,
    size: (i32, i32),
}

impl Bitmap {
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
            Some(Bitmap { context, bitmap, before, pixels: pixels.cast(), size: (width, height) })
        }
    }

    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    fn length(&self) -> usize {
        (self.size.0 * self.size.1 * 4) as usize
    }

    pub fn pixels(&self) -> &[u8] {
        // SAFETY: the bitmap has this many bytes and lives as long as `self`.
        unsafe { std::slice::from_raw_parts(self.pixels, self.length()) }
    }

    pub fn pixels_mut(&mut self) -> &mut [u8] {
        // SAFETY: as above, and nobody else has the address.
        unsafe { std::slice::from_raw_parts_mut(self.pixels, self.length()) }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.context, self.before);
            DeleteDC(self.context);
            DeleteObject(self.bitmap);
        }
    }
}

/// Which columns of a picture to show, and where on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub x: i32,
    pub y: i32,
    /// The first column of the picture that shows.
    pub first: i32,
    pub width: i32,
    /// Where the left edge of the whole picture would be.
    pub whole_x: i32,
}

/// The window that shows the widget.
#[derive(Clone, Copy)]
pub struct Host(HWND);

impl Host {
    pub fn new(window: HWND) -> Self {
        Host(window)
    }

    pub fn screen(&self) -> Screen {
        Screen::main()
    }

    pub fn wants_animation(&self) -> bool {
        screen::wants_animation()
    }

    /// Waits until the screen has shown the current frame.
    pub fn next_frame(&self) {
        screen::next_frame();
    }

    pub fn set_visible(&self, visible: bool) {
        unsafe { ShowWindow(self.0, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
    }

    pub fn show(&self, picture: &Bitmap, part: Part) {
        let position = POINT { x: part.x, y: part.y };
        let size = SIZE { cx: part.width, cy: picture.size.1 };
        let source = POINT { x: part.first, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(self.0, null_mut(), &position, &size, picture.context, &source, 0, &blend, ULW_ALPHA)
        };
    }
}
