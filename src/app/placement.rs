use crate::design_system::Side;

/// The part of the screen the widget may use, in screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Where a picture goes, and which part of it shows while it slides in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub picture_x: i32,
}

impl Area {
    /// `height` is where the middle of the widget sits, from 0 (top) to 1 (bottom).
    pub fn place(&self, side: Side, height: f32, picture: (i32, i32), visible: i32) -> Placement {
        let lowest = (self.bottom - picture.1).max(self.top);
        let y = (self.y_at(height) - picture.1 / 2).clamp(self.top, lowest);
        match side {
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

    #[test]
    fn slides_out_of_either_edge() {
        let half_open = SCREEN.place(Side::Right, 0.5, (340, 694), 170);
        assert_eq!(half_open, Placement { x: 2390, y: 373, picture_x: 0 });
        let half_open = SCREEN.place(Side::Left, 0.5, (340, 694), 170);
        assert_eq!(half_open, Placement { x: 0, y: 373, picture_x: 170 });
    }

    #[test]
    fn stays_on_the_screen() {
        assert_eq!(SCREEN.place(Side::Right, 0.0, (340, 694), 340).y, 0);
        assert_eq!(SCREEN.place(Side::Right, 1.0, (340, 694), 340).y, 746);
        let small = Area { bottom: 600, ..SCREEN };
        assert_eq!(small.place(Side::Right, 0.5, (340, 694), 340).y, 0);
    }

    #[test]
    fn height_and_place_agree() {
        assert_eq!(SCREEN.height_at(720), 0.5);
        assert_eq!(SCREEN.height_at(-50), 0.0);
    }
}
