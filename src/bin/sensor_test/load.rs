use edge_monitor::platform::thread::logical_cpus;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Keeps every processor busy until it goes out of scope.
pub struct CpuLoad(Arc<AtomicBool>);

impl CpuLoad {
    pub fn start() -> Self {
        let on = Arc::new(AtomicBool::new(true));
        for _ in 0..logical_cpus() {
            let on = on.clone();
            std::thread::spawn(move || {
                let mut x = 1.0f64;
                while on.load(Ordering::Relaxed) {
                    x = (0..10_000).fold(x, |x, _| std::hint::black_box(x * 1.1 + 0.1).sqrt());
                }
            });
        }
        CpuLoad(on)
    }
}

impl Drop for CpuLoad {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}
