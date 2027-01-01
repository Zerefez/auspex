use super::display::{Display, DEPTH};
use super::screen::{self, Screen};
use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::errors::ReplyOrIdError;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::wrapper::ConnectionExt as _;

/// A picture that X can show. Each pixel is blue, green, red and alpha, with the colours
/// multiplied by alpha, in rows from top to bottom.
pub struct Bitmap {
    pixels: Vec<u8>,
    size: (i32, i32),
    /// Another number after each change.
    version: u64,
}

fn next_version() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed)
}

impl Bitmap {
    pub fn new(width: i32, height: i32) -> Option<Self> {
        let count = usize::try_from(width).ok()? * usize::try_from(height).ok()?;
        (count > 0).then(|| Bitmap { pixels: vec![0; count * 4], size: (width, height), version: next_version() })
    }

    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn pixels_mut(&mut self) -> &mut [u8] {
        self.version = next_version();
        &mut self.pixels
    }
}

/// Which columns of a picture to show, and where on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub x: i32,
    pub y: i32,
    /// The first column of the picture that shows.
    pub first: i32,
    pub width: i32,
    /// Where the left edge of the whole picture would be.
    pub whole_x: i32,
}

/// A window that is only a picture, without anything from the desktop around it.
///
/// It is always as large as the whole picture, and what does not show yet is clear. Changing
/// the size for every step of an animation would flicker.
pub struct Host {
    display: Arc<Display>,
    window: Window,
    shown: RefCell<Shown>,
}

/// What the window looks like now.
#[derive(Default)]
struct Shown {
    pixmap: Option<(Pixmap, Gcontext, (i32, i32))>,
    /// The version of the picture, and its columns.
    content: Option<(u64, i32, i32, i32)>,
    place: Option<(i32, i32, (i32, i32))>,
    outline: Option<Outline>,
}

/// Where the window takes the mouse, and where it ends. `None` stands for all of it.
#[derive(PartialEq)]
struct Outline {
    input: Option<Vec<Rectangle>>,
    bounds: Option<Vec<Rectangle>>,
}

impl Host {
    pub fn open(display: &Arc<Display>) -> Result<Self, String> {
        Self::create(display.clone()).map_err(|why| format!("could not open a window: {why}"))
    }

    fn create(display: Arc<Display>) -> Result<Self, ReplyOrIdError> {
        let Display { connection, root, visual, colormap, atoms, .. } = &*display;
        let window = connection.generate_id()?;
        let events = EventMask::ENTER_WINDOW
            | EventMask::LEAVE_WINDOW
            | EventMask::POINTER_MOTION
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE;
        // The desktop leaves it alone, so it can be at the edge and above other windows.
        let traits = CreateWindowAux::new()
            .override_redirect(1)
            .background_pixel(0)
            .border_pixel(0)
            .colormap(*colormap)
            .event_mask(events);
        let class = WindowClass::INPUT_OUTPUT;
        connection.create_window(DEPTH, window, *root, 0, 0, 1, 1, 0, class, *visual, &traits)?;
        let replace = PropMode::REPLACE;
        connection.change_property8(replace, window, AtomEnum::WM_NAME, AtomEnum::STRING, b"Zervitor")?;
        connection.change_property8(replace, window, atoms._NET_WM_NAME, atoms.UTF8_STRING, b"Zervitor")?;
        connection.change_property8(replace, window, AtomEnum::WM_CLASS, AtomEnum::STRING, b"zervitor\0Zervitor\0")?;
        let kind = [atoms._NET_WM_WINDOW_TYPE_DOCK];
        connection.change_property32(replace, window, atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM, &kind)?;
        connection.flush()?;
        Ok(Host { display, window, shown: RefCell::default() })
    }

    /// What its input is marked with.
    pub fn window(&self) -> Window {
        self.window
    }

    pub fn screen(&self) -> Screen {
        self.display.screen()
    }

    pub fn wants_animation(&self) -> bool {
        screen::wants_animation(&self.display)
    }

    /// Waits until the screen has most likely shown the current frame.
    pub fn next_frame(&self) {
        const FRAME: Duration = Duration::from_millis(8);
        // Otherwise a slow screen would still be busy with the first frames at the end.
        let _ = self.display.connection.sync();
        std::thread::sleep(FRAME);
    }

