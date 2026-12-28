//! Keeps the list up to date, and pauses, wakes and closes programs. All of it happens on a
//! thread of its own, so that waking a program never waits for the window.

use super::autostart;
use super::book::{Book, Closed, Marked};
use super::close::{close, Ending};
use super::family::{families, Family, Starter};
use super::list::{keep_places, sort, List, Row, Status, Wish};
use super::name::name;
use super::nap::{Awake, Nap};
use super::rules::Limits;
use super::scan::Scanner;
use super::wake::{Front, Lookout, Wait, AWAY};
use super::{Part, Use};
use crate::features::memory;
use crate::platform::pause::Pauser;
use crate::platform::windows::{self, Window};
use crate::platform::{input, process, processes, screen, thread};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How often to look for a user who is on the way to a paused program.
const LOOK: Duration = Duration::from_millis(250);

/// The same while nobody is at the PC. Whoever comes back needs longer than that to get there.
const LOOK_WHEN_AWAY: Duration = Duration::from_secs(1);

/// How often to see whether the user started a paused program once more. That copy waits
/// for the paused one.
const GLANCE_ASLEEP: Duration = Duration::from_secs(1);

/// How often to see whether the user has a program open that could be paused.
const GLANCE_AWAKE: Duration = Duration::from_secs(5);

/// How often to look at everything that runs, while someone wants to know.
const SCAN: Duration = Duration::from_secs(2);

/// The same after something changed, or for a first idea of what is busy.
const SCAN_SOON: Duration = Duration::from_millis(350);

/// Pausing a program moves the mouse a little, so not while it is in use.
const MOUSE_RESTS: Duration = Duration::from_millis(250);

#[derive(Debug, PartialEq)]
pub enum Command {
    /// The user opened or left the page.
    Show(bool),
    Pick(String, Wish),
    /// Closes a program without asking it.
    End(String),
    /// Starts a closed program again, now and from now on together with Windows.
    Undo(String),
    /// Wakes all programs, and pauses none any more.
    KeepAll,
    /// Windows is telling all programs something, and waits for each of them.
    Stir,
    /// The PC is about to shut down, or not after all.
    ShutDown(bool),
}

/// What reaches the thread.
enum Message {
    Do(Command),
    /// What came of closing a program, and what to remember if it has ended.
    Closed(Closed, Ending),
}

/// The programs of this PC, looked after in the background.
pub struct Programs {
    worker: Sender<Message>,
    list: Arc<Mutex<List>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Programs {
    /// `file` is where the user's choices are. Calls `on_change` whenever the list changes.
    pub fn start(file: Option<PathBuf>, on_change: impl Fn() + Send + 'static) -> Self {
        let (worker, inbox) = channel();
        let list = Arc::<Mutex<List>>::default();
        let (own, shown) = (worker.clone(), list.clone());
        std::thread::spawn(move || Worker::new(file, shown, own, on_change).run(&inbox));
        Programs { worker, list }
    }

    pub fn list(&self) -> List {
        lock(&self.list).clone()
    }

    pub fn tell(&self, command: Command) {
        // Nobody listens any more only when the program is ending.
        let _ = self.worker.send(Message::Do(command));
    }
}

fn is_anyone_there() -> bool {
    input::idle_time() < AWAY
}

/// What a marked program does at the moment.
enum State {
    Awake(Wait),
    Asleep(Nap),
}

/// What the user is about to do. Windows goes through all of its windows to find one, so
/// this keeps what it has found.
#[derive(Default)]
struct Eyes {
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

struct Worker<F> {
    list: Arc<Mutex<List>>,
    on_change: F,
    /// For the threads that close programs, to say that they are done.
    own: Sender<Message>,
    book: Book,
    scanner: Scanner,
    pauser: Option<Pauser>,
    /// By the key of each marked program.
    states: HashMap<String, State>,
    /// Whether the mouse and the keyboard work while a program is paused. Found out again
    /// each time that Auspex starts, since programs change.
    is_harmless: HashMap<String, bool>,
    /// What to say about a program that was asked to close.
    closing: HashMap<String, Status>,
    /// The keys of the programs that have ended since the page was opened, and whether
    /// nothing starts them any more when the user signs in.
    just_closed: HashMap<String, bool>,
    eyes: Eyes,
    lookout: Lookout,
    is_shown: bool,
    is_shutting_down: bool,
    glanced: Option<Instant>,
    scanned: Option<Instant>,
    next_scan: Instant,
}

impl<F: Fn()> Worker<F> {
    fn new(file: Option<PathBuf>, list: Arc<Mutex<List>>, own: Sender<Message>, on_change: F) -> Self {
        let book = Book::open(file);
        let now = Instant::now();
        let states =
            book.marked.iter().map(|marked| (marked.key.clone(), State::Awake(Wait::after_use(now)))).collect();
        Worker {
            list,
            on_change,
            own,
            book,
            scanner: Scanner::default(),
            pauser: Pauser::find(),
            states,
            is_harmless: HashMap::new(),
            closing: HashMap::new(),
            just_closed: HashMap::new(),
            eyes: Eyes::default(),
            lookout: Lookout::default(),
            is_shown: false,
            is_shutting_down: false,
            glanced: None,
            scanned: None,
            next_scan: now,
        }
    }

