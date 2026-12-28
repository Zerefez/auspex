use crate::design_system::Side;

/// The part of the screen the widget may use, in screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Where on the edge the widget sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub side: Side,
    /// The middle of the widget, from 0 (top) to 1 (bottom).
    pub height: f32,
    /// Overrules `height`. Pages differ in size, so without this the panel would
    /// move away from under the mouse when the user goes to another page.
    pub top: Option<i32>,
}

/// Where a picture goes, and which part of it shows while it slides in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub picture_x: i32,
}

impl Area {
    /// The display scaling, or less if something of this height would not fit.
    pub fn fit(&self, scale: f32, height: f32) -> f32 {
        scale.min((self.bottom - self.top) as f32 / height.max(1.0))
    }

    pub fn place(&self, spot: Spot, picture: (i32, i32), visible: i32) -> Placement {
        let lowest = (self.bottom - picture.1).max(self.top);
        let wanted = spot.top.unwrap_or_else(|| self.y_at(spot.height) - picture.1 / 2);
        let y = wanted.clamp(self.top, lowest);
        match spot.side {
            Side::Right => Placement { x: self.right - visible, y, picture_x: 0 },
            Side::Left => Placement { x: self.left, y, picture_x: picture.0 - visible },
        }
    }

    pub fn y_at(&self, height: f32) -> i32 {
        self.top + ((self.bottom - self.top) as f32 * height).round() as i32
    }

    /// The `height` that puts the middle of the widget at `y`.
    pub fn height_at(&self, y: i32) -> f32 {
        let part = (y - self.top) as f32 / (self.bottom - self.top).max(1) as f32;
        part.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { left: 0, top: 0, right: 2560, bottom: 1440 };

    fn at(side: Side, height: f32) -> Spot {
        Spot { side, height, top: None }
    }

    #[test]
    fn a_held_top_edge_stays_where_it_is() {
        let held = Spot { top: Some(373), ..at(Side::Right, 0.5) };
        assert_eq!(SCREEN.place(held, (340, 694), 340).y, 373);
        assert_eq!(SCREEN.place(held, (340, 488), 340).y, 373);
        let near_the_bottom = Spot { top: Some(900), ..held };
        assert_eq!(SCREEN.place(near_the_bottom, (340, 694), 340).y, 746);
    }

    #[test]
    fn slides_out_of_either_edge() {
        let half_open = SCREEN.place(at(Side::Right, 0.5), (340, 694), 170);
        assert_eq!(half_open, Placement { x: 2390, y: 373, picture_x: 0 });
        let half_open = SCREEN.place(at(Side::Left, 0.5), (340, 694), 170);
        assert_eq!(half_open, Placement { x: 0, y: 373, picture_x: 170 });
    }

    #[test]
    fn stays_on_the_screen() {
        assert_eq!(SCREEN.place(at(Side::Right, 0.0), (340, 694), 340).y, 0);
        assert_eq!(SCREEN.place(at(Side::Right, 1.0), (340, 694), 340).y, 746);
        let small = Area { bottom: 600, ..SCREEN };
        assert_eq!(small.place(at(Side::Right, 0.5), (340, 694), 340).y, 0);
    }

    #[test]
    fn small_screens_get_a_smaller_widget() {
        let screen = |bottom| Area { bottom, ..SCREEN };
        assert_eq!(screen(1392).fit(1.0, 772.0), 1.0);
        // Laptops, less the taskbar: 1366x768 at 100 %, and 1920x1080 at 150 %.
        assert_eq!((screen(720).fit(1.0, 772.0) * 772.0).round(), 720.0);
        assert_eq!((screen(1008).fit(1.5, 772.0) * 772.0).round(), 1008.0);
        assert_eq!(screen(1008).fit(1.5, 0.0), 1.5);
    }

    #[test]
    fn height_and_place_agree() {
        assert_eq!(SCREEN.height_at(720), 0.5);
        assert_eq!(SCREEN.height_at(-50), 0.0);
    }
}
