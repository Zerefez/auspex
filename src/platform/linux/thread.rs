/// Linux only lets root go ahead of other programs. It shares the processor fairly enough that
/// readings stay on time.
pub fn go_first() {}

pub fn logical_cpus() -> u32 {
    std::thread::available_parallelism().map_or(1, |count| count.get() as u32)
}
