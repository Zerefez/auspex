use crate::features::cpu::{self, CpuMonitor};
use crate::features::driver;
use crate::features::fans::{BoardFans, FanMonitor};
use crate::features::gpu::{self, Ask, GpuMonitor, GpuReading, Kind};
use crate::features::memory::MemoryMonitor;
use crate::platform::{process, thread};
use crate::widget::{Problem, Snapshot, View};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Loads and watts are averages since the last reading, so it can't be too recent.
const SHORTEST_GAP: Duration = Duration::from_millis(250);

/// After this many readings the graphics driver has finished starting up, and what it
/// needed for that can go.
const SETTLED: u64 = 30;

/// A driver that was just installed may need a few readings before it answers.
const TRIES_AFTER_INSTALL: u32 = 15;

/// While the user sees no numbers, every so many readings are complete. The others leave out
/// what is slow to ask for, the fans and the load of the graphics card.
const COMPLETE: u32 = 3;

/// `reading` counts from 0 since something else is wanted. A load can be an average since the
/// last time, so it takes two to begin with.
fn is_complete(reading: u32) -> bool {
    reading < 2 || reading.is_multiple_of(COMPLETE)
}

/// While the user sees them, every so many readings ask for the clock of the graphics card.
/// Now and then its driver takes far longer for that than for everything else together.
const WITH_GPU_CLOCK: u32 = 2;

/// What the user looks at now, which decides what to read and how often.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Wanted {
    pub view: View,
    pub built_in_gpu: bool,
    /// A game or video fills the screen, so nobody sees the widget.
    pub is_covered: bool,
}

impl Wanted {
    fn shows_numbers(self) -> bool {
        self.view.shows_numbers() && !self.is_covered
    }

    fn interval(self) -> Duration {
        Duration::from_secs(if self.shows_numbers() { 1 } else { 2 })
    }
}

/// Reads the sensors on its own thread, so a slow reading never holds up the window.
pub struct Sampler(Arc<Shared>);

#[derive(Default)]
struct Shared {
    wanted: Mutex<Wanted>,
    wanted_changed: Condvar,
    latest: Mutex<Snapshot>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Sampler {
    /// Calls `on_reading` after every reading.
    pub fn start(on_reading: impl Fn() + Send + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let worker = shared.clone();
        std::thread::spawn(move || worker.run(on_reading));
        Sampler(shared)
    }

    pub fn latest(&self) -> Snapshot {
        lock(&self.0.latest).clone()
    }

    /// Read more often when more is shown, starting now.
    pub fn want(&self, wanted: Wanted) {
        *lock(&self.0.wanted) = wanted;
        self.0.wanted_changed.notify_one();
    }
}

impl Shared {
    fn run(&self, on_reading: impl Fn()) {
        thread::go_first();
        let mut sensors = Sensors::open();
        sensors.read(Wanted::default());
        process::trim_memory();
        std::thread::sleep(SHORTEST_GAP);
        let mut readings = 0u64;
        loop {
            let wanted = *lock(&self.wanted);
            // Not in one step, or the window would wait for the sensors.
            let snapshot = sensors.read(wanted);
            *lock(&self.latest) = snapshot;
            on_reading();
            readings += 1;
            if readings == SETTLED {
                process::trim_memory();
            }
            self.wait(wanted);
        }
    }

    /// Until the next reading is due, or sooner if something else is wanted.
    fn wait(&self, wanted: Wanted) {
        let unchanged = |now: &mut Wanted| *now == wanted;
        let waited = self.wanted_changed.wait_timeout_while(lock(&self.wanted), wanted.interval(), unchanged);
        let (now, result) = waited.unwrap_or_else(PoisonError::into_inner);
        drop(now);
        if !result.timed_out() {
            std::thread::sleep(SHORTEST_GAP);
        }
    }
}

struct Sensors {
    /// Or the permission, where no driver is needed.
    has_driver: bool,
    can_ask_for_permission: bool,
    tries_left: u32,
    cpu: CpuMonitor,
    gpu: GpuMonitor,
    has_built_in_gpu: bool,
    /// Only open while the user wants to see it.
    built_in_gpu: Option<GpuMonitor>,
    memory: MemoryMonitor,
    fans: FanMonitor,
    speeds: BoardFans,
    wanted: Wanted,
    /// Since something else is wanted.
    readings: u32,
}

impl Sensors {
    fn open() -> Self {
        Sensors {
            has_driver: driver::is_installed(),
            can_ask_for_permission: !driver::IS_NEEDED && driver::is_possible(),
            tries_left: 0,
            cpu: CpuMonitor::open(),
            fans: FanMonitor::open(),
            gpu: GpuMonitor::open(Kind::Main),
            has_built_in_gpu: gpu::has_second(),
            built_in_gpu: None,
            memory: MemoryMonitor::default(),
            speeds: BoardFans::default(),
            wanted: Wanted::default(),
            readings: 0,
        }
    }