    fn run(mut self, inbox: &Receiver<Message>) {
        loop {
            let message = match self.time_to_next_look(Instant::now()) {
                Some(time) => inbox.recv_timeout(time),
                None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match message {
                Ok(Message::Do(command)) => self.obey(command, Instant::now()),
                Ok(Message::Closed(closed, ending)) => self.closed(closed, ending, Instant::now()),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.look(Instant::now());
        }
    }

    fn is_anything_asleep(&self) -> bool {
        self.states.values().any(|state| matches!(state, State::Asleep(_)))
    }

    /// How long a program had to stay awake, once that is over.
    fn is_due(&self, key: &str, now: Instant) -> Option<Wait> {
        match self.states.get(key) {
            Some(State::Awake(wait)) if wait.is_over(now) && !self.is_shutting_down => Some(*wait),
            _ => None,
        }
    }

    fn is_anything_due(&self, now: Instant) -> bool {
        self.states.keys().any(|key| self.is_due(key, now).is_some())
    }

    /// `None` if there is nothing to look for.
    fn time_to_next_look(&self, now: Instant) -> Option<Duration> {
        let to_scan = self.is_shown.then(|| self.next_scan.saturating_duration_since(now));
        let to_look = if self.is_anything_asleep() || self.is_anything_due(now) {
            Some(if is_anyone_there() { LOOK } else { LOOK_WHEN_AWAY })
        } else {
            (!self.states.is_empty()).then_some(GLANCE_AWAKE)
        };
        to_scan.into_iter().chain(to_look).min()
    }

    fn obey(&mut self, command: Command, now: Instant) {
        match command {
            Command::Show(is_shown) => {
                self.is_shown = is_shown;
                self.scanned = None;
                self.next_scan = now;
                self.closing.retain(|_, status| *status == Status::Closing);
                self.just_closed.clear();
                if !is_shown {
                    *lock(&self.list) = List::default();
                    if self.states.is_empty() {
                        self.scanner = Scanner::default();
                    }
                }
            }
            Command::Pick(key, wish) => self.pick(key, wish, now),
            Command::End(key) => self.close(&key, false),
            Command::Undo(key) => {
                if let Some(closed) = self.start_with_windows(&key) {
                    // If that fails, it still starts the next time that the user signs in.
                    let _ = process::open_as_user(&closed.start);
                }
                self.save();
                self.next_scan = now;
            }
            Command::KeepAll => {
                for marked in std::mem::take(&mut self.book.marked) {
                    self.states.remove(&marked.key);
                }
                self.save();
                self.next_scan = now;
            }
            Command::Stir => self.wake_all(now),
            Command::ShutDown(is_shutting_down) => {
                self.is_shutting_down = is_shutting_down;
                self.wake_all(now);
            }
        }
    }

    fn closed(&mut self, closed: Closed, ending: Ending, now: Instant) {
        match ending {
            Ending::Ended => {
                self.closing.remove(&closed.key);
                let key = closed.key.clone();
                let stays_off = self.keep_off(closed);
                self.just_closed.insert(key, stays_off);
            }
            Ending::WantsToStay => drop(self.closing.insert(closed.key, Status::WantsToStay)),
            Ending::StillRuns => drop(self.closing.insert(closed.key, Status::StillRuns)),
        }
        self.next_scan = now;
    }

    /// Switches off everything that starts it, and tells whether that worked. If not, it
    /// would start all the same, so nothing stays switched off.
    fn keep_off(&mut self, closed: Closed) -> bool {
        let (key, entries) = (closed.key.clone(), closed.switched_off.clone());
        self.book.close(closed);
        // Only what is written down can be switched on again.
        let is_written = self.book.save().is_ok();
        if entries.is_empty() || is_written && entries.iter().all(|entry| entry.switch_off().is_ok()) {
            return true;
        }
        if let Some(closed) = self.start_with_windows(&key) {
            self.book.close(Closed { switched_off: Vec::new(), ..closed });
            self.save();
        }
        false
    }

    /// Switches on again whatever was switched off for this program.
    fn start_with_windows(&mut self, key: &str) -> Option<Closed> {
        let closed = self.book.forget(key)?;
        // One that is gone was removed with its program, or by the user.
        closed.switched_off.iter().for_each(|entry| drop(entry.switch_on()));
        Some(closed)
    }

    fn pick(&mut self, key: String, wish: Wish, now: Instant) {
        self.closing.retain(|closing, status| *closing != key || *status == Status::Closing);
        match wish {
            Wish::Keep => {
                self.states.remove(&key);
                self.book.unmark(&key);
                self.start_with_windows(&key);
            }
            Wish::Pause => {
                self.start_with_windows(&key);
                if !matches!(self.states.get(&key), Some(State::Asleep(_))) {
                    self.states.insert(key.clone(), State::Awake(Wait::none(now)));
                }
                self.book.mark(Marked { key, files: Vec::new() });
            }
            Wish::Close => {
                self.states.remove(&key);
                self.book.unmark(&key);
                self.close(&key, true);
            }
        }
        self.save();
        self.next_scan = now;
    }

    /// Losing a choice is not worth interrupting anyone for.
    fn save(&self) {
        let _ = self.book.save();
    }

    fn close(&mut self, key: &str, ask: bool) {
        let all = self.scanner.scan();
        let known = self.book.keys();
        let Some(family) = families(&all, &known).into_iter().find(|family| family.key == key) else { return };
        let is_closing = self.closing.get(key) == Some(&Status::Closing);
        if is_closing || family.limits(&self.scanner.synced) == Limits::LeftAlone {
            return;
        }
        let parts: Vec<Part> = family.parts.iter().map(|part| (*part).clone()).collect();
        let traces = family.traces(&all);
        let mut closed = Closed { key: key.into(), name: family.name(), ..Default::default() };
        self.closing.insert(key.into(), Status::Closing);
        let worker = self.own.clone();
        std::thread::spawn(move || {
            // Windows can't tell any more once it has ended.
            closed.start = parts.iter().find_map(Part::start).unwrap_or_default();
            let ending = close(&parts, ask);
            if ending == Ending::Ended {
                closed.switched_off = autostart::find(&traces);
            }
            let _ = worker.send(Message::Closed(closed, ending));
        });
    }

    fn wake_all(&mut self, now: Instant) {
        self.wake(now, |_| Some(Wait::after_false_alarm(now)));
    }

    /// Wakes the programs that `wait` has an answer for: how long they stay awake.
    fn wake(&mut self, now: Instant, wait: impl Fn(&Nap) -> Option<Wait>) {
        for state in self.states.values_mut() {
            let State::Asleep(nap) = state else { continue };
            if let Some(wait) = wait(nap) {
                *state = State::Awake(wait);
                // The list says something else until then.
                self.next_scan = now;
            }
        }
    }

    fn look(&mut self, now: Instant) {
        let is_anything_asleep = self.is_anything_asleep();
        if is_anything_asleep || self.is_anything_due(now) {
            self.watch(now);
            self.try_out_late(now);
        }
        let gap = if is_anything_asleep && is_anyone_there() { GLANCE_ASLEEP } else { GLANCE_AWAKE };
        if !self.states.is_empty() && self.glanced.is_none_or(|at| now.duration_since(at) >= gap) {
            self.glance(now);
            self.glanced = Some(now);
        }
        if self.is_anything_due(now) && !Nap::can_try() {
            self.put_off_untried(now);
        }
        let can_pause = self.is_anything_due(now) && self.can_pause_now();
        let next_scan = match self.scanned {
            Some(at) if can_pause => self.next_scan.min(at + SCAN_SOON),
            _ => self.next_scan,
        };
        if (self.is_shown || can_pause) && now >= next_scan {
            self.scan(now, can_pause);
        }
    }

    /// Makes up for what `Nap::start` could not try out. Since the last time, a program may
    /// have begun to watch the mouse or the keyboard.
    fn try_out_late(&mut self, now: Instant) {
        let is_untried = |state: &State| matches!(state, State::Asleep(nap) if !nap.is_tried);
        let untried: Vec<_> = self.states.iter_mut().filter(|(_, state)| is_untried(state)).collect();
        if untried.is_empty() || screen::mouse_is_down() || !Nap::can_try() {
            return;
        }
        let holds_up_input = Nap::holds_up_input();
        for (key, state) in untried {
            if holds_up_input {
                // It may be any of them, so each is tried on its own the next time.
                *state = State::Awake(Wait::after_false_alarm(now));
                self.is_harmless.remove(key);
                self.next_scan = now;
            } else if let State::Asleep(nap) = state {
                nap.is_tried = true;
            }
        }
    }

    /// What was never paused before waits for a better moment. Without this, everything would
    /// be looked at again and again for nothing.
    fn put_off_untried(&mut self, now: Instant) {
        for (key, state) in &mut self.states {
            if let State::Awake(wait) = state {
                if wait.is_over(now) && self.is_harmless.get(key) != Some(&true) {
                    *wait = wait.until_next_try(now);
                }
            }
        }
    }

    fn can_pause_now(&self) -> bool {
        let idle = input::idle_time();
        idle >= MOUSE_RESTS && !screen::mouse_is_down() && self.lookout.is_calm(idle)
    }

    /// Wakes what the user goes to, and everything if that is not clear.
    fn watch(&mut self, now: Instant) {
        let window = windows::in_front();
        let (front, is_pointer_at_shell) = (self.eyes.front(window), self.eyes.is_pointer_at_shell());
        let is_alarm = self.lookout.sees(front, is_pointer_at_shell, input::idle_time(), now);
        let in_front = window.map(|window| window.process());
        self.wake(now, |nap| {
            let is_wanted = nap.is_on_screen() || in_front.is_some_and(|process| nap.has(process));
            let on_suspicion = || is_alarm.then(|| Wait::after_false_alarm(now));
            is_wanted.then(|| Wait::after_use(now)).or_else(on_suspicion)
        });
    }

    /// Sees which marked programs run and are on the screen, for as little work as possible.
    fn glance(&mut self, now: Instant) {
        let mut files = Vec::new();
        for (place, marked) in self.book.marked.iter().enumerate() {
            files.extend(marked.files.iter().map(|file| (file.as_str(), place)));
        }
        let names: Vec<_> = files.iter().map(|(name, _)| *name).collect();
        let running = processes::with_file_names(&names);
        let on_screen = OnceCell::new();
        let is_on_screen = |process: &u32| on_screen.get_or_init(windows::processes_on_screen).contains(process);
        for (place, marked) in self.book.marked.iter().enumerate() {
            let own = running.iter().filter(|(_, name)| files[*name].1 == place).map(|(number, _)| *number);
            let own: Vec<_> = own.collect();
            let is_used = match self.states.get(&marked.key) {
                Some(State::Asleep(nap)) => nap.is_over(&own),
                // Its files are not known before the first scan.
                Some(State::Awake(_)) if marked.files.is_empty() => false,
                Some(State::Awake(_)) => own.is_empty() || own.iter().any(is_on_screen),
                None => false,
            };
            if is_used {
                self.states.insert(marked.key.clone(), State::Awake(Wait::after_use(now)));
                self.next_scan = self.next_scan.min(now + SCAN_SOON);
            }
        }
    }

    fn scan(&mut self, now: Instant, can_pause: bool) {
        let knows_what_is_busy = self.scanned.is_some_and(|at| now.duration_since(at) < 2 * SCAN);
        let parts = self.scanner.scan();
        // A copy, since the choices can change on the way.
        let known: Vec<String> = self.book.keys().into_iter().map(String::from).collect();
        let known: Vec<&str> = known.iter().map(String::as_str).collect();
        let families = families(&parts, &known);
        self.next_scan = now + if knows_what_is_busy { SCAN } else { SCAN_SOON };
        self.scanned = Some(now);
        families.iter().for_each(|family| self.learn_files(family));
        for key in known.iter().filter(|_| can_pause) {
            let Some(wait) = self.is_due(key, now) else { continue };
            match families.iter().find(|family| family.key == *key) {
                Some(family) if knows_what_is_busy || !wait.asks_if_busy() => {
                    self.put_to_sleep(family, &parts, wait, now);
                }
                Some(_) => {}
                // It does not run.
                None => drop(self.states.insert(key.to_string(), State::Awake(Wait::after_use(now)))),
            }
        }
        self.forget_opened(&families);
        if self.is_shown && knows_what_is_busy {
            self.publish(&families);
        }
    }

    /// The user has opened a closed program again, and there is nothing to switch on.
    fn forget_opened(&mut self, families: &[Family]) {
        let is_nothing_off =
            |family: &&Family| self.book.closed(&family.key).is_some_and(|closed| closed.switched_off.is_empty());
        let by_user = families.iter().filter(|family| matches!(family.starter, Starter::User));
        let opened: Vec<_> = by_user.filter(is_nothing_off).map(|family| family.key.clone()).collect();
        if !opened.is_empty() {
            opened.iter().for_each(|key| drop(self.book.forget(key)));
            self.save();
        }
    }

    fn put_to_sleep(&mut self, family: &Family, all: &[Part], wait: Wait, now: Instant) {
        let key = family.key.clone();
        // The rules count even if the saved choices say something else.
        let limits = family.limits(&self.scanner.synced);
        // It may only be left alone for now, such as while its updater has more rights.
        if limits == Limits::LeftAlone || limits == Limits::None && !wait.allows(family.used_for()) {
            self.states.insert(key, State::Awake(Wait::after_use(now)));
            return;
        }
        let result = match &self.pauser {
            Some(pauser) if limits == Limits::None => {
                Nap::start(pauser, family, all, self.is_harmless.get(&key) == Some(&true))
            }
            _ => Err(Awake::Always),
        };
        match result {
            Ok(nap) => {
                self.is_harmless.insert(key.clone(), true);
                self.states.insert(key, State::Asleep(nap));
                self.next_scan = now + SCAN_SOON;
            }
            Err(Awake::ForNow) => {
                self.states.insert(key, State::Awake(wait.until_next_try(now)));
            }
            Err(Awake::Always) => {
                self.states.remove(&key);
                self.book.unmark(&key);
                self.save();
                self.is_harmless.insert(key, false);
            }
        }
    }

    /// A program may only start some of its parts after it was marked.
    fn learn_files(&mut self, family: &Family) {
        let Some(marked) = self.book.marked.iter_mut().find(|marked| marked.key == family.key) else { return };
        let new: Vec<_> = family.files().into_iter().filter(|file| !marked.files.contains(file)).collect();
        if !new.is_empty() {
            marked.files.extend(new);
            self.save();
        }
    }

    fn publish(&mut self, families: &[Family]) {
        let mut list = List { is_known: true, ..Default::default() };
        for family in families {
            match family.limits(&self.scanner.synced) {
                Limits::LeftAlone => list.left_alone += 1,
                limits => list.rows.push(self.row(family, limits)),
            }
        }
        // One that nothing was switched off for only matters to whoever has just closed it.
        let matters = |closed: &&Closed| !closed.switched_off.is_empty() || self.just_closed.contains_key(&closed.key);
        let is_off = |closed: &&Closed| families.iter().all(|family| family.key != closed.key);
        let row = |closed: &Closed| closed.row(self.just_closed.get(&closed.key) != Some(&false));
        list.rows.extend(self.book.closed.iter().filter(matters).filter(is_off).map(row));
        sort(&mut list.rows, memory::usable());
        let before = std::mem::take(&mut lock(&self.list).rows);
        list.rows = keep_places(&before, list.rows);
        *lock(&self.list) = list;
        (self.on_change)();
    }

    fn row(&self, family: &Family, limits: Limits) -> Row {
        let used_for = family.used_for();
        let is_harmful = self.is_harmless.get(&family.key) == Some(&false);
        let was_closed = self.book.closed(&family.key).is_some();
        let status = match (self.closing.get(&family.key), self.states.get(&family.key)) {
            (Some(status), _) => status.clone(),
            (_, Some(State::Asleep(_))) => Status::Paused,
            _ if is_harmful && matches!(used_for, Use::Nothing | Use::Busy) => Status::CantPause,
            _ if was_closed && used_for != Use::OnScreen => match family.starter {
                Starter::User => Status::Runs(used_for),
                Starter::SignIn => Status::Back(Some("Windows".into())),
                Starter::Program(starter) => Status::Back(Some(name(starter))),
                Starter::Unknown => Status::Back(None),
            },
            _ => Status::Runs(used_for),
        };
        let wish = match was_closed {
            true => Wish::Close,
            false if self.book.is_marked(&family.key) => Wish::Pause,
            false => Wish::Keep,
        };
        Row {
            key: family.key.clone(),
            name: family.name(),
            memory: family.memory(),
            processor: family.cores() / f64::from(thread::logical_cpus()),
            wish,
            status,
            can_pause: self.pauser.is_some() && limits == Limits::None && !is_harmful,
            can_close: matches!(used_for, Use::Nothing | Use::Busy | Use::Clipboard),
        }
    }
}

impl Closed {
    fn row(&self, stays_off: bool) -> Row {
        let kept_off = !self.switched_off.is_empty();
        Row {
            key: self.key.clone(),
            name: self.name.clone(),
            memory: 0,
            processor: 0.0,
            wish: Wish::Close,
            status: if stays_off { Status::Closed { kept_off } } else { Status::ClosedForNow },
            can_pause: false,
            can_close: false,
        }
    }
}

impl Part {
    /// What to open to start it again. `None` if it has ended.
    fn start(&self) -> Option<String> {
        let process = processes::open(self.id, 0)?;
        let from_store = processes::store_name(&process).map(|name| format!(r"shell:AppsFolder\{name}"));
        from_store.or_else(|| processes::traits(&process).map(|traits| traits.path))
    }
}
