use super::screen::Screen;
use std::sync::Arc;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::xfixes::{self, ConnectionExt as _, SelectionEventMask};
use x11rb::protocol::xproto::*;
use x11rb::protocol::{shape, Event};
use x11rb::rust_connection::RustConnection;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        UTF8_STRING,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST_STACKING,
        _NET_WM_NAME,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WORKAREA,
        _XSETTINGS_SETTINGS,
    }
}

/// The mouse at a window. `x` and `y` count from the window's corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mouse {
    pub window: Window,
    pub x: i32,
    pub y: i32,
    pub screen: (i32, i32),
}

/// What the user or the desktop did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Entered(Window),
    Left(Window),
    Moved(Mouse),
    Pressed(Mouse, u8),
    Released(Mouse, u8),
    /// The resolution, the scaling, the room that the desktop's bars leave, or the compositor.
    ScreenChanged,
    /// Another window may be on top now.
    Restacked,
}

/// The connection to the X server. On Wayland, that is the one that runs X programs there.
pub struct Display {
    pub connection: RustConnection,
    pub root: Window,
    pub atoms: Atoms,
    /// How to draw windows with see-through parts.
    pub visual: Visualid,
    pub colormap: Colormap,
    /// Whether this is the X server that runs X programs on Wayland.
    pub is_on_wayland: bool,
    size: (i32, i32),
    /// Whoever has it mixes see-through windows with what is behind them.
    compositor: Atom,
    settings: Atom,
}

/// What an X window needs for alpha.
pub const DEPTH: u8 = 32;

