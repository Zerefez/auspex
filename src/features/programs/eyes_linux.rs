//! What the user does at the moment, as far as the desktop tells.
//!
//! On Windows, a paused program can hold up the mouse and the taskbar, so everything there wakes
//! on a mere suspicion. Here nothing waits for it: the window manager brings back its window
//! alone, and whatever else is wanted from it waits in its sockets, which a nap looks at itself.

use super::book::Marked;
use super::nap::Nap;
use super::wake::Front;
use crate::platform::windows;
use std::time::Duration;

/// Long enough to pause something, and not so long that nobody is there. Pausing disturbs
/// nobody here, and looking for the user costs so little that it never has to slow down.
pub fn idle_time() -> Duration {
    Duration::from_secs(1)
}

pub fn mouse_is_down() -> bool {
    false
}

#[derive(Default)]
pub struct Eyes;

/// What the eyes have seen.
pub struct Sight {
    pub front: Front,
    pub is_pointer_at_shell: bool,
    /// The process whose window is in front.
    pub in_front: Option<u32>,
    /// The one that the mouse points at. It can also be an icon in the taskbar.
    pub at_pointer: Option<u32>,
}

impl Eyes {
    pub fn look(&mut self) -> Sight {
        Sight {
            front: Front::Program,
            is_pointer_at_shell: false,
            in_front: windows::in_front(),
            at_pointer: windows::at_pointer(),
        }
    }
}

/// Whether a paused program is gone. All else is seen by the nap itself and by the next scan.
pub struct Glance;

impl Glance {
    pub fn at(_all: &[Marked]) -> Self {
        Glance
    }

    pub fn is_over(&self, _place: usize, nap: &Nap) -> bool {
        nap.is_over()
    }

    pub fn is_used(&self, _place: usize, _marked: &Marked) -> bool {
        false
    }
}
