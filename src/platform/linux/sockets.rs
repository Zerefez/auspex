//! What waits in the sockets of other processes. That is how to find out that someone wants
//! something from a program that is paused: it can't answer, and on Wayland nobody else is told
//! which window the user goes to.

use super::processes;
use rustix::net::sockopt::socket_peercred;
use rustix::net::{netlink, recv, send, socket_with, AddressFamily, RecvFlags, SendFlags, SocketFlags, SocketType};
use std::collections::HashSet;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

/// The question for one socket, and the parts of the answer, as in linux/unix_diag.h.
mod ask {
    pub const BY_FAMILY: u16 = 20;
    pub const IS_QUESTION: u16 = 1;
    pub const UNIX: u8 = 1;
    pub const ANY: u32 = u32::MAX;
    pub const NAME: u16 = 0;
    pub const PEER: u16 = 2;
    pub const WAITING: u16 = 4;
    /// Name, peer and how much waits.
    pub const ALL_OF_THEM: u32 = 1 << 0 | 1 << 2 | 1 << 4;
    pub const LISTENS: u8 = 10;
    /// Before the parts of an answer.
    pub const HEAD: usize = 16 + 16;
}

/// Asks the kernel about sockets.
pub struct Sockets {
    kernel: OwnedFd,
    /// The process that shows the windows on Wayland.
    desktop: Option<u32>,
}

/// The sockets of the desktop itself, at one moment.
pub struct OfDesktop(HashSet<u32>);

#[derive(Debug, Default, PartialEq)]
struct Socket {
    listens: bool,
    name: String,
    peer: Option<u32>,
    /// Bytes to read, or calls to answer if it listens.
    waiting: u32,
}

impl Sockets {
    /// `None` if this kernel does not tell.
    pub fn open() -> Option<Self> {
        let flags = SocketFlags::CLOEXEC;
        let socket = socket_with(AddressFamily::NETLINK, SocketType::RAW, flags, Some(netlink::SOCK_DIAG)).ok()?;
        let sockets = Sockets { kernel: socket, desktop: desktop() };
        // Some are built without this. A socket of our own shows whether it works.
        let (own, _other) = UnixStream::pair().ok()?;
        let own = std::fs::metadata(format!("/proc/self/fd/{}", std::os::fd::AsRawFd::as_raw_fd(&own))).ok()?;
        sockets.look(std::os::unix::fs::MetadataExt::ino(&own) as u32)?;
        Some(sockets)
    }

    fn look(&self, number: u32) -> Option<Socket> {
        let mut question = Vec::with_capacity(40);
        question.extend(40u32.to_ne_bytes());
        question.extend(ask::BY_FAMILY.to_ne_bytes());
        question.extend(ask::IS_QUESTION.to_ne_bytes());
        question.extend([number, 0].map(u32::to_ne_bytes).as_flattened());
        question.extend([ask::UNIX, 0, 0, 0]);
        question.extend([ask::ANY, number, ask::ALL_OF_THEM, ask::ANY, ask::ANY].map(u32::to_ne_bytes).as_flattened());
        send(&self.kernel, &question, SendFlags::empty()).ok()?;
        let mut answer = [0u8; 1024];
        let (length, _) = recv(&self.kernel, &mut answer[..], RecvFlags::empty()).ok()?;
        Socket::parse(&answer[..length])
    }

    pub fn of_desktop(&self) -> OfDesktop {
        OfDesktop(self.desktop.map(processes::sockets).unwrap_or_default().into_iter().collect())
    }

    fn kind(&self, socket: &Socket, of_desktop: &OfDesktop) -> Kind {
        let peer = socket.peer.and_then(|number| self.look(number));
        // The name of the other end, or its own if that has none.
        let name = peer.map_or_else(|| socket.name.clone(), |peer| peer.name);
        // Gnome gives some programs, such as Files, a connection of their own, without a name.
        let is_given = name.is_empty() && socket.peer.is_some_and(|peer| of_desktop.0.contains(&peer));
        if is_given {
            Kind::Wayland
        } else {
            Kind::of(socket, &name)
        }
    }

    /// Whether this process can show windows on Wayland. What they look like is a secret there.
    pub fn is_on_wayland(&self, process: u32, of_desktop: &OfDesktop) -> bool {
        let mut sockets = processes::sockets(process).into_iter().filter_map(|number| self.look(number));
        sockets.any(|socket| self.kind(&socket, of_desktop) == Kind::Wayland)
    }
}

/// Whoever answers where programs ask for windows.
fn desktop() -> Option<u32> {
    let folder = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let desktop = UnixStream::connect(folder.join(std::env::var_os("WAYLAND_DISPLAY")?)).ok()?;
    u32::try_from(socket_peercred(&desktop).ok()?.pid.as_raw_nonzero().get()).ok()
}

impl Socket {
    fn parse(answer: &[u8]) -> Option<Self> {
        let short = |at: usize| Some(u16::from_ne_bytes(answer.get(at..at + 2)?.try_into().ok()?));
        let long = |at: usize| Some(u32::from_ne_bytes(answer.get(at..at + 4)?.try_into().ok()?));
        if short(4)? != ask::BY_FAMILY {
            return None;
        }
        let mut socket = Socket { listens: *answer.get(18)? == ask::LISTENS, ..Default::default() };
        let mut at = ask::HEAD;
        while let (Some(length), Some(kind)) = (short(at), short(at + 2)) {
            let length = usize::from(length);
            let value = answer.get(at + 4..at + length)?;
            match kind {
                ask::NAME => {
                    // One without a file starts with a zero, and some end with one.
                    let name = String::from_utf8_lossy(value);
                    socket.name = name.trim_matches('\0').into();
                }
                ask::PEER => socket.peer = long(at + 4).filter(|peer| *peer != 0),
                ask::WAITING => socket.waiting = long(at + 4)?,
                _ => {}
            }
            at += length.next_multiple_of(4);
        }
        Some(socket)
    }
}