    /// The driver can be installed while the widget runs.
    fn look_for_driver(&mut self) {
        if !self.has_driver && driver::is_installed() {
            self.has_driver = true;
            // A permission needs no new start, which would only forget the readings so far.
            self.tries_left = if driver::IS_NEEDED { TRIES_AFTER_INSTALL } else { 0 };
        }
        if self.tries_left > 0 {
            self.tries_left -= 1;
            if !self.cpu.works() {
                self.cpu = CpuMonitor::open();
            }
            if !self.fans.works() {
                self.fans = FanMonitor::open();
            }
        }
    }

    fn problem(&self) -> Option<Problem> {
        match (self.has_driver || !driver::IS_NEEDED, self.cpu.works()) {
            (true, true) => None,
            (false, _) if cpu::is_supported() => Some(Problem::NoDriver),
            (false, _) if driver::is_possible() => Some(Problem::NoFanDriver),
            _ => Some(Problem::NoCpuSensors),
        }
    }

    fn read_built_in_gpu(&mut self, wanted: bool, load: Ask, with_clock: bool) -> GpuReading {
        if !(wanted && self.has_built_in_gpu) {
            self.built_in_gpu = None;
            return GpuReading::default();
        }
        let card = self.built_in_gpu.get_or_insert_with(|| GpuMonitor::open(Kind::BuiltIn));
        card.read(load, with_clock, || self.cpu.graphics())
    }

    fn read(&mut self, wanted: Wanted) -> Snapshot {
        self.look_for_driver();
        // What was left out so far is old by now.
        if wanted != self.wanted {
            self.wanted = wanted;
            self.readings = 0;
        }
        let with_numbers = wanted.shows_numbers();
        let load = match is_complete(self.readings) {
            _ if with_numbers => Ask::Yes,
            true if !wanted.is_covered => Ask::IfChanged,
            _ => Ask::No,
        };
        let with_gpu_clock = with_numbers && self.readings.is_multiple_of(WITH_GPU_CLOCK);
        self.readings = self.readings.wrapping_add(1);
        if load != Ask::No {
            self.speeds = self.fans.read();
        }
        // First, since it also knows some of built-in graphics.
        let cpu = self.cpu.read(with_numbers);
        let mut gpu = self.gpu.read(load, with_gpu_clock, || self.cpu.graphics());
        // The last clock is good for a second, but not until the user looks at the numbers again.
        gpu.megahertz = gpu.megahertz.filter(|_| with_numbers);
        Snapshot {
            cpu,
            gpu,
            has_built_in_gpu: self.has_built_in_gpu,
            needs_power_permission: self.can_ask_for_permission && !self.has_driver,
            built_in_gpu: self.read_built_in_gpu(wanted.built_in_gpu, load, with_gpu_clock),
            memory: self.memory.read(),
            fans: self.speeds.clone(),
            problem: self.problem(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nobody_looks_at_is_read_less_often() {
        let interval = |view, is_covered| Wanted { view, is_covered, ..Default::default() }.interval().as_secs();
        assert_eq!([View::Peek, View::Open].map(|view| interval(view, false)), [1; 2]);
        assert_eq!([View::Hidden, View::Settings, View::Programs].map(|view| interval(view, false)), [2; 3]);
        assert_eq!(interval(View::Open, true), 2, "a pinned page behind a game");
        assert_eq!([0, 1, 2, 3, 4, 5, 6].map(is_complete), [true, true, false, true, false, false, true]);
    }
}