    pub fn set_visible(&self, visible: bool) {
        let connection = &self.display.connection;
        let _ = if visible { connection.map_window(self.window) } else { connection.unmap_window(self.window) };
        self.display.raise(self.window);
    }

    /// If that fails, the connection is gone, and the program ends right after.
    pub fn show(&self, picture: &Bitmap, part: Part) {
        let _ = self.update(picture, part);
    }

    fn update(&self, picture: &Bitmap, part: Part) -> Result<(), ReplyOrIdError> {
        let connection = &self.display.connection;
        let mut shown = self.shown.borrow_mut();
        let size @ (width, height) = picture.size;
        let indent = (part.x - part.whole_x).clamp(0, width);
        let content = (picture.version, indent, part.first, part.width);
        let is_new = shown.content != Some(content);
        let pixels = is_new.then(|| placed(picture, indent, part));
        if let Some(pixels) = &pixels {
            let (pixmap, context) = self.pixmap(&mut shown, size)?;
            self.upload(pixmap, context, size, pixels)?;
            // The window then paints itself with it, also right after it gets another size.
            let traits = ChangeWindowAttributesAux::new().background_pixmap(pixmap);
            connection.change_window_attributes(self.window, &traits)?;
            shown.content = Some(content);
        }
        let place = (part.whole_x, part.y, size);
        if shown.place != Some(place) {
            let to = ConfigureWindowAux::new().x(part.whole_x).y(part.y).width(width as u32).height(height as u32);
            connection.configure_window(self.window, &to)?;
            shown.place = Some(place);
        }
        if let Some(pixels) = &pixels {
            connection.clear_area(false, self.window, 0, 0, 0, 0)?;
            self.set_outline(&mut shown, &picture.pixels, pixels, width as usize)?;
        }
        connection.flush()?;
        Ok(())
    }

    fn pixmap(&self, shown: &mut Shown, size: (i32, i32)) -> Result<(Pixmap, Gcontext), ReplyOrIdError> {
        let connection = &self.display.connection;
        if let Some((pixmap, context, its_size)) = shown.pixmap {
            if its_size == size {
                return Ok((pixmap, context));
            }
            connection.free_gc(context)?;
            connection.free_pixmap(pixmap)?;
        }
        let (pixmap, context) = (connection.generate_id()?, connection.generate_id()?);
        connection.create_pixmap(DEPTH, pixmap, self.window, size.0 as u16, size.1 as u16)?;
        connection.create_gc(context, pixmap, &CreateGCAux::new())?;
        shown.pixmap = Some((pixmap, context, size));
        Ok((pixmap, context))
    }

    /// In as many steps as the server needs.
    fn upload(
        &self,
        pixmap: Pixmap,
        context: Gcontext,
        (width, _): (i32, i32),
        pixels: &[u8],
    ) -> Result<(), ReplyOrIdError> {
        const HEADER: usize = 64;
        let connection = &self.display.connection;
        let row = width as usize * 4;
        let rows = ((connection.maximum_request_bytes() - HEADER) / row).max(1);
        for (step, pixels) in pixels.chunks(rows * row).enumerate() {
            let (top, height) = ((step * rows) as i16, (pixels.len() / row) as u16);
            let format = ImageFormat::Z_PIXMAP;
            connection.put_image(format, pixmap, context, width as u16, height, 0, top, 0, DEPTH, pixels)?;
        }
        Ok(())
    }

