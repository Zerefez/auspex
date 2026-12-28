use super::placement::Area;

/// How far the mouse must move, held down, before it counts as dragging.
const DRAG_DISTANCE: i32 = 5;

/// The mouse button is down on the widget. It becomes a click or a drag.
pub struct Press {
    start_y: i32,
    start_height: f32,
    dragging: bool,
}

impl Press {
    pub fn new(start_y: i32, start_height: f32) -> Self {
        Press { start_y, start_height, dragging: false }
    }

    /// The widget's new height on the edge, once this is a drag.
    pub fn drag_to(&mut self, y: i32, area: Area) -> Option<f32> {
        let moved = y - self.start_y;
        self.dragging |= moved.abs() >= DRAG_DISTANCE;
        self.dragging.then(|| area.height_at(area.y_at(self.start_height) + moved))
    }

    pub fn was_click(&self) -> bool {
        !self.dragging
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area { left: 0, top: 0, right: 100, bottom: 1000 };

    #[test]
    fn a_shaky_click_is_still_a_click() {
        let mut press = Press::new(500, 0.5);
        assert_eq!(press.drag_to(503, AREA), None);
        assert!(press.was_click());
    }

    #[test]
    fn a_drag_keeps_going_even_back_at_the_start() {
        let mut press = Press::new(500, 0.5);
        assert_eq!(press.drag_to(600, AREA), Some(0.6));
        assert_eq!(press.drag_to(500, AREA), Some(0.5));
        assert!(!press.was_click());
    }
}
