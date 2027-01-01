use super::identity_linux::{describe, of_process, starts, Known};
use super::path::file_name;
use super::system::{FLATPAK, LAUNCHERS, SNAP};
use super::Part;
use crate::platform::processes::{self, Identity, Process};
use crate::platform::sockets::{OfDesktop, Sockets};
use crate::platform::{desktop_file, paths, sound, windows};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// How often to see whether the user has added or removed a program.
const MENU_AGE: Duration = Duration::from_secs(60);

/// Finds out what runs. Remembers what can't change, since asking for that takes the longest.
#[derive(Default)]
pub struct Scanner {
    traits: HashMap<Identity, Traits>,
    menu: Vec<Known>,
    menu_read: Option<Instant>,
    sockets: Option<Sockets>,
    last: Option<Last>,
    /// Nobody keeps a list of the programs that show files from elsewhere here.
    pub synced: Vec<String>,
}

#[derive(Clone, Default)]
struct Traits {
    /// The one that it runs. A new process still has that of the one that started it.
    file: Option<String>,
    path: Option<String>,
    name: String,
    entry: String,
    /// Whether the menu has it, or the user has put it on this PC without the help of it.
    is_known: bool,
    is_on_wayland: bool,
}

/// The totals of an earlier scan, to see what was used since.
struct Last {
    at: Instant,
    totals: HashMap<Identity, (u64, u64)>,
}

/// The numbers of the processes that have windows of a kind.
#[derive(Default)]
struct WithWindows {
    on_screen: HashSet<u32>,
    on_taskbar: HashSet<u32>,
}

impl WithWindows {
    fn look() -> Self {
        let mut with = WithWindows::default();
        for window in windows::all() {
            if window.is_on_screen() {
                with.on_screen.insert(window.process());
            }
            if window.is_on_taskbar() {
                with.on_taskbar.insert(window.process());
            }
        }
        with
    }
}

impl Scanner {
    /// What each process used since the last scan is only known from the second one on.
    pub fn scan(&mut self) -> Vec<Part> {
        if self.menu_read.is_none_or(|at| at.elapsed() >= MENU_AGE) {
            self.menu = desktop_file::all().into_iter().filter_map(Known::new).collect();
            self.menu_read = Some(Instant::now());
            self.sockets = Sockets::open();
        }
        let all = processes::list();
        let own = std::process::id();
        let with_windows = WithWindows::look();
        let with_sound = sound::active();
        let of_desktop = self.sockets.as_ref().map(Sockets::of_desktop);
        let clipboard = windows::clipboard_owner();
        let mut parts = Vec::with_capacity(all.len());
        for process in &all {
            let number = process.id.number;
            let (cores, traffic) = self.last.as_ref().map_or((0.0, 0.0), |last| last.used_since(process));
            let traits = if process.is_own_user {
                self.traits_of(process, &all, of_desktop.as_ref())
            } else {
                Traits::default()
            };
            let on_taskbar = with_windows.on_taskbar.contains(&number);
            parts.push(Part {
                id: process.id,
                parent: process.parent,
                is_service: !process.is_own_user,
                path: traits.path,
                description: traits.name,
                maker: traits.entry,
                is_own: number == own || process.parent == own,
                memory: process.memory,
                cores,
                traffic,
                // Something with windows and an entry in the menu of its own has a button, too.
                on_taskbar: on_taskbar || traits.is_on_wayland && traits.is_known,
                on_screen: with_windows.on_screen.contains(&number),
                hides_windows: traits.is_on_wayland,
                // Within a sandbox, it only knows its number there.
                has_sound: with_sound.contains(&process.inner_number.unwrap_or(number)),
                owns_clipboard: clipboard == Some(number),
                is_unknown: !on_taskbar && !traits.is_known,
                has_terminal: process.has_terminal,
                ..Default::default()
            });
        }
        // Linux counts in hundredths of a second, too coarse for a short time.
        const LONG_ENOUGH: Duration = Duration::from_secs(1);
        if self.last.as_ref().is_none_or(|last| last.at.elapsed() >= LONG_ENOUGH) {
            let totals = all.iter().map(|process| (process.id, (process.busy_time, process.traffic))).collect();
            self.last = Some(Last { at: Instant::now(), totals });
        }
        mark_critical(&mut parts);
        let running: HashSet<_> = all.iter().map(|process| process.id).collect();
        self.traits.retain(|id, _| running.contains(id));
        parts
    }

    fn traits_of(&mut self, process: &Process, all: &[Process], of_desktop: Option<&OfDesktop>) -> Traits {
        let id = process.id;
        let file = processes::file(id.number);
        if self.traits.get(&id).is_none_or(|traits| traits.file != file) {
            let path = of_process(id.number).or_else(|| hidden(process, all));
            let traits = path.map_or_else(Traits::default, |path| self.describe(path));
            self.traits.insert(id, Traits { file, ..traits });
        }
        let traits = self.traits.entry(id).or_default();
        // It can still open its first window.
        if !traits.is_on_wayland {
            traits.is_on_wayland = self
                .sockets
                .as_ref()
                .zip(of_desktop)
                .is_some_and(|(sockets, of_desktop)| sockets.is_on_wayland(id.number, of_desktop));
        }
        traits.clone()
    }