    /// Lets the mouse fall through what is clear. Without a compositor, nobody mixes the colours
    /// and clear parts would be black, so the window then ends where it is half clear.
    fn set_outline(&self, shown: &mut Shown, whole: &[u8], visible: &[u8], width: usize) -> Result<(), ReplyOrIdError> {
        let outline = Outline {
            // On Wayland, GNOME would think that the mouse leaves whenever this changes.
            input: (!self.display.is_on_wayland).then(|| outline(whole, width, 1)),
            bounds: (!self.display.has_compositor()).then(|| outline(visible, width, 128)),
        };
        if shown.outline.as_ref() == Some(&outline) {
            return Ok(());
        }
        for (kind, rows) in [(shape::SK::INPUT, &outline.input), (shape::SK::BOUNDING, &outline.bounds)] {
            let (connection, set) = (&self.display.connection, shape::SO::SET);
            if let Some(rows) = rows {
                connection.shape_rectangles(set, kind, ClipOrdering::YX_BANDED, self.window, 0, 0, rows)?;
            } else {
                connection.shape_mask(set, kind, self.window, 0, 0, x11rb::NONE)?;
            }
        }
        shown.outline = Some(outline);
        Ok(())
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let connection = &self.display.connection;
        if let Some((pixmap, context, _)) = self.shown.get_mut().pixmap {
            let _ = connection.free_gc(context);
            let _ = connection.free_pixmap(pixmap);
        }
        let _ = connection.destroy_window(self.window);
        let _ = connection.flush();
    }
}

/// The pixels for the whole window, with a part of the picture where it belongs.
fn placed(picture: &Bitmap, indent: i32, part: Part) -> Cow<'_, [u8]> {
    let width = picture.size.0;
    let first = part.first.clamp(0, width);
    let visible = part.width.min(width - first).min(width - indent).max(0);
    if visible == width {
        return Cow::Borrowed(&picture.pixels);
    }
    let bytes = |pixels: i32| pixels as usize * 4;
    let mut pixels = vec![0; picture.pixels.len()];
    for (to, from) in pixels.chunks_exact_mut(bytes(width)).zip(picture.pixels.chunks_exact(bytes(width))) {
        to[bytes(indent)..bytes(indent + visible)].copy_from_slice(&from[bytes(first)..bytes(first + visible)]);
    }
    Cow::Owned(pixels)
}

/// What has at least this alpha, as rows from the first such pixel to the last. Equal rows are
/// one.
fn outline(pixels: &[u8], width: usize, least: u8) -> Vec<Rectangle> {
    let mut outline: Vec<Rectangle> = Vec::new();
    for (y, row) in pixels.chunks_exact(width * 4).enumerate() {
        let (pixels, _) = row.as_chunks::<4>();
        let is_there = |pixel: &[u8; 4]| pixel[3] >= least;
        let (Some(first), Some(last)) = (pixels.iter().position(is_there), pixels.iter().rposition(is_there)) else {
            continue;
        };
        let (x, width) = (first as i16, (last - first + 1) as u16);
        match outline.last_mut() {
            Some(above) if (above.x, above.width) == (x, width) && above.y as usize + above.height as usize == y => {
                above.height += 1;
            }
            _ => outline.push(Rectangle { x, y: y as i16, width, height: 1 }),
        }
    }
    outline
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One digit for each pixel, whose alpha it is.
    fn bitmap(rows: &[&str]) -> Bitmap {
        let mut bitmap = Bitmap::new(rows[0].len() as i32, rows.len() as i32).unwrap();
        let alphas = rows.iter().flat_map(|row| row.bytes());
        for (pixel, alpha) in bitmap.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(alphas) {
            pixel[3] = alpha - b'0';
        }
        bitmap
    }

    fn alphas(pixels: &[u8]) -> String {
        pixels.as_chunks::<4>().0.iter().map(|pixel| char::from(pixel[3] + b'0')).collect()
    }

    #[test]
    fn the_outline_follows_the_picture() {
        let picture = bitmap(&["0001", "0111", "0101", "0000", "0111"]);
        let rows: Vec<_> = outline(&picture.pixels, 4, 1).iter().map(|r| (r.x, r.y, r.width, r.height)).collect();
        assert_eq!(rows, [(3, 0, 1, 1), (1, 1, 3, 2), (1, 4, 3, 1)]);
    }

    #[test]
    fn a_part_slides_out_of_either_edge() {
        let picture = bitmap(&["1234", "5678"]);
        let show = |x, first, width| {
            let part = Part { x, y: 0, first, width, whole_x: 100 };
            alphas(&placed(&picture, x - 100, part))
        };
        assert_eq!(show(100, 0, 4), "12345678");
        assert_eq!(show(102, 0, 2), "00120056", "on the right");
        assert_eq!(show(100, 2, 2), "34007800", "on the left");
    }
}
