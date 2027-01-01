//! D-Bus, over which programs and the desktop talk to each other. Only what the icon by the
//! clock needs: https://dbus.freedesktop.org/doc/dbus-specification.html

use super::paths;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

const DESKTOP_BUS: &str = "org.freedesktop.DBus";

/// Far more than anyone has to say to this program.
const LONGEST: usize = 1 << 20;

/// What a message is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Call = 1,
    Answer = 2,
    Error = 3,
    Signal = 4,
}

/// Something that another program has sent.
#[derive(Clone, Debug, Default)]
pub struct Message {
    /// `None` for kinds that are not known yet.
    pub kind: Option<Kind>,
    pub path: String,
    pub interface: String,
    /// The name of what is called, or of the signal.
    pub member: String,
    pub sender: String,
    signature: String,
    number: u32,
    wants_no_answer: bool,
    body: Vec<u8>,
}

impl Message {
    /// What came with it, if that has these types.
    pub fn body(&self, signature: &str) -> Option<Reader<'_>> {
        (self.signature == signature).then_some(Reader::new(&self.body))
    }
}

/// The side of the connection that sends. Any thread can use it.
pub struct Bus {
    stream: Mutex<UnixStream>,
    last_number: AtomicU32,
}

/// The side that receives.
pub struct Inbox(UnixStream);

/// The one of the desktop that the user has signed in to.
pub fn connect() -> Result<(Bus, Inbox)> {
    let mut stream = open()?;
    let user = rustix::process::getuid().as_raw().to_string();
    let user: String = user.bytes().map(|digit| format!("{digit:02x}")).collect();
    stream.write_all(format!("\0AUTH EXTERNAL {user}\r\n").as_bytes())?;
    if !line(&mut stream)?.starts_with("OK ") {
        return Err(ErrorKind::PermissionDenied.into());
    }
    stream.write_all(b"BEGIN\r\n")?;
    let bus = Bus { stream: Mutex::new(stream.try_clone()?), last_number: AtomicU32::new(0) };
    bus.ask_bus("Hello", "", |_| {})?;
    Ok((bus, Inbox(stream)))
}

fn open() -> Result<UnixStream> {
    let addresses = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default();
    for address in addresses.split(';') {
        let Some(facts) = address.strip_prefix("unix:") else { continue };
        for (name, value) in facts.split(',').filter_map(|fact| fact.split_once('=')) {
            match name {
                "path" => return UnixStream::connect(unescaped(value)),
                "abstract" => return UnixStream::connect_addr(&SocketAddr::from_abstract_name(unescaped(value))?),
                _ => {}
            }
        }
    }
    UnixStream::connect(paths::runtime().ok_or(ErrorKind::NotFound)?.join("bus"))
}

/// Unusual letters in an address are written as "%20".
fn unescaped(value: &str) -> String {
    let mut parts = value.split('%');
    let first = parts.next().unwrap_or_default().as_bytes().to_vec();
    let bytes = parts.fold(first, |mut bytes, part| {
        let code = part.get(..2).and_then(|code| u8::from_str_radix(code, 16).ok());
        bytes.extend(code);
        bytes.extend(part.bytes().skip(2));
        bytes
    });
    String::from_utf8_lossy(&bytes).into_owned()
}

/// One byte at a time, since what follows belongs to someone else.
fn line(stream: &mut UnixStream) -> Result<String> {
    let mut line = String::new();
    let mut byte = [0];
    while !line.ends_with("\r\n") && line.len() < 1000 {
        stream.read_exact(&mut byte)?;
        line.push(char::from(byte[0]));
    }
    Ok(line)
}

impl Bus {
    /// Calls something in another program. Nobody waits for the answer.
    pub fn call(
        &self,
        (to, path, interface, member): (&str, &str, &str, &str),
        signature: &str,
        fill: impl FnOnce(&mut Writer),
    ) -> Result<()> {
        let to = Some(to);
        self.send(Head { kind: Kind::Call, to, path, interface, member, signature, answer_to: None }, fill)
    }

    fn ask_bus(&self, member: &str, signature: &str, fill: impl FnOnce(&mut Writer)) -> Result<()> {
        self.call((DESKTOP_BUS, "/org/freedesktop/DBus", DESKTOP_BUS, member), signature, fill)
    }

