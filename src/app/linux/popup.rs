use crate::app::placement::Area;
use crate::app::surface::Surface;
use crate::design_system::Theme;
use crate::features::tray::Choice;
use crate::platform::{Display, Host, Part};
use crate::widget::Popup;
use std::sync::Arc;

/// What the choices of a popup are for.
pub enum Purpose {
    Menu(Vec<Choice>),
    /// The first answer is yes.
    Uninstall,
    /// The same, to show the power of the CPU.
    AllowPower,
    /// Only to read.
    Notice,
}

/// A popup on the screen.
pub struct Open {
    pub purpose: Purpose,
    display: Arc<Display>,
    host: Host,
    popup: Popup,
    theme: Theme,
    scale: f32,
    marked: Option<usize>,
    place: (i32, i32),
}

impl Open {
    /// With a corner at `at`, or in the middle of the area.
    pub fn new(
        display: &Arc<Display>,
        popup: Popup,
        purpose: Purpose,
        (theme, scale, area): (Theme, f32, Area),
        at: Option<(i32, i32)>,
    ) -> Result<Self, String> {
        let host = Host::open(display)?;
        let picture = popup.draw(theme, scale, None);
        let size = (picture.width() as i32, picture.height() as i32);
        let place = at.map_or_else(|| middle(area, size), |at| beside(area, size, at));
        let mut open = Open { purpose, display: display.clone(), host, popup, theme, scale, marked: None, place };
        open.show();
        open.host.set_visible(true);
        if open.is_menu() {
            display.take_mouse(open.host.window());
        }
        Ok(open)
    }

    pub fn is_menu(&self) -> bool {
        matches!(self.purpose, Purpose::Menu(_))
    }

    pub fn window(&self) -> u32 {
        self.host.window()
    }

    fn show(&mut self) {
        let picture = self.popup.draw(self.theme, self.scale, self.marked);
        let Some(mut surface) = Surface::new(picture.width() as i32, picture.height() as i32) else { return };
        surface.draw(&picture, false);
        let (x, y) = self.place;
        let part = Part { x, y, first: 0, width: surface.size().0, whole_x: x };
        self.host.show(surface.bitmap(), part);
    }

    /// `x` and `y` are in screen pixels from the corner of the popup.
    pub fn choice_at(&self, x: i32, y: i32) -> Option<usize> {
        self.popup.choice_at(x as f32 / self.scale, y as f32 / self.scale)
    }

    pub fn mark(&mut self, choice: Option<usize>) {
        if choice != self.marked {
            self.marked = choice;
            self.show();
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        if self.is_menu() {
            self.display.release_mouse();
        }
    }
}

/// To the other side of the mouse where there is no room.
fn beside(area: Area, (width, height): (i32, i32), (x, y): (i32, i32)) -> (i32, i32) {
    let fit = |at: i32, size: i32, first: i32, last: i32| {
        let at = if at + size > last { at - size } else { at };
        at.min(last - size).max(first)
    };
    (fit(x, width, area.left, area.right), fit(y, height, area.top, area.bottom))
}

fn middle(area: Area, (width, height): (i32, i32)) -> (i32, i32) {
    ((area.left + area.right - width) / 2, (area.top + area.bottom - height) / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { left: 0, top: 30, right: 1920, bottom: 1080 };

    #[test]
    fn the_menu_stays_on_the_screen() {
        let size = (200, 300);
        assert_eq!(beside(SCREEN, size, (500, 400)), (500, 400));
        assert_eq!(beside(SCREEN, size, (1919, 400)), (1719, 400));
        assert_eq!(beside(SCREEN, size, (1919, 1079)), (1719, 779));
        let low = Area { bottom: 230, ..SCREEN };
        assert_eq!(beside(low, size, (0, 100)), (0, 30), "higher than the screen");
        assert_eq!(middle(SCREEN, size), (860, 405));
    }
}
