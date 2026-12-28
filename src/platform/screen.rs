use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The main screen.
pub struct Screen {
    monitor: HMONITOR,
    pub full: RECT,
    /// Without the taskbar.
    pub work: RECT,
    /// 1.0 at 100 % display scaling.
    pub scale: f32,
}

impl Screen {
    pub fn main() -> Self {
        let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut dpi, mut dpi_y) = (96, 96);
        unsafe {
            GetMonitorInfoW(monitor, &mut info);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        }
        Screen { monitor, full: info.rcMonitor, work: info.rcWork, scale: dpi as f32 / 96.0 }
    }

    /// Whether a game, video or other full-screen program has this screen.
    pub fn is_covered(&self) -> bool {
        let window = unsafe { GetForegroundWindow() };
        if window.is_null() || is_desktop(window) {
            return false;
        }
        let mut r = RECT::default();
        let (monitor, style) = unsafe {
            GetWindowRect(window, &mut r);
            (MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), GetWindowLongW(window, GWL_STYLE) as u32)
        };
        let f = self.full;
        let fills = r.left <= f.left && r.top <= f.top && r.right >= f.right && r.bottom >= f.bottom;
        // A maximized window can fill the screen too, but it keeps its title bar.
        monitor == self.monitor && fills && style & WS_CAPTION != WS_CAPTION
    }
}

fn is_desktop(window: HWND) -> bool {
    let mut name = [0u16; 32];
    let length = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
    let name = String::from_utf16_lossy(&name[..length.max(0) as usize]);
    window == unsafe { GetShellWindow() } || matches!(name.as_str(), "WorkerW" | "Progman")
}

pub fn cursor() -> POINT {
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) };
    point
}

pub fn mouse_is_down() -> bool {
    unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON)) < 0 }
}

/// Windows' "Animation effects" setting.
pub fn wants_animation() -> bool {
    let mut on = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    on != 0
}

/// Waits until the screen has shown the current frame.
pub fn next_frame() {
    unsafe { DwmFlush() };
}
