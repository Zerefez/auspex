//! When a paused program has to wake up, and when it may be paused again.
//!
//! A paused program can't notice that the user wants it, so Zervitor has to. When in doubt it
//! wakes everything for a moment, since that costs little and nobody has to wait.

use super::Use;
use std::time::{Duration, Instant};

/// For so long nobody has used a program when it gets paused.
const UNUSED: Duration = Duration::from_secs(60);

/// The same after it was woken on a mere suspicion.
const FALSE_ALARM: Duration = Duration::from_secs(10);

/// When to try again what is not possible at the moment.
const NEXT_TRY: Duration = Duration::from_secs(10);

/// Nobody has touched the mouse or the keyboard for so long, so nobody is there.
pub const AWAY: Duration = Duration::from_secs(60);

/// How long a program stays awake.
#[derive(Clone, Copy, Debug)]
pub struct Wait {
    from: Instant,
    length: Duration,
    even_if_busy: bool,
}

impl Wait {
    /// The user has just asked for it, and can see what the program is doing.
    pub fn none(now: Instant) -> Self {
        Wait { from: now, length: Duration::ZERO, even_if_busy: true }
    }

    /// The user may have left it something to do.
    pub fn after_use(now: Instant) -> Self {
        Wait { from: now, length: UNUSED, even_if_busy: false }
    }

    /// Nobody came. It only catches up on what it missed.
    pub fn after_false_alarm(now: Instant) -> Self {
        Wait { from: now, length: FALSE_ALARM, even_if_busy: true }
    }

    /// It could not be paused now, but it may be soon.
    pub fn until_next_try(self, now: Instant) -> Self {
        Wait { from: now, length: NEXT_TRY, ..self }
    }

    pub fn is_over(self, now: Instant) -> bool {
        now.saturating_duration_since(self.from) >= self.length
    }

    /// Whether being busy matters, which takes a while to find out.
    pub fn asks_if_busy(self) -> bool {
        !self.even_if_busy
    }

    pub fn allows(self, used_for: Use) -> bool {
        match used_for {
            Use::Nothing | Use::Unknown => true,
            Use::Busy => self.even_if_busy,
            _ => false,
        }
    }
}

/// The window in front of all others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// On Linux, no paused program can hold up another one.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub enum Front {
    /// Windows waits for a program to take this place, or the PC is locked.
    Nothing,
    /// The taskbar, the tray or the start menu.
    Shell,
    /// It does not react, and may be waiting for a paused program.
    Hangs,
    Program,
}

/// Looks out for a user who is on the way to a paused program.
#[derive(Debug)]
pub struct Lookout {
    front: Front,
    /// How often in a row it was in front, and how often the mouse pointed at it.
    looks_at_shell: u32,
    looks_at_pointer: u32,
    /// The last time that everything was woken.
    alarm: Option<Instant>,
}

impl Default for Lookout {
    fn default() -> Self {
        Lookout { front: Front::Program, looks_at_shell: 0, looks_at_pointer: 0, alarm: None }
    }
}

impl Lookout {
    /// Takes note of what is in front and whether the mouse points at the shell, and tells
    /// whether to wake everything. `idle` is how long nobody has touched the mouse or the
    /// keyboard.
    pub fn sees(&mut self, front: Front, is_pointer_at_shell: bool, idle: Duration, now: Instant) -> bool {
        self.front = front;
        self.looks_at_shell = if front == Front::Shell { self.looks_at_shell + 1 } else { 0 };
        self.looks_at_pointer = if is_pointer_at_shell { self.looks_at_pointer + 1 } else { 0 };
        // On a locked PC nothing is in front all night long.
        let user_did_something = self.alarm.is_none_or(|alarm| idle < now.saturating_duration_since(alarm));
        let is_alarm = match front {
            Front::Nothing => user_did_something,
            // A press on the taskbar passes it for a moment only.
            Front::Shell => user_did_something && self.looks_at_shell >= 2,
            Front::Hangs => true,
            // Most programs are awake before the press comes that way. Only once, since the
            // pointer may also be left there.
            Front::Program => self.looks_at_pointer == 2,
        };
        if is_alarm {
            self.alarm = Some(now);
        }
        is_alarm
    }