    fn describe(&self, path: String) -> Traits {
        let entry = describe(&self.menu, &path);
        let name = entry.map(|known| known.file.name.clone()).unwrap_or_default();
        let id = entry.and_then(|known| known.file.path.file_stem()).map(|name| name.to_string_lossy().into_owned());
        // Helpers have entries too, which are not in the menu.
        let is_helper = || self.menu.iter().any(|known| !known.file.is_in_menu && starts(&known.start, &path));
        let is_known = entry.is_some() || is_from_user(&path) && !is_helper();
        Traits { path: Some(path), name, entry: id.unwrap_or_default(), is_known, ..Default::default() }
    }
}

/// Without what has started the desktop, such as "~/.xinitrc", the user would be signed out. And
/// what has started Zervitor could take it along.
fn mark_critical(parts: &mut [Part]) {
    let is_desktop = |part: &Part| part.path.as_deref().is_some_and(|path| LAUNCHERS.contains(&file_name(path)));
    let places: HashMap<u32, usize> = parts.iter().enumerate().map(|(place, part)| (part.id.number, place)).collect();
    let needed: Vec<u32> =
        parts.iter().filter(|part| part.is_own || is_desktop(part)).map(|part| part.parent).collect();
    for mut number in needed {
        while let Some(part) = places.get(&number).map(|place| &mut parts[*place]).filter(|part| !part.critical) {
            part.critical = true;
            number = part.parent;
        }
    }
}

/// Whether the user has put it there, and not the system.
fn is_from_user(path: &str) -> bool {
    let is_at_home = || paths::home().is_some_and(|home| std::path::Path::new(path).starts_with(home));
    ["/opt/", "/wine/", FLATPAK, SNAP].iter().any(|place| path.starts_with(place)) || is_at_home()
}

/// What starts everything for the user can have a right that hides its file from them. Without
/// its name, all that it has started would look like one program that nobody knows.
fn user_manager(command: &[String], parent: u32) -> Option<String> {
    const FIRST_PROCESS: u32 = 1;
    command.first().filter(|file| parent == FIRST_PROCESS && file_name(file) == "systemd").cloned()
}

/// The parts of a browser that show pages hide their file, even from their own user. They are
/// what has started them. Anything else that hides it has a reason to be left alone.
fn hidden(process: &Process, all: &[Process]) -> Option<String> {
    let command = processes::arguments(process.id.number);
    if let Some(path) = user_manager(&command, process.parent) {
        return Some(path);
    }
    if !command.iter().skip(1).any(|word| word.starts_with("--type=")) {
        return None;
    }
    let mut parent = process.parent;
    for _ in 0..8 {
        if let Some(path) = of_process(parent) {
            return Some(path);
        }
        parent = all.iter().find(|process| process.id.number == parent)?.parent;
    }
    None
}

impl Last {
    /// Processor cores and bytes a second.
    fn used_since(&self, process: &Process) -> (f64, f64) {
        const STEPS_PER_SECOND: f64 = 1e7;
        let seconds = self.at.elapsed().as_secs_f64();
        // Something new has done all of its work since then.
        let (busy_time, traffic) = self.totals.get(&process.id).copied().unwrap_or_default();
        let busy = process.busy_time.saturating_sub(busy_time) as f64 / STEPS_PER_SECOND;
        (busy / seconds, process.traffic.saturating_sub(traffic) as f64 / seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_starts_the_programs_is_known_without_its_file() {
        let manager = ["/usr/lib/systemd/systemd".to_string(), "--user".to_string()];
        assert_eq!(user_manager(&manager, 1).as_deref(), Some("/usr/lib/systemd/systemd"));
        assert_eq!(user_manager(&manager, 700), None);
        assert_eq!(user_manager(&["/home/me/other".to_string()], 1), None);
        assert_eq!(user_manager(&[], 1), None);
    }

    #[test]
    fn whatever_started_the_desktop_is_critical() {
        let part = |number, parent, path: &str| {
            let id = Identity { number, started: 0 };
            Part { id, parent, path: Some(path.into()), ..Default::default() }
        };
        let mut parts = [
            part(1, 0, "/usr/lib/systemd/systemd"),
            part(2, 1, "/home/me/.xinitrc"),
            part(3, 2, "/usr/bin/openbox"),
            part(4, 2, "/opt/chat/chat"),
            part(5, 4, "/opt/chat/helper"),
            Part { is_own: true, ..part(6, 5, "/home/me/zervitor") },
        ];
        mark_critical(&mut parts[..5]);
        assert_eq!(parts.each_ref().map(|part| part.critical), [true, true, false, false, false, false]);
        mark_critical(&mut parts);
        assert_eq!(parts.each_ref().map(|part| part.critical), [true, true, false, true, true, false]);
    }
}
