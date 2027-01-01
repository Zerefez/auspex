//! Pausing processes in a way that does not leave them frozen.
//!
//! Linux has nothing that wakes them by itself when Zervitor is gone. So a small second process
//! does the pausing, and wakes everything as soon as the pipe from Zervitor closes, for whatever
//! reason. If that one goes first, Zervitor wakes them. For the case that both end at the same
//! moment there is a note, which the next start reads.

use super::processes::{self, Identity};
use super::sockets::Sockets;
use rustix::process::Signal;
use std::fs;
use std::io::{BufRead, BufReader, Error, Result, Write};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Starts this program as the guard.
pub const GUARD: &str = "--wake-when-done";

/// Not that of Zervitor, so that ending all programs of that name does not end both.
const NAME: &str = "wake-guard";

const STOP: &str = "stop";
const WAKE: &str = "wake";
const DONE: &str = "done";
const FAILED: &str = "failed";

pub struct Pauser(Arc<Mutex<Option<Guard>>>);

/// Processes that do nothing until this is dropped.
pub struct Paused {
    processes: Vec<Identity>,
    guard: Arc<Mutex<Option<Guard>>>,
}

fn lock(guard: &Mutex<Option<Guard>>) -> MutexGuard<'_, Option<Guard>> {
    guard.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Pauser {
    /// Wakes what an earlier Zervitor may have left. `None` if this kernel does not tell when
    /// someone wants something from a paused program, which then could not be woken in time.
    pub fn find() -> Option<Self> {
        if let Some(note) = note() {
            read(&fs::read_to_string(&note).unwrap_or_default()).into_iter().for_each(processes::wake);
            let _ = fs::remove_file(note);
        }
        Sockets::open().map(|_| Pauser(Arc::default()))
    }

    /// Pauses all of them, or none.
    pub fn pause(&self, processes: Vec<Identity>) -> Option<Paused> {
        let is_done = {
            let mut guard = lock(&self.0);
            if guard.as_mut().is_none_or(Guard::is_gone) {
                *guard = Guard::start().ok();
            }
            guard.as_mut().is_some_and(|guard| guard.ask(STOP, &processes).is_ok())
        };
        // Dropping it wakes them, also if only some could be paused.
        let paused = Paused { processes, guard: self.0.clone() };
        is_done.then_some(paused)
    }
}

impl Paused {
    /// Whether the guard still keeps them asleep. If not, this must be dropped.
    pub fn is_guarded(&self) -> bool {
        lock(&self.guard).as_mut().is_some_and(|guard| !guard.is_gone())
    }
}

impl Drop for Paused {
    fn drop(&mut self) {
        let asked = lock(&self.guard).as_mut().map(|guard| guard.ask(WAKE, &self.processes));
        if !matches!(asked, Some(Ok(()))) {
            self.processes.iter().copied().for_each(processes::wake);
        }
    }
}

struct Guard {
    process: Child,
    questions: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl Guard {
    fn start() -> Result<Self> {
        // This is the running program, even if its file has been replaced since.
        let mut command = Command::new("/proc/self/exe");
        // A group of its own, since a terminal ends everything in the same one.
        command.arg0(NAME).arg(GUARD).process_group(0);
        let mut process = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let pipes = process.stdin.take().zip(process.stdout.take());
        let (questions, answers) = pipes.ok_or(Error::other("no pipes"))?;
        Ok(Guard { process, questions, answers: BufReader::new(answers) })
    }

    fn is_gone(&mut self) -> bool {
        !matches!(self.process.try_wait(), Ok(None))
    }

    fn ask(&mut self, what: &str, processes: &[Identity]) -> Result<()> {
        self.questions.write_all(format!("{what} {}\n", write(processes)).as_bytes())?;
        let mut answer = String::new();
        self.answers.read_line(&mut answer)?;
        if answer.trim() == DONE {
            Ok(())
        } else {
            Err(Error::other("the guard could not do it"))
        }
    }
}

/// What the second process does, until the first one is gone.
pub fn guard() {
    extern "C" {
        fn signal(number: std::ffi::c_int, action: usize) -> usize;
    }
    const IGNORE: usize = 1;
    // At the end of a session everything is told to end. This one goes once Zervitor has gone.
    for number in [Signal::HUP, Signal::INT, Signal::TERM].map(Signal::as_raw) {
        unsafe { signal(number, IGNORE) };
    }
    let _ = fs::write("/proc/self/comm", NAME);
    let mut asleep: Vec<Identity> = Vec::new();
    for line in std::io::stdin().lines() {
        let Ok(line) = line else { break };
        let (what, processes) = line.split_once(' ').unwrap_or((&line, ""));
        let processes = read(processes);
        let is_done = if what == STOP {
            asleep.extend(&processes);
            // Not without the note, which has to be there before anything can go wrong.
            let is_done = keep_note(&asleep).is_ok() && stop(&processes);
            if !is_done {
                wake(&mut asleep, &processes);
            }
            is_done
        } else {
            wake(&mut asleep, &processes);
            true
        };
        // Nobody listens any more only when the next line will not come either.
        println!("{}", if is_done { DONE } else { FAILED });
    }
    let all = asleep.clone();
    wake(&mut asleep, &all);
}

/// Those that have ended meanwhile need nothing.
fn stop(processes: &[Identity]) -> bool {
    let stop = |id: &Identity| processes::open(*id).is_some_and(|process| process.send(Signal::STOP));
    processes.iter().all(|id| stop(id) || !id.is_running())
}

fn wake(asleep: &mut Vec<Identity>, processes: &[Identity]) {
    processes.iter().copied().for_each(processes::wake);
    asleep.retain(|id| !processes.contains(id));
    let _ = keep_note(asleep);
}

/// The folder is emptied when the user signs out.
fn note() -> Option<PathBuf> {
    super::paths::runtime().map(|folder| folder.join("zervitor-paused"))
}

fn keep_note(asleep: &[Identity]) -> Result<()> {
    let note = note().ok_or(Error::other("no folder for the note"))?;
    if asleep.is_empty() {
        return fs::remove_file(note);
    }
    fs::write(note, write(asleep))
}

fn write(processes: &[Identity]) -> String {
    let each: Vec<_> = processes.iter().map(|id| format!("{}:{}", id.number, id.started)).collect();
    each.join(" ")
}

fn read(text: &str) -> Vec<Identity> {
    let id = |word: &str| {
        let (number, started) = word.split_once(':')?;
        Some(Identity { number: number.parse().ok()?, started: started.parse().ok()? })
    };
    text.split_whitespace().filter_map(id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asleep_can_be_written_down() {
        let all = [Identity { number: 12, started: 3_400_000 }, Identity { number: 7, started: 0 }];
        assert_eq!(read(&write(&all)), all);
        assert_eq!(read("12 x:1 5: 7:0"), [all[1]]);
        assert!(read("").is_empty());
    }
}
