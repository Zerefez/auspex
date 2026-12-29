use crate::design_system::mark;
use crate::platform::wide;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetSystemMetrics, HICON, ICONINFO, SM_CXSMICON,
};

pub struct TrayIcon(NOTIFYICONDATAW);

impl TrayIcon {
    /// Mouse events on the icon arrive at `window` as `message`.
    pub fn new(window: HWND, message: u32, tooltip: &str) -> Self {
        let text = wide(tooltip);
        let mut tip = [0; 128];
        tip[..text.len()].copy_from_slice(&text);
        let icon = TrayIcon(NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: message,
            hIcon: picture(),
            szTip: tip,
            ..Default::default()
        });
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

/// Drawn at the size the taskbar shows, since Windows blurs a picture it has to shrink.
fn picture() -> HICON {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let mut pixels = mark(size as u32).into_pixels().take();
    // Windows wants blue first and colours not multiplied by alpha.
    for p in pixels.as_chunks_mut::<4>().0 {
        let alpha = u32::from(p[3]).max(1);
        let plain = |v: u8| (u32::from(v) * 255 / alpha).min(255) as u8;
        (p[0], p[1], p[2]) = (plain(p[2]), plain(p[1]), plain(p[0]));
    }
    // One bit per pixel, in rows of whole 16-bit words.
    let mask = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
    unsafe {
        let picture = CreateBitmap(size, size, 1, 32, pixels.as_ptr().cast());
        let mask = CreateBitmap(size, size, 1, 1, mask.as_ptr().cast());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: picture };
        let icon = if picture.is_null() { null_mut() } else { CreateIconIndirect(&info) };
        DeleteObject(picture);
        DeleteObject(mask);
        icon
    }
}