    /// The name under which others find this program.
    pub fn take_name(&self, name: &str) -> Result<()> {
        const DO_NOT_QUEUE: u32 = 4;
        self.ask_bus("RequestName", "su", |body| {
            body.text(name);
            body.number(DO_NOT_QUEUE);
        })
    }

    /// Sends the signal `NameOwnerChanged` whenever the program with this name starts or ends.
    pub fn watch_name(&self, name: &str) -> Result<()> {
        let rule = format!("type='signal',sender='{DESKTOP_BUS}',member='NameOwnerChanged',arg0='{name}'");
        self.ask_bus("AddMatch", "s", |body| body.text(&rule))
    }

    pub fn signal(
        &self,
        (path, interface, member): (&str, &str, &str),
        signature: &str,
        fill: impl FnOnce(&mut Writer),
    ) -> Result<()> {
        self.send(Head { kind: Kind::Signal, to: None, path, interface, member, signature, answer_to: None }, fill)
    }

    pub fn answer(&self, call: &Message, signature: &str, fill: impl FnOnce(&mut Writer)) -> Result<()> {
        self.answer_with(Kind::Answer, "", call, signature, fill)
    }

    /// Tells the caller that there is no such thing here.
    pub fn refuse(&self, call: &Message) -> Result<()> {
        const UNKNOWN: &str = "org.freedesktop.DBus.Error.UnknownMethod";
        self.answer_with(Kind::Error, UNKNOWN, call, "s", |body| body.text("Zervitor does not have this."))
    }

    fn answer_with(
        &self,
        kind: Kind,
        error: &str,
        call: &Message,
        signature: &str,
        fill: impl FnOnce(&mut Writer),
    ) -> Result<()> {
        if call.wants_no_answer {
            return Ok(());
        }
        let (to, answer_to) = (Some(call.sender.as_str()), Some(call.number));
        self.send(Head { kind, to, path: "", interface: "", member: error, signature, answer_to }, fill)
    }

    fn send(&self, head: Head, fill: impl FnOnce(&mut Writer)) -> Result<()> {
        let number = self.last_number.fetch_add(1, Ordering::Relaxed) + 1;
        let message = head.message(number, fill);
        self.stream.lock().unwrap_or_else(PoisonError::into_inner).write_all(&message)
    }
}

struct Head<'a> {
    kind: Kind,
    to: Option<&'a str>,
    path: &'a str,
    interface: &'a str,
    /// For an error, its name.
    member: &'a str,
    signature: &'a str,
    answer_to: Option<u32>,
}

/// The numbers of the facts at the beginning of a message.
mod fact {
    pub const PATH: u8 = 1;
    pub const INTERFACE: u8 = 2;
    pub const MEMBER: u8 = 3;
    pub const ERROR: u8 = 4;
    pub const ANSWER_TO: u8 = 5;
    pub const TO: u8 = 6;
    pub const SENDER: u8 = 7;
    pub const SIGNATURE: u8 = 8;
}

const NO_ANSWER: u8 = 1;
/// Talking to a program should not start it.
const NO_START: u8 = 2;

impl Head<'_> {
    fn message(&self, number: u32, fill: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut body = Writer::default();
        fill(&mut body);
        let mut all = Writer::default();
        // The answers to the calls that this program makes don't change what it does.
        let flags = if self.kind == Kind::Call { NO_START } else { NO_ANSWER };
        all.0.extend([b'l', self.kind as u8, flags, 1]);
        all.number(body.0.len() as u32);
        all.number(number);
        all.list(8, |facts| {
            let member = if self.kind == Kind::Error { fact::ERROR } else { fact::MEMBER };
            let texts = [
                (fact::PATH, "o", self.path),
                (fact::INTERFACE, "s", self.interface),
                (member, "s", self.member),
                (fact::TO, "s", self.to.unwrap_or_default()),
            ];
            for (code, kind, text) in texts.into_iter().filter(|(.., text)| !text.is_empty()) {
                facts.record();
                facts.0.push(code);
                facts.any(kind, |fact| fact.text(text));
            }
            if let Some(number) = self.answer_to {
                facts.record();
                facts.0.push(fact::ANSWER_TO);
                facts.any("u", |fact| fact.number(number));
            }
            if !self.signature.is_empty() {
                facts.record();
                facts.0.push(fact::SIGNATURE);
                facts.any("g", |fact| fact.signature(self.signature));
            }
        });
        all.record();
        all.0.extend(body.0);
        all.0
    }
}

