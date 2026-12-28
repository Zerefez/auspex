use crate::features::cpu::{self, CpuMonitor};
use crate::features::driver;
use crate::features::fans::{BoardFans, FanMonitor};
use crate::features::gpu::{self, GpuMonitor, GpuReading, Kind};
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

/// While hidden, only every so many readings are complete. The others leave out what is
/// slow to ask for, the fans and the load of the graphics card. Opening the widget
/// reads everything at once.
const COMPLETE_WHEN_HIDDEN: u32 = 3;

/// What the user looks at now, which decides what to read and how often.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Wanted {
    pub view: View,
    pub built_in_gpu: bool,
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

fn interval(view: View) -> Duration {
    Duration::from_secs(if view == View::Hidden { 2 } else { 1 })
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
        let mut readings = 0u64;
        loop {
            std::thread::sleep(SHORTEST_GAP);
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
        let time = interval(wanted.view) - SHORTEST_GAP;
        drop(self.wanted_changed.wait_timeout_while(lock(&self.wanted), time, unchanged));
    }
}

struct Sensors {
    has_driver: bool,
    tries_left: u32,
    cpu: CpuMonitor,
    gpu: GpuMonitor,
    has_built_in_gpu: bool,
    /// Only open while the user wants to see it.
    built_in_gpu: Option<GpuMonitor>,
    memory: MemoryMonitor,
    fans: FanMonitor,
    speeds: BoardFans,
    readings: u32,
}

impl Sensors {
    fn open() -> Self {
        Sensors {
            has_driver: driver::is_installed(),
            tries_left: 0,
            cpu: CpuMonitor::open(),
            fans: FanMonitor::open(),
            gpu: GpuMonitor::open(Kind::Main),
            has_built_in_gpu: gpu::has_second(),
            built_in_gpu: None,
            memory: MemoryMonitor::default(),
            speeds: BoardFans::default(),
            readings: 0,
        }
    }

    /// The driver can be installed while the widget runs.
    fn look_for_driver(&mut self) {
        if !self.has_driver && driver::is_installed() {
            self.has_driver = true;
            self.tries_left = TRIES_AFTER_INSTALL;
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
        match (self.has_driver, self.cpu.works()) {
            (false, _) if cpu::is_supported() => Some(Problem::NoDriver),
            (false, _) => Some(Problem::NoFanDriver),
            (true, false) => Some(Problem::NoCpuSensors),
            (true, true) => None,
        }
    }

    fn read_built_in_gpu(&mut self, wanted: bool, with_load: bool) -> GpuReading {
        if !(wanted && self.has_built_in_gpu) {
            self.built_in_gpu = None;
            return GpuReading::default();
        }
        self.built_in_gpu.get_or_insert_with(|| GpuMonitor::open(Kind::BuiltIn)).read(with_load, false)
    }

    fn read(&mut self, wanted: Wanted) -> Snapshot {
        let view = wanted.view;
        self.look_for_driver();
        let complete = view != View::Hidden || self.readings.is_multiple_of(COMPLETE_WHEN_HIDDEN);
        if complete {
            self.speeds = self.fans.read();
        }
        self.readings = self.readings.wrapping_add(1);
        Snapshot {
            cpu: self.cpu.read(view != View::Hidden),
            gpu: self.gpu.read(complete, view != View::Hidden),
            has_built_in_gpu: self.has_built_in_gpu,
            built_in_gpu: self.read_built_in_gpu(wanted.built_in_gpu, complete),
            memory: self.memory.read(),
            fans: self.speeds.clone(),
            problem: self.problem(),
        }
    }
}
