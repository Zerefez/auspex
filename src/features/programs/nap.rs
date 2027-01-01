//! Pausing a whole program, with all its parts.

use super::eyes::Sight;
use super::family::Family;
use super::wake::AWAY;
use super::Part;
use crate::platform::pause::{self, Paused, Pauser};
use crate::platform::windows::{self, Window};
use crate::platform::{input, process, processes, screen, Handle};
use std::time::Duration;

/// Windows passes on a key or a move of the mouse in far less time, and waits a third of a
/// second for a paused program that wants to see it first.
const TOO_SLOW: Duration = Duration::from_millis(100);

/// For a program that was just woken to get back to work.
const WAKING_UP: Duration = Duration::from_millis(100);

/// A program that does nothing until this is dropped.
pub struct Nap {
    parts: Vec<(u32, Paused)>,
    windows: Vec<Window>,
    /// Every process with the names of its files, some of which may belong to others.
    same_files: Vec<u32>,
    /// Whether the mouse and the keyboard were seen to work since it is paused.
    pub is_tried: bool,
}

/// Why to wake a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// The user is at one of its windows.
    ByUser,
    /// Something waits for it, which may not matter to the user. Windows has no way to tell.
    #[allow(dead_code)]
    Perhaps,
}

/// Why a program is still awake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Awake {
    /// Something is going on in it, or it can't be tried out at the moment.
    ForNow,
    /// The mouse and the keyboard would wait for it, or Windows does not let Zervitor.
    Always,
}

impl Nap {
    /// `all` is the scan that the family comes from. `was_harmless` means that the mouse and the
    /// keyboard did not wait for it when it was paused before.
    pub fn start(pauser: &Pauser, family: &Family, all: &[Part], was_harmless: bool) -> Result<Self, Awake> {
        match (Self::can_try(), was_harmless) {
            (true, _) => {
                let nap = try_out(|| Self::begin(pauser, family, all), Self::holds_up_input)?;
                Ok(Nap { is_tried: true, ..nap })
            }
            (false, true) => Self::begin(pauser, family, all),
            (false, false) => Err(Awake::ForNow),
        }
    }

    /// Pauses every part, or none.
    fn begin(pauser: &Pauser, family: &Family, all: &[Part]) -> Result<Self, Awake> {
        let mut parts = Vec::with_capacity(family.parts.len());
        let mut opened = Vec::with_capacity(family.parts.len());
        for part in &family.parts {
            if let Some((process, paused)) = pause(pauser, part)? {
                parts.push((part.id.number, paused));
                opened.push(process);
            }
        }
        let is_new = |process: &processes::Process| {
            let is_from_here = family.parts.iter().any(|part| part.id.is_parent_of(process));
            is_from_here && all.iter().all(|part| part.id != process.id)
        };
        if parts.is_empty() || processes::list().iter().any(is_new) {
            return Err(Awake::ForNow);
        }
        // Not before all are paused, or they would ask each other for what was just taken.
        opened.iter().for_each(process::trim_memory_of);
        let files = family.files();
        let files: Vec<_> = files.iter().map(String::as_str).collect();
        let same_files = processes::with_file_names(&files).into_iter().map(|(number, _)| number).collect();
        let mut nap = Nap { parts, windows: Vec::new(), same_files, is_tried: false };
        nap.windows = windows::all().into_iter().filter(|window| nap.has(window.process())).collect();
        Ok(nap)
    }

    /// Whether this is a moment to try out a pause. That moves the mouse a little, which some
    /// games take for cheating, and which would keep the screen on when nobody is there.
    pub fn can_try() -> bool {
        !screen::is_full_screen_in_front() && input::idle_time() < AWAY
    }

    /// Whether the mouse and the keyboard wait for a paused program, or for something else.
    pub fn holds_up_input() -> bool {
        input::delay() > TOO_SLOW
    }

    /// Whether the user has come to it.
    pub fn is_wanted(&self, sight: &Sight) -> Option<Want> {
        // Something else can have put a window of it on the screen, but not it itself.
        let is_on_screen = || self.windows.iter().any(|window| window.is_on_screen());
        let is_in_front = sight.in_front.is_some_and(|process| self.has(process));
        (is_in_front || is_on_screen()).then_some(Want::ByUser)
    }

    /// Whether it was started once more, or is gone. `same_files` are the processes that have
    /// the names of its files now.
    pub fn is_over(&self, same_files: &[u32]) -> bool {
        let is_new = |process: &u32| !self.same_files.contains(process);
        same_files.iter().any(is_new) || !same_files.iter().any(|process| self.has(*process))
    }

    fn has(&self, process: u32) -> bool {
        self.parts.iter().any(|(number, _)| *number == process)
    }
}

/// Finds out whether a nap that starts with `begin` makes the mouse and the keyboard slow.
fn try_out<T>(begin: impl Fn() -> Result<T, Awake>, mut is_slow: impl FnMut() -> bool) -> Result<T, Awake> {
    let nap = begin()?;
    if !is_slow() {
        return Ok(nap);
    }
    drop(nap);
    // The program may take longer to get back to work. If that does not help, it is not to blame.
    const TRIES: usize = 3;
    let mut is_quick_again = || {
        std::thread::sleep(WAKING_UP);
        !is_slow()
    };
    if !(0..TRIES).any(|_| is_quick_again()) {
        return Err(Awake::ForNow);
    }
    // Anything on the PC can be slow for a moment, and what gets the blame is not paused again.
    let nap = begin()?;
    if is_slow() {
        Err(Awake::Always)
    } else {
        Ok(nap)
    }
}

/// `None` if it has ended in the meantime.
fn pause(pauser: &Pauser, part: &Part) -> Result<Option<(Handle, Paused)>, Awake> {
    let Some(process) = processes::open(part.id, pause::RIGHTS) else {
        return if processes::is_running(part.id) { Err(Awake::Always) } else { Ok(None) };
    };
    if !part.is_still(&process) {
        return Err(Awake::ForNow);
    }
    match pauser.pause(&process) {
        Some(paused) => Ok(Some((process, paused))),
        None if processes::has_ended(&process) => Ok(None),
        None => Err(Awake::Always),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// What comes of it if the mouse is slow at these times, and how many naps there were.
    fn outcome(slow: &[bool]) -> (Result<(), Awake>, usize) {
        let naps = Cell::new(0);
        let mut slow = slow.iter();
        let begin = || {
            naps.set(naps.get() + 1);
            Ok(())
        };
        let result = try_out(begin, || *slow.next().expect("it asks no more than that"));
        assert_eq!(slow.next(), None, "it asks no less than that");
        (result, naps.get())
    }

    #[test]
    fn one_slow_moment_is_not_the_fault_of_the_program() {
        assert_eq!(outcome(&[false]), (Ok(()), 1));
        assert_eq!(outcome(&[true, false, false]), (Ok(()), 2));
        assert_eq!(outcome(&[true, true, true, true]), (Err(Awake::ForNow), 1), "something else is slow all the time");
    }

    #[test]
    fn a_program_that_is_waited_for_is_found_out() {
        assert_eq!(outcome(&[true, false, true]), (Err(Awake::Always), 2));
        assert_eq!(outcome(&[true, true, false, true]), (Err(Awake::Always), 2), "it takes longer to wake up");
    }

    #[test]
    fn a_nap_that_does_not_start_is_not_tried_out() {
        assert_eq!(try_out(|| Err::<(), _>(Awake::Always), || unreachable!()), Err(Awake::Always));
    }
}