impl Inbox {
    /// Waits for the next message. An error means that the connection is gone.
    pub fn wait(&mut self) -> Result<Message> {
        let broken = || Error::from(ErrorKind::InvalidData);
        let mut start = [0; 16];
        self.0.read_exact(&mut start)?;
        // Everyone on a PC writes numbers in the order of its processor, and so does this.
        if start[0] != b'l' {
            return Err(broken());
        }
        let number = |at: usize| u32::from_le_bytes([start[at], start[at + 1], start[at + 2], start[at + 3]]);
        let (body_length, facts_length) = (number(4) as usize, number(12) as usize);
        if body_length > LONGEST || facts_length > LONGEST {
            return Err(broken());
        }
        let mut facts = start.to_vec();
        facts.resize((start.len() + facts_length).next_multiple_of(8), 0);
        self.0.read_exact(&mut facts[start.len()..])?;
        let mut message = Message { number: number(8), wants_no_answer: start[2] & NO_ANSWER != 0, ..read(&facts) };
        message.kind =
            [Kind::Call, Kind::Answer, Kind::Error, Kind::Signal].into_iter().find(|it| *it as u8 == start[1]);
        message.body.resize(body_length, 0);
        self.0.read_exact(&mut message.body)?;
        Ok(message)
    }
}

/// The facts at the beginning, which are behind the first 12 bytes.
fn read(start: &[u8]) -> Message {
    let mut message = Message::default();
    let mut reader = Reader { bytes: start, at: 12 };
    let _ = reader.list(8, |facts| {
        facts.align(8)?;
        let code = facts.byte()?;
        let kind = facts.signature()?;
        let slot = match code {
            fact::PATH => &mut message.path,
            fact::INTERFACE => &mut message.interface,
            fact::MEMBER => &mut message.member,
            fact::SENDER => &mut message.sender,
            fact::SIGNATURE => &mut message.signature,
            _ => return facts.skip(kind),
        };
        *slot = if kind == "g" { facts.signature()? } else { facts.text()? }.into();
        Some(())
    });
    message
}

/// Puts values one behind the other, each at a multiple of its size.
#[derive(Default)]
pub struct Writer(Vec<u8>);

impl Writer {
    fn align(&mut self, size: usize) {
        self.0.resize(self.0.len().next_multiple_of(size), 0);
    }

    pub fn number(&mut self, number: u32) {
        self.align(4);
        self.0.extend(number.to_le_bytes());
    }

    pub fn signed(&mut self, number: i32) {
        self.number(number as u32);
    }

    pub fn flag(&mut self, is_true: bool) {
        self.number(is_true.into());
    }

    /// Also for paths.
    pub fn text(&mut self, text: &str) {
        self.number(text.len() as u32);
        self.0.extend(text.as_bytes());
        self.0.push(0);
    }

    pub fn signature(&mut self, signature: &str) {
        self.0.push(signature.len() as u8);
        self.0.extend(signature.as_bytes());
        self.0.push(0);
    }

    /// Call it before each record, and each pair of a name and a value.
    pub fn record(&mut self) {
        self.align(8);
    }

    /// `size` is what its items have to be a multiple of.
    pub fn list(&mut self, size: usize, fill: impl FnOnce(&mut Self)) {
        self.number(0);
        let length_at = self.0.len() - 4;
        self.align(size);
        let start = self.0.len();
        fill(self);
        let length = (self.0.len() - start) as u32;
        self.0[length_at..length_at + 4].copy_from_slice(&length.to_le_bytes());
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        self.list(1, |list| list.0.extend(bytes));
    }

    /// A value that says what type it has.
    pub fn any(&mut self, signature: &str, fill: impl FnOnce(&mut Self)) {
        self.signature(signature);
        fill(self);
    }
}