impl Display {
    pub fn open() -> Result<Self, String> {
        let failed = |why: &dyn std::fmt::Display| format!("could not use the screen: {why}");
        if std::env::var_os("DISPLAY").is_none() {
            return Err("there is no X11 screen. On Wayland, this needs XWayland.".into());
        }
        let (connection, number) = x11rb::connect(None).map_err(|why| failed(&why))?;
        let screen = &connection.setup().roots[number];
        let (root, size) = (screen.root, (screen.width_in_pixels.into(), screen.height_in_pixels.into()));
        let of_depth = screen.allowed_depths.iter().filter(|depth| depth.depth == DEPTH);
        let mut visuals = of_depth.flat_map(|depth| &depth.visuals);
        let visual = visuals.find(|visual| visual.class == VisualClass::TRUE_COLOR && visual.red_mask == 0xFF_0000);
        let visual = visual.ok_or("this screen can't show see-through windows")?.visual_id;
        let prepare = || -> Result<Self, x11rb::errors::ReplyOrIdError> {
            let atom = |name: String| {
                Ok::<_, x11rb::errors::ReplyError>(connection.intern_atom(false, name.as_bytes())?.reply()?.atom)
            };
            let compositor = atom(format!("_NET_WM_CM_S{number}"))?;
            let settings = atom(format!("_XSETTINGS_S{number}"))?;
            let atoms = Atoms::new(&connection)?.reply()?;
            let colormap = connection.generate_id()?;
            connection.create_colormap(ColormapAlloc::NONE, colormap, root, visual)?;
            let events = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
            connection.change_window_attributes(root, &events)?;
            connection.extension_information(shape::X11_EXTENSION_NAME)?;
            // The second is for an XWayland without the extension that tells.
            let is_on_wayland = connection.query_extension(b"XWAYLAND")?.reply()?.present
                || std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty());
            if connection.extension_information(randr::X11_EXTENSION_NAME)?.is_some() {
                // Without saying which version it knows, a program gets the oldest.
                connection.randr_query_version(1, 5)?.reply()?;
                connection.randr_select_input(root, randr::NotifyMask::SCREEN_CHANGE)?;
            }
            if connection.extension_information(xfixes::X11_EXTENSION_NAME)?.is_some() {
                // Started at sign-in, this can be there before the compositor is.
                connection.xfixes_query_version(5, 0)?.reply()?;
                let events = SelectionEventMask::SET_SELECTION_OWNER
                    | SelectionEventMask::SELECTION_WINDOW_DESTROY
                    | SelectionEventMask::SELECTION_CLIENT_CLOSE;
                connection.xfixes_select_selection_input(root, compositor, events)?;
            }
            connection.flush()?;
            Ok(Display { connection, root, atoms, visual, colormap, is_on_wayland, size, compositor, settings })
        };
        prepare().map_err(|why| failed(&why))
    }

    /// Waits for the next input. `None` when the screen is gone.
    pub fn next(&self) -> Option<Input> {
        loop {
            if let Some(input) = self.understand(&self.connection.wait_for_event().ok()?) {
                return Some(input);
            }
        }
    }

    fn understand(&self, event: &Event) -> Option<Input> {
        // All four have the same fields.
        macro_rules! mouse {
            ($event:expr) => {
                Mouse {
                    window: $event.event,
                    x: $event.event_x.into(),
                    y: $event.event_y.into(),
                    screen: ($event.root_x.into(), $event.root_y.into()),
                }
            };
        }
        Some(match event {
            Event::EnterNotify(event) => Input::Entered(event.event),
            Event::LeaveNotify(event) => Input::Left(event.event),
            Event::MotionNotify(event) => Input::Moved(mouse!(event)),
            Event::ButtonPress(event) => Input::Pressed(mouse!(event), event.detail),
            Event::ButtonRelease(event) => Input::Released(mouse!(event), event.detail),
            Event::RandrScreenChangeNotify(_) | Event::XfixesSelectionNotify(_) => Input::ScreenChanged,
            Event::PropertyNotify(event) if event.window == self.root => match event.atom {
                atom if atom == self.atoms._NET_WORKAREA => Input::ScreenChanged,
                atom if atom == u32::from(AtomEnum::RESOURCE_MANAGER) => Input::ScreenChanged,
                atom if atom == self.atoms._NET_CLIENT_LIST_STACKING => Input::Restacked,
                _ => return None,
            },
            _ => return None,
        })
    }

    /// The numbers in a property of a window.
    pub fn numbers(&self, window: Window, property: Atom, kind: AtomEnum) -> Option<Vec<u32>> {
        const MOST: u32 = 1024;
        let cookie = self.connection.get_property(false, window, property, kind, 0, MOST).ok()?;
        Some(cookie.reply().ok()?.value32()?.collect())
    }

    pub fn bytes(&self, window: Window, property: impl Into<Atom>) -> Option<Vec<u8>> {
        /// In steps of four bytes.
        const MOST: u32 = 1 << 16;
        let cookie = self.connection.get_property(false, window, property, AtomEnum::ANY, 0, MOST).ok()?;
        Some(cookie.reply().ok()?.value)
    }

    fn owner(&self, selection: Atom) -> Option<Window> {
        let owner = self.connection.get_selection_owner(selection).ok()?.reply().ok()?.owner;
        (owner != x11rb::NONE).then_some(owner)
    }

    /// Whether see-through parts are really see-through, and not black.
    pub fn has_compositor(&self) -> bool {
        self.owner(self.compositor).is_some()
    }

    /// The desktop's settings for programs, if it shares them.
    pub fn settings(&self) -> Option<Vec<u8>> {
        self.bytes(self.owner(self.settings)?, self.atoms._XSETTINGS_SETTINGS)
    }

    /// The size of all screens together.
    pub fn size(&self) -> (i32, i32) {
        let now = self.connection.get_geometry(self.root).ok().and_then(|cookie| cookie.reply().ok());
        now.map_or(self.size, |now| (now.width.into(), now.height.into()))
    }

    pub fn screen(self: &Arc<Self>) -> Screen {
        Screen::main(self.clone())
    }

    /// Puts a window above all others.
    pub fn raise(&self, window: Window) {
        let _ = self.connection.configure_window(window, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
        let _ = self.connection.flush();
    }

    /// Sends all clicks to a window, also those beside it.
    pub fn take_mouse(&self, window: Window) {
        let events = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        let (now, mode) = (x11rb::CURRENT_TIME, GrabMode::ASYNC);
        let cookie = self.connection.grab_pointer(true, window, events, mode, mode, x11rb::NONE, x11rb::NONE, now);
        // If another program has it, a click beside the window goes there.
        let _ = cookie.map(|cookie| cookie.reply());
    }

    pub fn release_mouse(&self) {
        let _ = self.connection.ungrab_pointer(x11rb::CURRENT_TIME);
        let _ = self.connection.flush();
    }
}
