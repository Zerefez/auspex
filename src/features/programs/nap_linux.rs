//! Pausing a whole program, with all its parts.

use super::eyes::Sight;
use super::family::Family;
use super::Part;
use crate::platform::pause::{Paused, Pauser};
use crate::platform::processes::{self, Identity};
use crate::platform::sockets::{Mailboxes, News};
use crate::platform::windows;

/// A program that does nothing until this is dropped.
pub struct Nap {
    parts: Vec<Identity>,
    paused: Paused,
    mailboxes: Mailboxes,
    /// Nothing waits for a paused program here, so there is nothing to try out.
    pub is_tried: bool,
}

/// Why to wake a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// The user is at one of its windows, or someone calls it.
    ByUser,
    /// Something waits for it, which may not matter to the user.
    Perhaps,
}

/// Why a program is still awake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Awake {
    /// Something is going on in it.
    ForNow,
    /// Linux does not let Zervitor.
    Always,
}

impl Nap {
    /// `all` is the scan that the family comes from.
    pub fn start(pauser: &Pauser, family: &Family, all: &[Part], _was_harmless: bool) -> Result<Self, Awake> {
        let parts: Vec<Identity> = family.parts.iter().map(|part| part.id).filter(|id| id.is_running()).collect();
        if parts.is_empty() {
            return Err(Awake::ForNow);
        }
        let paused = pauser.pause(parts.clone()).ok_or(Awake::Always)?;
        let is_new = |process: &processes::Process| {
            let is_from_here = parts.iter().any(|part| part.number == process.parent);
            is_from_here && all.iter().all(|part| part.id != process.id)
        };
        if processes::list().iter().any(is_new) {
            return Err(Awake::ForNow);
        }
        let mailboxes = Mailboxes::of(parts.iter().map(|part| part.number)).ok_or(Awake::Always)?;
        let numbers: Vec<u32> = parts.iter().map(|part| part.number).collect();
        // It can take seconds, and nobody has to wait for it.
        std::thread::spawn(move || processes::trim_memory_of(&numbers));
        Ok(Nap { parts, paused, mailboxes, is_tried: true })
    }

    pub fn can_try() -> bool {
        true
    }

    pub fn holds_up_input() -> bool {
        false
    }

    /// Whether the user has come to it.
    pub fn is_wanted(&self, sight: &Sight) -> Option<Want> {
        let has = |process: u32| self.parts.iter().any(|part| part.number == process);
        let is_at_it = [sight.in_front, sight.at_pointer].into_iter().flatten().any(has);
        // The window manager can bring back a window of it, but not it itself.
        if is_at_it || windows::all().into_iter().any(|window| has(window.process()) && window.is_on_screen()) {
            return Some(Want::ByUser);
        }
        self.mailboxes.news().map(|news| match news {
            News::Call => Want::ByUser,
            News::PileUp => Want::Perhaps,
        })
    }

    /// Whether it was ended or woken by someone else.
    pub fn is_over(&self) -> bool {
        !self.paused.is_guarded() || !self.parts.iter().any(|part| part.is_running())
    }
}
