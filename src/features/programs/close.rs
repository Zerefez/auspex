//! Closing a program the way Windows does when it shuts down: it is asked first, and can save
//! what it has to.

use super::Part;
use crate::platform::windows::{self, Window};
use crate::platform::{process, processes, Handle};
use std::time::{Duration, Instant};

/// For saving and tidying up, once it has agreed.
const TIME_TO_END: Duration = Duration::from_secs(10);

/// The same for helpers without a window, which nobody can ask. Most end with their program.
const TIME_FOR_HELPERS: Duration = Duration::from_secs(2);

/// What came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Ended,
    /// It said no, perhaps because something is not saved.
    WantsToStay,
    /// It did not answer, or could not be ended.
    StillRuns,
}

/// Takes a while, so not for the thread that anyone waits for. `parts` start with the one that
/// started the others, which could otherwise start them again.
pub fn close(parts: &[Part], ask: bool) -> Ending {
    let mut processes = Vec::with_capacity(parts.len());
    for part in parts {
        match processes::open(part.id, processes::MAY_END).filter(|process| part.is_still(process)) {
            Some(process) => processes.push((part.id.number, process)),
            None if processes::is_running(part.id) => return Ending::StillRuns,
            None => {}
        }
    }
    let all: Vec<_> = processes.iter().map(|(_, process)| process).collect();
    let windows = windows::all().into_iter().map(|window| (window.process(), window));
    let windows: Vec<_> = windows.filter(|(number, _)| processes.iter().any(|(own, _)| own == number)).collect();
    // A program without any window has nothing to say, and nothing to save.
    if ask && !windows.is_empty() {
        if let Some(why_not) = ask_windows(&windows.iter().map(|(_, window)| *window).collect::<Vec<_>>()) {
            return why_not;
        }
        let was_asked = |number: &u32| windows.iter().any(|(asked, _)| asked == number);
        let asked = processes.iter().filter(|(number, _)| was_asked(number)).map(|(_, process)| process);
        wait_for_end(&asked.collect::<Vec<_>>(), TIME_TO_END);
        wait_for_end(&all, TIME_FOR_HELPERS);
    }
    // Windows does the same after all have answered.
    all.iter().for_each(|process| processes::end(process));
    if wait_for_end(&all, TIME_TO_END) {
        Ending::Ended
    } else {
        Ending::StillRuns
    }
}

/// Nobody ends before all have agreed. `None` if they have.
fn ask_windows(windows: &[Window]) -> Option<Ending> {
    for (asked, window) in windows.iter().enumerate() {
        let why_not = match window.can_end() {
            Some(true) => continue,
            Some(false) => Ending::WantsToStay,
            None if !window.exists() => continue,
            None => Ending::StillRuns,
        };
        windows[..=asked].iter().for_each(|window| window.tell_it_stays());
        return Some(why_not);
    }
    windows.iter().for_each(|window| window.tell_it_ends());
    None
}

/// Whether all ended in time.
fn wait_for_end(processes: &[&Handle], time: Duration) -> bool {
    const STEP: Duration = Duration::from_millis(50);
    let start = Instant::now();
    while !processes.iter().all(|process| processes::has_ended(process)) {
        if start.elapsed() >= time {
            return false;
        }
        std::thread::sleep(STEP);
    }
    true
}

impl Part {
    /// What to open to start it again. `None` if it has ended.
    pub fn start(&self) -> Option<String> {
        let process = processes::open(self.id, 0)?;
        let from_store = processes::store_name(&process).map(|name| format!(r"shell:AppsFolder\{name}"));
        from_store.or_else(|| processes::traits(&process).map(|traits| traits.path))
    }
}

/// Opens what `Part::start` has found.
pub fn open_again(start: &str) -> std::io::Result<()> {
    process::open_as_user(start)
}