/// Reads values again. `None` means that something is not as it should be.
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Reader { bytes, at: 0 }
    }

    fn align(&mut self, size: usize) -> Option<()> {
        self.at = self.at.next_multiple_of(size);
        (self.at <= self.bytes.len()).then_some(())
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let bytes = self.bytes.get(self.at..self.at.checked_add(length)?)?;
        self.at += length;
        Some(bytes)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    pub fn number(&mut self) -> Option<u32> {
        self.align(4)?;
        self.take(4)?.try_into().ok().map(u32::from_le_bytes)
    }

    pub fn signed(&mut self) -> Option<i32> {
        self.number().map(|number| number as i32)
    }

    pub fn text(&mut self) -> Option<&'a str> {
        let length = self.number()? as usize;
        self.ended_text(length)
    }

    fn signature(&mut self) -> Option<&'a str> {
        let length = self.byte()? as usize;
        self.ended_text(length)
    }

    fn ended_text(&mut self, length: usize) -> Option<&'a str> {
        let text = std::str::from_utf8(self.take(length)?).ok()?;
        self.byte()?;
        Some(text)
    }

    pub fn record(&mut self) -> Option<()> {
        self.align(8)
    }

    /// Calls `item` until the list is at its end.
    pub fn list(&mut self, size: usize, mut item: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        let length = self.number()? as usize;
        self.align(size)?;
        let end = self.at.checked_add(length).filter(|end| *end <= self.bytes.len())?;
        while self.at < end {
            let before = self.at;
            item(self)?;
            if self.at == before {
                return None;
            }
        }
        (self.at == end).then_some(())
    }

    /// Goes past a value that can be of any type.
    pub fn skip_any(&mut self) -> Option<()> {
        let kind = self.signature()?;
        self.skip(kind)
    }

    /// Lists, records and values of any type within one don't occur where this is used.
    fn skip(&mut self, kind: &str) -> Option<()> {
        match kind {
            "y" => self.byte().map(drop),
            "n" | "q" => {
                self.align(2)?;
                self.take(2).map(drop)
            }
            "b" | "i" | "u" | "h" => self.number().map(drop),
            "x" | "t" | "d" => {
                self.align(8)?;
                self.take(8).map(drop)
            }
            "s" | "o" => self.text().map(drop),
            "g" => self.signature().map(drop),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (Bus, Inbox) {
        let (here, there) = UnixStream::pair().unwrap();
        (Bus { stream: Mutex::new(here), last_number: AtomicU32::new(0) }, Inbox(there))
    }

    #[test]
    fn a_message_arrives_as_it_was_sent() {
        let (bus, mut inbox) = pair();
        bus.call(("org.other", "/a/path", "org.Face", "Do"), "a(isvu)s", |body| {
            body.list(8, |events| {
                for (id, name) in [(1, "opened"), (7, "clicked")] {
                    events.record();
                    events.signed(id);
                    events.text(name);
                    events.any("d", |value| {
                        value.align(8);
                        value.0.extend(1.5f64.to_le_bytes());
                    });
                    events.number(99);
                }
            });
            body.text("the end");
        })
        .unwrap();
        let message = inbox.wait().unwrap();
        assert_eq!(message.kind, Some(Kind::Call));
        assert_eq!([&*message.path, &message.interface, &message.member], ["/a/path", "org.Face", "Do"]);
        assert!(message.body("s").is_none());
        let mut body = message.body("a(isvu)s").unwrap();
        let mut events = Vec::new();
        let read = body.list(8, |event| {
            event.record()?;
            events.push((event.signed()?, event.text()?.to_string()));
            event.skip_any()?;
            event.number().map(drop)
        });
        assert_eq!(read, Some(()));
        assert_eq!(events, [(1, "opened".to_string()), (7, "clicked".to_string())]);
        assert_eq!(body.text(), Some("the end"));
        assert_eq!(body.text(), None);
    }

    #[test]
    fn nonsense_does_no_harm() {
        for bytes in [&[255, 255, 255, 255][..], &[9, 0, 0, 0, b'a'], &[1, 0, 0], &[]] {
            assert_eq!(Reader::new(bytes).text(), None);
            assert_eq!(Reader::new(bytes).list(1, |_| Some(())), None);
        }
        let (bus, mut inbox) = pair();
        bus.stream.lock().unwrap().write_all(&[b'l', 1, 0, 1, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
        assert!(inbox.wait().is_err());
    }

    #[test]
    fn addresses_can_have_unusual_letters() {
        assert_eq!(unescaped("/tmp/a%20b%2dc"), "/tmp/a b-c");
        assert_eq!(unescaped("/run/user/1000/bus"), "/run/user/1000/bus");
    }
}
