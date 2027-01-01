//! What the user does at the moment, as far as Windows tells.

use super::book::Marked;
use super::nap::Nap;
use super::wake::Front;
use crate::platform::windows::{self, Window};
use crate::platform::{input, processes, screen};
use std::cell::OnceCell;
use std::collections::HashSet;

pub use input::idle_time;
pub use screen::mouse_is_down;

/// What the user is about to do. Windows goes through all of its windows to find one, so
/// this keeps what it has found.
#[derive(Default)]
pub struct Eyes {
    taskbar: Option<Window>,
    pointer: Option<(i32, i32)>,
    is_pointer_at_shell: bool,
}

impl Eyes {
    fn front(&mut self, window: Option<Window>) -> Front {
        // It is another one after File Explorer has started again.
        self.taskbar = self.taskbar.filter(|taskbar| taskbar.exists()).or_else(windows::taskbar);
        match window {
            _ if self.taskbar.is_some_and(Window::is_hanging) => Front::Hangs,
            None => Front::Nothing,
            Some(window) if window.is_hanging() => Front::Hangs,
            Some(window) if window.is_shell() => Front::Shell,
            Some(_) => Front::Program,
        }
    }

    fn is_pointer_at_shell(&mut self) -> bool {
        let pointer = input::pointer();
        if self.pointer.replace(pointer) != Some(pointer) {
            self.is_pointer_at_shell = windows::at(pointer).is_some_and(Window::is_shell);
        }
        self.is_pointer_at_shell
    }
}

/// What the eyes have seen.
pub struct Sight {
    pub front: Front,
    pub is_pointer_at_shell: bool,
    /// The process whose window is in front.
    pub in_front: Option<u32>,
}

impl Eyes {
    pub fn look(&mut self) -> Sight {
        let window = windows::in_front();
        Sight {
            front: self.front(window),
            is_pointer_at_shell: self.is_pointer_at_shell(),
            in_front: window.map(|window| window.process()),
        }
    }
}

/// Which marked programs run, and whether one is on the screen.
pub struct Glance {
    /// The processes of each, in the order of the list.
    running: Vec<Vec<u32>>,
    on_screen: OnceCell<HashSet<u32>>,
}

impl Glance {
    pub fn at(all: &[Marked]) -> Self {
        let mut files = Vec::new();
        for (place, marked) in all.iter().enumerate() {
            files.extend(marked.files.iter().map(|file| (file.as_str(), place)));
        }
        let names: Vec<_> = files.iter().map(|(name, _)| *name).collect();
        let mut running = vec![Vec::new(); all.len()];
        for (number, name) in processes::with_file_names(&names) {
            running[files[name].1].push(number);
        }
        Glance { running, on_screen: OnceCell::new() }
    }

    /// Whether a paused program was started once more, or is gone.
    pub fn is_over(&self, place: usize, nap: &Nap) -> bool {
        nap.is_over(&self.running[place])
    }

    /// Whether there is no point in pausing it now.
    pub fn is_used(&self, place: usize, marked: &Marked) -> bool {
        let own = &self.running[place];
        let on_screen = || self.on_screen.get_or_init(windows::processes_on_screen);
        // Its files are not known before the first scan.
        !marked.files.is_empty() && (own.is_empty() || own.iter().any(|process| on_screen().contains(process)))
    }
}
