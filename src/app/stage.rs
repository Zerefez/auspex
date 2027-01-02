use super::placement::{Area, Placement, Spot};
use super::surface::{Curves, Surface};
use crate::platform::screen::Screen;
use crate::platform::{Host, Part};
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

const SLIDE: Duration = Duration::from_millis(200);

/// Puts pictures on the screen and moves them. Knows nothing about what they show.
pub struct Stage {
    host: Host,
    screen: Screen,
    surface: Option<Surface>,
    /// Those of the current picture, which need care while it slides.
    curves: Curves,
    visible: bool,
}

impl Stage {
    pub fn new(host: Host) -> Self {
        Stage { screen: host.screen(), host, surface: None, curves: Curves::default(), visible: false }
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
        self.screen = self.host.screen();
        self.surface = None;
    }

    pub fn set_visible(&mut self, visible: bool) {
        if visible != self.visible {
            self.visible = visible;
            self.host.set_visible(visible);
        }
    }

    /// Prepares a picture without showing it. Returns whether it differs from the last.
    pub fn load(&mut self, picture: &Pixmap, curves: Curves, solid_to_mouse: bool) -> bool {
        self.curves = curves;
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
            self.put(surface, spot, self.area().place(spot, surface.size(), width), width);
        }
    }

    fn put(&self, surface: &Surface, spot: Spot, at: Placement, width: i32) {
        let whole_x = self.area().place(spot, surface.size(), surface.size().0).x;
        self.host.show(surface.bitmap(), Part { x: at.x, y: at.y, first: at.picture_x, width, whole_x });
    }

    /// Slides the picture between two visible widths, fast at first and then slower.
    pub fn slide(&self, spot: Spot, from: i32, to: i32) {
        let length = if self.host.wants_animation() { SLIDE } else { Duration::ZERO };
        let (width, height) = self.surface.as_ref().map_or((0, 0), Surface::size);
        let mut frame = Surface::new(width, height).filter(|_| !length.is_zero());
        let start = Instant::now();
        while start.elapsed() < length {
            let left = 1.0 - start.elapsed().as_secs_f32() / length.as_secs_f32();
            let done = 1.0 - left.max(0.0).powi(3);
            let visible = (from + ((to - from) as f32 * done).round() as i32).min(width);
            if let (Some(frame), Some(whole)) = (&mut frame, &self.surface) {
                frame.fill_with_slide(whole, spot.side, self.curves, visible);
                let place = self.area().place(spot, (width, height), visible);
                self.put(frame, spot, Placement { picture_x: 0, ..place }, visible);
            }
            self.host.next_frame();
        }
        self.show_part(spot, to);
    }
}
