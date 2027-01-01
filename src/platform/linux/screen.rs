use super::Display;
use std::sync::Arc;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Rect { left: x, top: y, right: x + width, bottom: y + height }
    }

    /// What both have in common, if that is anything.
    fn within(self, other: Rect) -> Option<Rect> {
        let common = Rect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (common.left < common.right && common.top < common.bottom).then_some(common)
    }

    fn has(self, x: i32, y: i32) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }
}

/// The main screen.
pub struct Screen {
    display: Arc<Display>,
    whole: Rect,
    /// Without the desktop's bars.
    pub work: Rect,
    /// 1.0 at 100 % display scaling.
    pub scale: f32,
}

impl Screen {
    pub fn main(display: Arc<Display>) -> Self {
        let whole = monitor(&display).unwrap_or_else(|| {
            let (width, height) = display.size();
            Rect::new(0, 0, width, height)
        });
        let work = work_area(&display).and_then(|work| work.within(whole)).unwrap_or(whole);
        let resources = display.bytes(display.root, AtomEnum::RESOURCE_MANAGER).unwrap_or_default();
        let scale = scale(&String::from_utf8_lossy(&resources));
        Screen { display, whole, work, scale }
    }

    /// Whether a game, video or other full-screen program has this screen. Wayland doesn't tell
    /// for programs that don't use X11.
    pub fn is_covered(&self) -> bool {
        self.find_cover().unwrap_or(false)
    }

    fn find_cover(&self) -> Option<bool> {
        let Display { connection, root, atoms, .. } = &*self.display;
        let in_front = self.display.numbers(*root, atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)?;
        let window = in_front.first().copied().filter(|window| *window != x11rb::NONE)?;
        let states = self.display.numbers(window, atoms._NET_WM_STATE, AtomEnum::ATOM)?;
        if !states.contains(&atoms._NET_WM_STATE_FULLSCREEN) {
            return Some(false);
        }
        let size = connection.get_geometry(window).ok()?.reply().ok()?;
        let (x, y) = (size.width as i16 / 2, size.height as i16 / 2);
        let middle = connection.translate_coordinates(window, *root, x, y).ok()?.reply().ok()?;
        Some(self.whole.has(middle.dst_x.into(), middle.dst_y.into()))
    }
}

fn monitor(display: &Display) -> Option<Rect> {
    let monitors = display.connection.randr_get_monitors(display.root, true).ok()?.reply().ok()?.monitors;
    let monitor = monitors.iter().find(|monitor| monitor.primary).or(monitors.first())?;
    let (width, height) = (monitor.width.into(), monitor.height.into());
    Some(Rect::new(monitor.x.into(), monitor.y.into(), width, height))
}

/// That of the first desktop, as hardly anyone has other bars on the next one.
fn work_area(display: &Display) -> Option<Rect> {
    let numbers = display.numbers(display.root, display.atoms._NET_WORKAREA, AtomEnum::CARDINAL)?;
    let [x, y, width, height] = numbers.first_chunk::<4>()?.map(|number| number as i32);
    Some(Rect::new(x, y, width, height))
}

/// Desktops write the scaling down as dots per inch, in lines like "Xft.dpi: 144".
fn scale(resources: &str) -> f32 {
    const PLAIN: f32 = 96.0;
    let dpi = resources.lines().find_map(|line| line.strip_prefix("Xft.dpi:")?.trim().parse::<f32>().ok());
    dpi.filter(|dpi| dpi.is_finite()).map_or(1.0, |dpi| (dpi / PLAIN).clamp(0.5, 5.0))
}

/// Whether the user has left animations on. Most desktops share that as a setting.
pub fn wants_animation(display: &Display) -> bool {
    let settings = display.settings().unwrap_or_default();
    number_in(&settings, "Gtk/EnableAnimations") != Some(0)
}

/// A number from a list of settings: https://specifications.freedesktop.org/xsettings-spec/
fn number_in(settings: &[u8], wanted: &str) -> Option<i32> {
    const NUMBER: u8 = 0;
    const TEXT: u8 = 1;
    const COLOR: u8 = 2;
    const BIG_END_FIRST: u8 = 1;
    let is_big = *settings.first()? == BIG_END_FIRST;
    let mut rest = settings.get(8..)?;
    let mut take = |length: usize| {
        let (taken, left) = rest.split_at_checked(length)?;
        rest = left;
        Some(taken)
    };
    let number = |bytes: &[u8]| {
        let fold = |sum: u32, byte: &u8| sum << 8 | u32::from(*byte);
        if is_big {
            bytes.iter().fold(0, fold)
        } else {
            bytes.iter().rev().fold(0, fold)
        }
    };
    let padded = |length: usize| length.next_multiple_of(4);
    for _ in 0..number(take(4)?) {
        let head = take(4)?;
        let (kind, length) = (head[0], number(&head[2..]) as usize);
        let name = &take(padded(length))?[..length];
        take(4)?; // when it changed
        match kind {
            NUMBER if name == wanted.as_bytes() => return Some(number(take(4)?) as i32),
            NUMBER => drop(take(4)?),
            TEXT => {
                let length = number(take(4)?) as usize;
                take(padded(length))?;
            }
            COLOR => drop(take(8)?),
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_comes_from_the_dots_per_inch() {
        assert_eq!(scale("Xcursor.size:\t24\nXft.dpi:\t144\nXft.hinting:\t1\n"), 1.5);
        assert_eq!(scale("Xft.dpi: 96"), 1.0);
        for nothing in ["", "Xft.dpi:\tlarge", "Xft.dpi: NaN"] {
            assert_eq!(scale(nothing), 1.0, "{nothing}");
        }
    }

    #[test]
    fn bars_of_another_screen_do_not_matter() {
        let (left, right) = (Rect::new(0, 0, 1920, 1080), Rect::new(1920, 0, 2560, 1440));
        let work = Rect::new(0, 32, 4480, 1408);
        assert_eq!(work.within(left), Some(Rect { left: 0, top: 32, right: 1920, bottom: 1080 }));
        assert_eq!(work.within(right), Some(Rect { left: 1920, top: 32, right: 4480, bottom: 1440 }));
        assert_eq!(left.within(right), None);
    }

    fn settings(animations: u32) -> Vec<u8> {
        let mut list = vec![0, 0, 0, 0];
        for number in [7u32, 3] {
            list.extend(number.to_le_bytes());
        }
        let mut add = |kind: u8, name: &str, value: &[u8]| {
            list.extend([kind, 0]);
            list.extend((name.len() as u16).to_le_bytes());
            list.extend(name.bytes().chain(std::iter::repeat(0)).take(name.len().next_multiple_of(4)));
            list.extend([0; 4]);
            list.extend(value);
        };
        add(1, "Net/ThemeName", &[5, 0, 0, 0, b'Y', b'a', b'r', b'u', b'X', 0, 0, 0]);
        add(2, "A/Color", &[1; 8]);
        add(0, "Gtk/EnableAnimations", &animations.to_le_bytes());
        list
    }

    #[test]
    fn settings_are_found_behind_others() {
        for value in [0, 1] {
            assert_eq!(number_in(&settings(value), "Gtk/EnableAnimations"), Some(value as i32));
        }
        assert_eq!(number_in(&settings(1), "Net/ThemeName"), None, "it is a text");
        let whole = settings(1);
        for length in 0..whole.len() {
            assert_eq!(number_in(&whole[..length], "Gtk/EnableAnimations"), None, "cut off after {length}");
        }
    }
}
