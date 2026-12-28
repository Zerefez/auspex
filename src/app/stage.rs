use super::placement::{Area, Spot};
use super::surface::Surface;
use crate::platform::screen::{self, Screen};
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};

const SLIDE: Duration = Duration::from_millis(200);

/// Puts pictures on the screen and moves them. Knows nothing about what they show.
pub struct Stage {
    window: HWND,
    screen: Screen,
    surface: Option<Surface>,
    visible: bool,
}

impl Stage {
    pub fn new(window: HWND) -> Self {
        Stage { window, screen: Screen::main(), surface: None, visible: false }
    }

    pub fn scale(&self) -> f32 {
        self.screen.scale
    }

    pub fn is_covered(&self) -> bool {
        self.screen.is_covered()
    }

    pub fn area(&self) -> Area {
        let work = self.screen.work;
        Area { left: work.left, top: work.top, right: work.right, bottom: work.bottom }
    }

    /// Width of the current picture.
    pub fn width(&self) -> i32 {
        self.surface.as_ref().map_or(0, |s| s.size().0)
    }

    /// The top and bottom edge of the current picture on the screen.
    pub fn edges(&self, spot: Spot) -> (i32, i32) {
        let size = self.surface.as_ref().map_or((0, 0), Surface::size);
        let top = self.area().place(spot, size, size.0).y;
        (top, top + size.1)
    }

    /// Forgets the screen's size and the picture made for it.
    pub fn reset(&mut self) {
        self.screen = Screen::main();
        self.surface = None;
    }

    pub fn set_visible(&mut self, visible: bool) {
        if visible != self.visible {
            self.visible = visible;
            unsafe { ShowWindow(self.window, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }
    }

    /// Prepares a picture without showing it. Returns whether it differs from the last.
    pub fn load(&mut self, picture: &Pixmap, solid_to_mouse: bool) -> bool {
        let size = (picture.width() as i32, picture.height() as i32);
        let is_new_size = self.surface.as_ref().is_none_or(|s| s.size() != size);
        if is_new_size {
            self.surface = Surface::new(size.0, size.1);
        }
        let changed = self.surface.as_mut().is_some_and(|s| s.draw(picture, solid_to_mouse));
        changed || is_new_size
    }

    pub fn show(&self, spot: Spot) {
        self.show_part(spot, self.width());
    }

    fn show_part(&self, spot: Spot, width: i32) {
        if let Some(surface) = &self.surface {
            surface.show(self.window, self.area().place(spot, surface.size(), width), width);
        }
    }

    /// Slides the picture between two visible widths, fast at first and then slower.
    pub fn slide(&self, spot: Spot, from: i32, to: i32) {
        let length = if screen::wants_animation() { SLIDE } else { Duration::ZERO };
        let start = Instant::now();
        while start.elapsed() < length {
            let left = 1.0 - start.elapsed().as_secs_f32() / length.as_secs_f32();
            let done = 1.0 - left.max(0.0).powi(3);
            self.show_part(spot, from + ((to - from) as f32 * done).round() as i32);
            screen::next_frame();
        }
        self.show_part(spot, to);
    }
}