/// Who is at the other end of a socket, and what it means if something comes from there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The mouse is at one of its windows, or the user types there. Nothing else comes that way
    /// unless it draws, and then it can be seen.
    Wayland,
    /// A second start of it, a click on its icon by the clock, or a question from another program.
    Call,
    /// X11 tells every program about every window, and others have news for all too.
    Chatter,
}

impl Kind {
    fn of(socket: &Socket, name: &str) -> Self {
        let has = |part| name.contains(part);
        if socket.listens {
            Kind::Call
        } else if has("wayland") {
            Kind::Wayland
        } else if has("bus") && !has("system_bus") && !has("at-spi") && !has("a11y") {
            Kind::Call
        } else {
            Kind::Chatter
        }
    }
}

/// Why to wake a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// Someone wants something from it.
    Call,
    /// So much has piled up that whoever sends it might stop waiting.
    PileUp,
}

/// The sockets of a program that is paused.
pub struct Mailboxes {
    sockets: Sockets,
    boxes: Vec<(u32, Kind)>,
}

impl Mailboxes {
    pub fn of(processes: impl IntoIterator<Item = u32>) -> Option<Self> {
        let sockets = Sockets::open()?;
        let mut numbers: Vec<u32> = processes.into_iter().flat_map(processes::sockets).collect();
        // Some are shared.
        numbers.sort_unstable();
        numbers.dedup();
        let of_desktop = sockets.of_desktop();
        let describe = |number: u32| {
            let socket = sockets.look(number)?;
            Some((number, sockets.kind(&socket, &of_desktop)))
        };
        let boxes = numbers.into_iter().filter_map(describe).collect();
        Some(Mailboxes { sockets, boxes })
    }

    pub fn news(&self) -> Option<News> {
        /// Less than what fits into any socket.
        const A_LOT: u32 = 1 << 16;
        let mut has_piled_up = false;
        for (number, kind) in &self.boxes {
            let waiting = self.sockets.look(*number).map_or(0, |socket| socket.waiting);
            match kind {
                Kind::Wayland | Kind::Call if waiting > 0 => return Some(News::Call),
                _ => has_piled_up |= waiting >= A_LOT,
            }
        }
        has_piled_up.then_some(News::PileUp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::net::UnixListener;

    #[test]
    fn the_name_tells_what_it_is_for() {
        let of = |name| Kind::of(&Socket::default(), name);
        assert_eq!(of("/run/user/1000/wayland-0"), Kind::Wayland);
        for call in ["/run/user/1000/bus", "/tmp/dbus-O7P2HCY5Dz", "/run/user/1000/.dbus-proxy/session-bus-proxy-X1"] {
            assert_eq!(of(call), Kind::Call, "{call}");
        }
        for chatter in ["/tmp/.X11-unix/X0", "/run/user/1000/at-spi/bus_0", "/run/dbus/system_bus_socket", ""] {
            assert_eq!(of(chatter), Kind::Chatter, "{chatter}");
        }
        assert_eq!(Kind::of(&Socket { listens: true, ..Default::default() }, "/tmp/x"), Kind::Call);
    }

    #[test]
    fn a_connection_without_a_name_is_for_windows_if_the_desktop_has_the_other_end() {
        let (program, desktop) = UnixStream::pair().unwrap();
        let number = |socket: &UnixStream| {
            let file = format!("/proc/self/fd/{}", std::os::fd::AsRawFd::as_raw_fd(socket));
            std::fs::metadata(file).unwrap().ino() as u32
        };
        let sockets = Sockets::open().unwrap();
        let socket = sockets.look(number(&program)).unwrap();
        assert_eq!(sockets.kind(&socket, &OfDesktop([number(&desktop)].into())), Kind::Wayland);
        assert_eq!(sockets.kind(&socket, &OfDesktop([number(&program)].into())), Kind::Chatter);
    }

    #[test]
    fn what_waits_is_noticed_without_reading_it() {
        let name = format!("/tmp/zervitor-wayland-{}", std::process::id());
        let listener = UnixListener::bind(&name).unwrap();
        let mailboxes = || Mailboxes::of([std::process::id()]).unwrap();
        assert_eq!(mailboxes().news(), None);
        let mut program = UnixStream::connect(&name).unwrap();
        assert_eq!(mailboxes().news(), Some(News::Call), "nobody has answered the call yet");
        let (mut screen, _) = listener.accept().unwrap();
        let before = mailboxes();
        assert_eq!(before.news(), None);
        screen.write_all(b"click").unwrap();
        assert_eq!(before.news(), Some(News::Call));
        program.read_exact(&mut [0; 5]).unwrap();
        assert_eq!(before.news(), None);
        let sockets = Sockets::open().unwrap();
        assert!(sockets.is_on_wayland(std::process::id(), &sockets.of_desktop()));
        std::fs::remove_file(&name).unwrap();
    }
}