    /// Whether something can be paused, or would only have to be woken again.
    pub fn is_calm(&self, idle: Duration) -> bool {
        self.front == Front::Program || self.front != Front::Hangs && idle >= AWAY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: Duration = Duration::from_millis(250);
    const JUST_NOW: Duration = Duration::ZERO;

    #[test]
    fn real_use_counts_for_longer_than_a_false_alarm() {
        let start = Instant::now();
        let over_after = |wait: Wait| (0..=100).find(|&s| wait.is_over(start + Duration::from_secs(s)));
        assert_eq!(over_after(Wait::none(start)), Some(0));
        assert_eq!(over_after(Wait::after_false_alarm(start)), Some(10));
        assert_eq!(over_after(Wait::after_use(start)), Some(60));
        assert_eq!(over_after(Wait::none(start).until_next_try(start)), Some(10));
    }

    #[test]
    fn work_that_the_user_started_is_not_interrupted() {
        let now = Instant::now();
        assert!(!Wait::after_use(now).allows(Use::Busy) && !Wait::after_use(now).until_next_try(now).allows(Use::Busy));
        assert!(Wait::none(now).allows(Use::Busy) && Wait::after_false_alarm(now).allows(Use::Busy));
        for wait in [Wait::none(now), Wait::after_use(now), Wait::after_false_alarm(now)] {
            assert!(wait.allows(Use::Nothing));
            for used_for in [Use::OnScreen, Use::Sound, Use::Commands, Use::Clipboard, Use::StartedOther] {
                assert!(!wait.allows(used_for), "{used_for:?}");
            }
        }
    }

    #[test]
    fn everything_wakes_when_a_window_can_not_come_to_the_front() {
        let mut lookout = Lookout::default();
        let now = Instant::now();
        assert!(!lookout.sees(Front::Program, false, JUST_NOW, now));
        assert!(lookout.sees(Front::Nothing, false, JUST_NOW, now));
        assert!(!lookout.is_calm(JUST_NOW));
        assert!(!lookout.sees(Front::Program, false, JUST_NOW, now + LOOK));
        assert!(lookout.is_calm(JUST_NOW));
    }

    #[test]
    fn passing_the_taskbar_wakes_nothing_and_staying_there_does() {
        let mut lookout = Lookout::default();
        let now = Instant::now();
        assert!(!lookout.sees(Front::Shell, false, JUST_NOW, now));
        assert!(!lookout.sees(Front::Program, false, JUST_NOW, now + LOOK));
        assert!(!lookout.sees(Front::Shell, false, JUST_NOW, now + 2 * LOOK));
        assert!(lookout.sees(Front::Shell, false, JUST_NOW, now + 3 * LOOK));
    }

    #[test]
    fn pointing_at_the_taskbar_wakes_everything_once() {
        let mut lookout = Lookout::default();
        let now = Instant::now();
        let mut point = |is_at_shell, look: u32| lookout.sees(Front::Program, is_at_shell, JUST_NOW, now + look * LOOK);
        assert!(!point(true, 0) && !point(false, 1), "it only passed");
        assert!(!point(true, 2) && point(true, 3), "it stays");
        assert!((4..100).all(|look| !point(true, look)), "it was left there");
        assert!(!point(false, 100) && !point(true, 101) && point(true, 102), "it came back");
    }

    #[test]
    fn a_locked_pc_sleeps_until_someone_comes_back() {
        let mut lookout = Lookout::default();
        let start = Instant::now();
        assert!(lookout.sees(Front::Nothing, false, JUST_NOW, start), "the user has just locked it");
        let minutes = |n: u64| Duration::from_secs(60 * n);
        assert!(!lookout.sees(Front::Nothing, false, minutes(1) / 2, start + minutes(1) / 2));
        assert!(!lookout.is_calm(minutes(1) / 2), "it could be a question that covers the screen");
        assert!(!lookout.sees(Front::Nothing, false, minutes(5), start + minutes(5)));
        assert!(lookout.is_calm(minutes(5)));
        assert!(lookout.sees(Front::Nothing, false, JUST_NOW, start + minutes(6)), "someone types the password");
    }

    #[test]
    fn whatever_hangs_is_helped_at_once_and_for_as_long_as_it_takes() {
        let mut lookout = Lookout::default();
        let now = Instant::now();
        assert!(lookout.sees(Front::Hangs, false, JUST_NOW, now));
        assert!(lookout.sees(Front::Hangs, false, 100 * AWAY, now + LOOK));
        assert!(!lookout.is_calm(100 * AWAY));
    }
}
