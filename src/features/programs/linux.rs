//! Zervitor does not look after programs on Linux yet.
//!
//! A program stopped with a signal stays stopped if Zervitor ends unexpectedly, and Wayland
//! tells nobody which window the user goes to, which is when a program has to wake.

use super::{Command, List};

pub struct Programs;

impl Programs {
    pub fn list(&self) -> List {
        List::default()
    }

    pub fn tell(&self, _command: Command) {}
}
