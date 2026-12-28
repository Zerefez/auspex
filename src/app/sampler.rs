use crate::features::cpu::CpuMonitor;
use crate::features::fans::FanMonitor;
use crate::features::gpu::GpuMonitor;
use crate::features::memory::MemoryMonitor;
use crate::platform::{process, thread};
use crate::widget::{Snapshot, View};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Loads and watts are averages since the last reading, so it can't be too recent.
const SHORTEST_GAP: Duration = Duration::from_millis(250);

/// Reads the sensors on its own thread, so a slow reading never holds up the window.
pub struct Sampler(Arc<Shared>);

#[derive(Default)]
struct Shared {
    view: Mutex<View>,
    view_changed: Condvar,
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
    pub fn show(&self, view: View) {
        *lock(&self.0.view) = view;
        self.0.view_changed.notify_one();
    }
}

impl Shared {
    fn run(&self, on_reading: impl Fn()) {
        thread::go_first();
        let mut sensors = Sensors::open();
        sensors.read(View::Hidden);
        process::trim_memory();
        loop {
            std::thread::sleep(SHORTEST_GAP);
            let view = *lock(&self.view);
            *lock(&self.latest) = sensors.read(view);
            on_reading();
            self.wait(view);
        }
    }

    /// Until the next reading is due, or sooner if the view changes.
    fn wait(&self, view: View) {
        let unchanged = |now: &mut View| *now == view;
        let time = interval(view) - SHORTEST_GAP;
        drop(self.view_changed.wait_timeout_while(lock(&self.view), time, unchanged));
    }
}

struct Sensors {
    cpu: CpuMonitor,
    gpu: GpuMonitor,
    memory: MemoryMonitor,
    fans: FanMonitor,
}

impl Sensors {
    fn open() -> Self {
        Sensors {
            cpu: CpuMonitor::open(),
            fans: FanMonitor::open(),
            gpu: GpuMonitor::open(),
            memory: MemoryMonitor::default(),
        }
    }

    fn read(&mut self, view: View) -> Snapshot {
        Snapshot {
            cpu: self.cpu.read(view != View::Hidden),
            gpu: self.gpu.read(),
            memory: self.memory.read(),
            fans: self.fans.read(),
            problem: (!self.cpu.works()).then_some("CPU sensors unavailable"),
        }
    }
}
