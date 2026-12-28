use super::placement::{Area, Placement, Spot};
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
    /// Rows at the top and bottom of the picture with the curves into the screen edge.
    flare: i32,
    visible: bool,
}

impl Stage {
    pub fn new(window: HWND) -> Self {
        Stage { window, screen: Screen::main(), surface: None, flare: 0, visible: false }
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
    pub fn load(&mut self, picture: &Pixmap, flare: i32, solid_to_mouse: bool) -> bool {
        self.flare = flare;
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
        let (width, height) = self.surface.as_ref().map_or((0, 0), Surface::size);
        let mut frame = Surface::new(width, height).filter(|_| !length.is_zero());
        let start = Instant::now();
        while start.elapsed() < length {
            let left = 1.0 - start.elapsed().as_secs_f32() / length.as_secs_f32();
            let done = 1.0 - left.max(0.0).powi(3);
            let visible = (from + ((to - from) as f32 * done).round() as i32).min(width);
            if let (Some(frame), Some(whole)) = (&mut frame, &self.surface) {
                frame.fill_with_slide(whole, spot.side, self.flare, visible);
                let place = self.area().place(spot, (width, height), visible);
                frame.show(self.window, Placement { picture_x: 0, ..place }, visible);
            }
            screen::next_frame();
        }
        self.show_part(spot, to);
    }
}
