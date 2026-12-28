use crate::design_system::tokens::{color, Color};
use crate::design_system::Canvas;
use crate::platform::wide;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO};

pub struct TrayIcon(NOTIFYICONDATAW);

impl TrayIcon {
    /// Mouse events on the icon arrive at `window` as `message`.
    pub fn new(window: HWND, message: u32, tooltip: &str) -> Self {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: message,
            hIcon: picture(),
            ..Default::default()
        };
        let text = wide(tooltip);
        data.szTip[..text.len()].copy_from_slice(&text);
        let icon = TrayIcon(data);
        icon.show();
        icon
    }

    /// Call again when the taskbar restarts, since it forgets its icons.
    pub fn show(&self) {
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.0) };
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.0);
            DestroyIcon(self.0.hIcon);
        }
    }
}

/// Four bars, like the strip on the screen edge.
fn picture() -> HICON {
    const SIZE: f32 = 32.0;
    const BARS: [(f32, Color); 4] = [(14.0, color::INK), (24.0, color::COOL), (18.0, color::INK), (10.0, color::INK)];
    let mut c = Canvas::new(SIZE, SIZE, 1.0);
    for (i, (height, ink)) in BARS.into_iter().enumerate() {
        c.round_rect(3.0 + i as f32 * 7.0, SIZE - 4.0 - height, 5.0, height, 1.5, ink);
    }
    let mut pixels = c.into_pixels().take();
    // Windows wants blue first and colours not multiplied by alpha.
    for p in pixels.as_chunks_mut::<4>().0 {
        let alpha = u32::from(p[3]).max(1);
        let plain = |v: u8| (u32::from(v) * 255 / alpha).min(255) as u8;
        (p[0], p[1], p[2]) = (plain(p[2]), plain(p[1]), plain(p[0]));
    }
    let mask = [0u8; (SIZE as usize * SIZE as usize) / 8];
    unsafe {
        let size = SIZE as i32;
        let picture = CreateBitmap(size, size, 1, 32, pixels.as_ptr().cast());
        let mask = CreateBitmap(size, size, 1, 1, mask.as_ptr().cast());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: picture };
        let icon = if picture.is_null() { null_mut() } else { CreateIconIndirect(&info) };
        DeleteObject(picture);
        DeleteObject(mask);
        icon
    }
}
