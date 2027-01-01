//! The windows of other programs, as X11 knows them. On Wayland these are only those of
//! programs that still use X11.

use std::sync::OnceLock;
use x11rb::connection::Connection;
use x11rb::protocol::res::{ClientIdMask, ClientIdSpec, ConnectionExt as _};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, MapState, Window as Number,
};
use x11rb::rust_connection::RustConnection;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLOSE_WINDOW,
        _NET_CURRENT_DESKTOP,
        _NET_WM_DESKTOP,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_SKIP_TASKBAR,
    }
}

/// A connection of its own, since the one of the widget also brings its events.
struct Display {
    connection: RustConnection,
    root: Number,
    atoms: Atoms,
    /// Whether the X server itself knows who a window belongs to.
    knows_processes: bool,
}

fn display() -> Option<&'static Display> {
    static DISPLAY: OnceLock<Option<Display>> = OnceLock::new();
    let open = || {
        let (connection, number) = x11rb::connect(None).ok()?;
        let root = connection.setup().roots.get(number)?.root;
        let atoms = Atoms::new(&connection).ok()?.reply().ok()?;
        let version = connection.res_query_version(1, 2).ok().and_then(|cookie| cookie.reply().ok());
        let knows_processes = version.is_some_and(|version| (version.server_major, version.server_minor) >= (1, 2));
        Some(Display { connection, root, atoms, knows_processes })
    };
    DISPLAY.get_or_init(open).as_ref()
}

impl Display {
    fn numbers(&self, window: Number, property: Atom, kind: AtomEnum) -> Option<Vec<u32>> {
        const MOST: u32 = 4096;
        let cookie = self.connection.get_property(false, window, property, kind, 0, MOST).ok()?;
        Some(cookie.reply().ok()?.value32()?.collect())
    }

    fn number(&self, window: Number, property: Atom, kind: AtomEnum) -> Option<u32> {
        self.numbers(window, property, kind)?.first().copied()
    }

    /// What a window says about that itself can be wrong, above all from within a sandbox.
    fn process(&self, window: Number) -> Option<u32> {
        let from_server = || {
            let spec = ClientIdSpec { client: window, mask: ClientIdMask::LOCAL_CLIENT_PID };
            let ids = self.connection.res_query_client_ids(&[spec]).ok()?.reply().ok()?.ids;
            ids.first()?.value.first().copied()
        };
        let process = self.knows_processes.then(from_server).flatten();
        process
            .or_else(|| self.number(window, self.atoms._NET_WM_PID, AtomEnum::CARDINAL))
            .filter(|process| *process != 0)
    }
}

/// A window of a program, with a place on the taskbar or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    number: Number,
    process: u32,
}

/// All that the window manager looks after. Empty without X11.
pub fn all() -> Vec<Window> {
    let Some(display) = display() else { return Vec::new() };
    let list = display.numbers(display.root, display.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW).unwrap_or_default();
    list.into_iter().filter_map(|number| Some(Window { number, process: display.process(number)? })).collect()
}

/// The process whose window is in front of all others.
pub fn in_front() -> Option<u32> {
    let display = display()?;
    let window = display.number(display.root, display.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW)?;
    (window != x11rb::NONE).then(|| display.process(window)).flatten()
}

/// The process that has drawn what the mouse points at, such as an icon in the taskbar.
pub fn at_pointer() -> Option<u32> {
    /// More than any program nests.
    const DEEPEST: usize = 16;
    let display = display()?;
    let mut window = display.root;
    for _ in 0..DEEPEST {
        let inner = display.connection.query_pointer(window).ok()?.reply().ok()?.child;
        if inner == x11rb::NONE {
            break;
        }
        window = inner;
    }
    (window != display.root).then(|| display.process(window)).flatten()
}

/// The process that has to be asked for what the user copied last.
pub fn clipboard_owner() -> Option<u32> {
    let display = display()?;
    let owner = display.connection.get_selection_owner(display.atoms.CLIPBOARD).ok()?.reply().ok()?.owner;
    (owner != x11rb::NONE).then(|| display.process(owner)).flatten()
}

impl Window {
    pub fn process(self) -> u32 {
        self.process
    }

    fn has_state(self, display: &Display, state: Atom) -> bool {
        let states = display.numbers(self.number, display.atoms._NET_WM_STATE, AtomEnum::ATOM);
        states.is_some_and(|states| states.contains(&state))
    }

    /// Not minimized, and not on another desktop. Others may still cover it.
    pub fn is_on_screen(self) -> bool {
        const ALL_DESKTOPS: u32 = u32::MAX;
        let Some(display) = display() else { return false };
        let attributes = display.connection.get_window_attributes(self.number).ok().and_then(|it| it.reply().ok());
        if attributes.is_none_or(|attributes| attributes.map_state != MapState::VIEWABLE) {
            return false;
        }
        let desktop = |window, name| display.number(window, name, AtomEnum::CARDINAL);
        let own = desktop(self.number, display.atoms._NET_WM_DESKTOP);
        let is_elsewhere = own.is_some_and(|own| {
            own != ALL_DESKTOPS
                && desktop(display.root, display.atoms._NET_CURRENT_DESKTOP).is_some_and(|now| now != own)
        });
        !is_elsewhere && !self.has_state(display, display.atoms._NET_WM_STATE_HIDDEN)
    }

    pub fn is_on_taskbar(self) -> bool {
        display().is_some_and(|display| !self.has_state(display, display.atoms._NET_WM_STATE_SKIP_TASKBAR))
    }

    /// The same as a click on its cross, so the program can ask whether to save.
    pub fn close(self) {
        let Some(display) = display() else { return };
        // Now, and because the user wants it.
        let data = [x11rb::CURRENT_TIME, 2, 0, 0, 0];
        let message = ClientMessageEvent::new(32, self.number, display.atoms._NET_CLOSE_WINDOW, data);
        let to = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let _ = display.connection.send_event(false, display.root, to, message);
        let _ = display.connection.flush();
    }
}
