//! Closing a program the way the user does it: its windows first, so that it can ask whether to
//! save.

use super::identity_linux::{describe, Known};
use super::Part;
use crate::platform::processes::{self, Handle};
use crate::platform::windows::{self, Window};
use crate::platform::{desktop_file, process};
use rustix::process::Signal;
use std::io::{Error, Result};
use std::path::Path;
use std::time::{Duration, Instant};

/// For its windows to go. A question to the user keeps one open.
const TIME_TO_CLOSE: Duration = Duration::from_secs(5);

/// For saving and tidying up, once its windows are gone.
const TIME_TO_END: Duration = Duration::from_secs(10);

/// Most programs end by themselves after their last window.
const TIME_ALONE: Duration = Duration::from_secs(2);

/// What came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Ended,
    /// It still has a window, perhaps because something is not saved.
    WantsToStay,
    /// It could not be ended.
    StillRuns,
}

/// Takes a while, so not for the thread that anyone waits for. `parts` start with the one that
/// started the others, which could otherwise start them again.
pub fn close(parts: &[Part], ask: bool) -> Ending {
    let all: Vec<(Part, Handle)> =
        parts.iter().filter_map(|part| Some((part.clone(), processes::open(part.id)?))).collect();
    if ask {
        // Nobody can ask windows on Wayland, and ending it could lose something. The page then
        // offers to end it all the same.
        if all.iter().any(|(part, _)| part.hides_windows) {
            return Ending::WantsToStay;
        }
        if !close_windows(&all) {
            return Ending::WantsToStay;
        }
        wait_for_end(&all, TIME_ALONE);
    }
    // Something that is paused would only hear of it later.
    let send = |signal| {
        for (_, process) in &all {
            process.send(signal);
        }
    };
    send(Signal::TERM);
    send(Signal::CONT);
    if wait_for_end(&all, TIME_TO_END) {
        return Ending::Ended;
    }
    if ask {
        return Ending::StillRuns;
    }
    send(Signal::KILL);
    if wait_for_end(&all, TIME_TO_END) {
        Ending::Ended
    } else {
        Ending::StillRuns
    }
}

/// Whether all its windows are gone.
fn close_windows(all: &[(Part, Handle)]) -> bool {
    let windows = || -> Vec<Window> {
        let is_own = |window: &Window| all.iter().any(|(part, _)| part.id.number == window.process());
        windows::all().into_iter().filter(is_own).collect()
    };
    windows().into_iter().for_each(Window::close);
    wait(TIME_TO_CLOSE, || windows().is_empty())
}

fn wait_for_end(all: &[(Part, Handle)], time: Duration) -> bool {
    wait(time, || !all.iter().any(|(part, _)| part.id.is_running()))
}

fn wait(time: Duration, is_done: impl Fn() -> bool) -> bool {
    const STEP: Duration = Duration::from_millis(50);
    let start = Instant::now();
    while !is_done() {
        if start.elapsed() >= time {
            return false;
        }
        std::thread::sleep(STEP);
    }
    true
}

impl Part {
    /// How to start it again: its entry in the menu, or its command. `None` if it has ended.
    pub fn start(&self) -> Option<String> {
        let menu: Vec<Known> = desktop_file::all().into_iter().filter_map(Known::new).collect();
        if let Some(known) = describe(&menu, self.path.as_deref()?) {
            return known.file.path.to_str().map(String::from);
        }
        let mut command = processes::arguments(self.id.number);
        // Its own name for itself is often without a folder.
        *command.first_mut()? = processes::file(self.id.number)?;
        Some(command.iter().map(|word| escaped(word)).collect::<Vec<_>>().join(" "))
    }
}

/// Opens what `Part::start` has found.
pub fn open_again(start: &str) -> Result<()> {
    if start.ends_with(".desktop") {
        let file = desktop_file::DesktopFile::read(Path::new(start)).ok_or(Error::other("It is gone."))?;
        return process::start(&file.command);
    }
    process::start(&start.split(' ').map(plain).collect::<Vec<_>>())
}

/// Without spaces, and without what the file with the user's choices uses itself.
fn escaped(word: &str) -> String {
    let mut text = String::new();
    for letter in word.chars() {
        match letter {
            '%' => text.push_str("%25"),
            _ if letter == ' ' || letter.is_ascii_control() => text.push_str(&format!("%{:02x}", letter as u32)),
            _ => text.push(letter),
        }
    }
    text
}

fn plain(word: &str) -> String {
    let mut parts = word.split('%');
    let mut text = String::from(parts.next().unwrap_or_default());
    for part in parts {
        let code = part.get(..2).and_then(|code| u8::from_str_radix(code, 16).ok());
        match code {
            Some(code) => text.extend([&String::from(char::from(code)), &part[2..]]),
            None => text.extend(["%", part]),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_command_can_be_written_down() {
        for word in ["/opt/My App/run", "--text=100%", "a\tb\nc", "", "für"] {
            let written = escaped(word);
            assert!(!written.contains(|c: char| c == ' ' || c.is_control()), "{written}");
            assert_eq!(plain(&written), word);
        }
    }
}
