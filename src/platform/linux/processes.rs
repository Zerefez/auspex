//! What runs, as the kernel lists it under /proc.

use super::sysfs;
use rustix::process::{kill_process, pidfd_open, pidfd_send_signal, Pid, PidfdFlags, Signal};
use std::collections::HashSet;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// The kernel counts time in hundredths of a second for everyone outside of it.
const TICK: u64 = 100_000;

/// The number alone is used again after the end of a process.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Identity {
    pub number: u32,
    /// In steps of 100 ns since the start of the PC.
    pub started: u64,
}

impl Identity {
    /// `None` if it has ended.
    pub fn of(number: u32) -> Option<Self> {
        Some(Stat::read(number)?.id)
    }

    pub fn is_running(self) -> bool {
        Stat::read(self.number).is_some_and(|stat| stat.id == self && !stat.has_ended())
    }
}

/// The line that says the most about a process.
#[derive(Debug, PartialEq)]
struct Stat {
    id: Identity,
    parent: u32,
    state: u8,
    terminal: i64,
    busy_time: u64,
}

impl Stat {
    fn read(number: u32) -> Option<Self> {
        Self::parse(number, &std::fs::read(format!("/proc/{number}/stat")).ok()?)
    }

    /// The name of the program comes first, and can contain anything, also brackets.
    fn parse(number: u32, text: &[u8]) -> Option<Self> {
        let after_name = text.iter().rposition(|&letter| letter == b')')? + 1;
        let text = std::str::from_utf8(&text[after_name..]).ok()?;
        let facts: Vec<&str> = text.split_whitespace().collect();
        // In the manual, the one after the name is the third.
        let fact = |place: usize| facts.get(place - 3).copied();
        let amount = |place| fact(place)?.parse::<u64>().ok();
        Some(Stat {
            id: Identity { number, started: amount(22)? * TICK },
            parent: fact(4)?.parse().ok()?,
            state: *fact(3)?.as_bytes().first()?,
            terminal: fact(7)?.parse().ok()?,
            busy_time: (amount(14)? + amount(15)?) * TICK,
        })
    }

    /// It stays in the list until whoever started it has taken note.
    fn has_ended(&self) -> bool {
        matches!(self.state, b'Z' | b'X')
    }
}

pub struct Process {
    pub id: Identity,
    pub parent: u32,
    /// Whether it belongs to the user of this program.
    pub is_own_user: bool,
    /// How long it has kept a processor busy so far, in steps of 100 ns.
    pub busy_time: u64,
    /// RAM that no other process shares and that is in no file, in bytes.
    pub memory: u64,
    /// Bytes read and written so far.
    pub traffic: u64,
    /// It was started in a terminal, whose shell notices when it stops.
    pub has_terminal: bool,
    /// Its number as it sees it itself, in a sandbox with numbers of its own.
    pub inner_number: Option<u32>,
}

/// What the file "status" says. Unlike the others, everyone may read it.
#[derive(Debug, Default, PartialEq)]
struct Status {
    user: Option<u32>,
    memory: u64,
    inner_number: Option<u32>,
}

impl Status {
    fn parse(text: &str) -> Self {
        let mut status = Status::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once(':')) {
            let mut words = value.split_whitespace();
            match name {
                // The second one counts: a program can run as someone else than who started it.
                "Uid" => status.user = words.nth(1).and_then(|user| user.parse().ok()),
                "RssAnon" => status.memory = words.next().and_then(|size| size.parse().ok()).unwrap_or(0) * 1024,
                "NSpid" => status.inner_number = words.skip(1).last().and_then(|number| number.parse().ok()),
                _ => {}
            }
        }
        status
    }
}

/// All processes, those of others with little more than their number.
pub fn list() -> Vec<Process> {
    let own_user = rustix::process::geteuid().as_raw();
    let numbers = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    let numbers = numbers.filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok());
    let describe = |number| {
        let stat = Stat::read(number).filter(|stat| !stat.has_ended())?;
        let status = Status::parse(&sysfs::text(format!("/proc/{number}/status"))?);
        let is_own_user = status.user == Some(own_user);
        Some(Process {
            id: stat.id,
            parent: stat.parent,
            is_own_user,
            busy_time: stat.busy_time,
            memory: status.memory,
            traffic: is_own_user.then(|| traffic(number)).flatten().unwrap_or(0),
            has_terminal: stat.terminal != 0,
            inner_number: status.inner_number,
        })
    };
    numbers.filter_map(describe).collect()
}

fn traffic(number: u32) -> Option<u64> {
    let text = sysfs::text(format!("/proc/{number}/io"))?;
    let of = |name| text.lines().find_map(|line| line.strip_prefix(name)?.trim().parse::<u64>().ok());
    Some(of("rchar:")? + of("wchar:")?)
}

/// The file that a process runs. `None` if the process hides it, as those with secrets do.
pub fn file(number: u32) -> Option<String> {
    const NOTE: &str = " (deleted)";
    let path = std::fs::read_link(format!("/proc/{number}/exe")).ok()?.into_os_string().into_string().ok()?;
    // After an update, the old one still runs.
    Some(path.strip_suffix(NOTE).unwrap_or(&path).into())
}

/// What it was started with, its own name first.
pub fn arguments(number: u32) -> Vec<String> {
    texts(format!("/proc/{number}/cmdline"))
}

