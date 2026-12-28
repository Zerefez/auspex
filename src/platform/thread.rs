use windows_sys::Win32::System::Threading::*;

/// Lets this thread go ahead of busy programs. It works for a moment per reading, so
/// nothing else slows down, and readings stay on time under full load.
pub fn go_first() {
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
}

pub fn logical_cpus() -> u32 {
    unsafe { GetActiveProcessorCount(0) }.min(usize::BITS)
}

/// Runs `work` on one logical processor, then lets the thread move freely again.
pub fn on_cpu<T>(cpu: u32, work: impl FnOnce() -> T) -> Option<T> {
    let only_this = 1usize.checked_shl(cpu)?;
    let before = unsafe { SetThreadAffinityMask(GetCurrentThread(), only_this) };
    if before == 0 {
        return None;
    }
    let result = work();
    unsafe { SetThreadAffinityMask(GetCurrentThread(), before) };
    Some(result)
}