pub fn variable(number: u32, name: &str) -> Option<String> {
    let all = texts(format!("/proc/{number}/environ"));
    all.iter().find_map(|text| text.strip_prefix(name)?.strip_prefix('=').map(String::from))
}

fn texts(file: String) -> Vec<String> {
    let text = std::fs::read(file).unwrap_or_default();
    let text = text.strip_suffix(&[0]).unwrap_or(&text);
    if text.is_empty() {
        return Vec::new();
    }
    text.split(|&letter| letter == 0).map(|text| String::from_utf8_lossy(text).into_owned()).collect()
}

pub fn folder(number: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{number}/cwd")).ok()
}

/// The group that systemd or the desktop has put it into, such as
/// "/user.slice/user-1000.slice/user@1000.service/app.slice/app-gnome-firefox-1234.scope".
pub fn group(number: u32) -> Option<String> {
    let text = sysfs::text(format!("/proc/{number}/cgroup"))?;
    text.lines().find_map(|line| line.strip_prefix("0::")).map(String::from)
}

/// The numbers under /proc/<number>/fd that stand for sockets.
pub fn sockets(number: u32) -> Vec<u32> {
    let files = std::fs::read_dir(format!("/proc/{number}/fd")).into_iter().flatten().flatten();
    let socket = |file: std::fs::DirEntry| {
        let target = std::fs::read_link(file.path()).ok()?;
        let inner = target.as_os_str().as_bytes().strip_prefix(b"socket:[")?.strip_suffix(b"]")?;
        std::str::from_utf8(inner).ok()?.parse().ok()
    };
    files.filter_map(socket).collect()
}

/// A process that is really the one that is meant, even if it ends and its number is used again.
pub struct Handle(OwnedFd);

pub fn open(id: Identity) -> Option<Handle> {
    let number = Pid::from_raw(i32::try_from(id.number).ok()?)?;
    let handle = Handle(pidfd_open(number, PidfdFlags::empty()).ok()?);
    // The number could have been used again before, but not any more from here on.
    (Identity::of(id.number) == Some(id)).then_some(handle)
}

impl Handle {
    /// Whether the signal was sent.
    pub fn send(&self, signal: Signal) -> bool {
        pidfd_send_signal(&self.0, signal).is_ok()
    }
}

/// For when a handle can't be had: better to wake the wrong one than to leave one asleep.
pub fn wake(id: Identity) {
    if Identity::of(id.number) == Some(id) {
        if let Some(number) = i32::try_from(id.number).ok().and_then(Pid::from_raw) {
            let _ = kill_process(number, Signal::CONT);
        }
    }
}

/// Moves what these processes have in the RAM to the disk, if the PC has room for it there.
/// Linux only does that for whole groups, so those that share theirs with others keep it. Most
/// desktops with systemd give each program its own. Takes a while.
pub fn trim_memory_of(processes: &[u32]) {
    const GROUPS: &str = "/sys/fs/cgroup";
    let mut groups: Vec<String> = processes.iter().filter_map(|number| group(*number)).collect();
    groups.sort_unstable();
    groups.dedup();
    for group in groups {
        let folder = Path::new(GROUPS).join(group.trim_start_matches('/'));
        let inside = inside(&folder);
        if inside.is_empty() || !inside.iter().all(|number| processes.contains(number)) {
            continue;
        }
        if let Some(size) = sysfs::text(folder.join("memory.current")) {
            // It fails if not all of it can go, but has moved the rest then.
            let _ = std::fs::write(folder.join("memory.reclaim"), size);
        }
    }
}

/// The processes in a group and in the groups within.
fn inside(group: &Path) -> HashSet<u32> {
    let text = sysfs::text(group.join("cgroup.procs")).unwrap_or_default();
    let mut found: HashSet<u32> = text.lines().filter_map(|number| number.parse().ok()).collect();
    for (_, path) in sysfs::folder(group).into_iter().filter(|(_, path)| path.is_dir()) {
        found.extend(self::inside(&path));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_brackets_does_not_confuse_the_rest() {
        let text = b"42 (a) S 1 (b) T 7 42 42 34816 42 4194304 1 0 0 0 250 50 0 0 20 0 1 0 1000 8 9";
        let expected = Stat {
            id: Identity { number: 42, started: 1000 * TICK },
            parent: 7,
            state: b'T',
            terminal: 34816,
            busy_time: 300 * TICK,
        };
        assert_eq!(Stat::parse(42, text), Some(expected));
        assert_eq!(Stat::parse(42, b"42 (cut off) S 1"), None);
    }

    #[test]
    fn a_process_in_a_sandbox_has_two_numbers() {
        let text = "Name:\tx\nUid:\t0\t1000\t1000\t1000\nRssAnon:\t    2048 kB\nNSpid:\t812\t3\n";
        assert_eq!(Status::parse(text), Status { user: Some(1000), memory: 2 << 20, inner_number: Some(3) });
        assert_eq!(Status::parse("NSpid:\t812\n").inner_number, None);
    }

    #[test]
    fn this_program_is_in_the_list() {
        let all = list();
        let own = all.iter().find(|process| process.id.number == std::process::id()).expect("it runs");
        assert!(own.is_own_user && own.memory > 0 && own.id.is_running());
        assert_eq!(file(own.id.number).map(PathBuf::from), std::env::current_exe().ok());
        assert_eq!(arguments(own.id.number).len(), std::env::args().count());
        let other = Identity { started: own.id.started + 1, ..own.id };
        assert!(open(own.id).is_some() && open(other).is_none() && !other.is_running());
    }
}
