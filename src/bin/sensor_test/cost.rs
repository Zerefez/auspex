use edge_monitor::platform::{wide, Handle};
use std::ptr::null;
use std::time::Instant;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Threading::{
    GetActiveProcessorCount, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};

/// Follows how much memory and CPU time the running widget uses.
pub struct WidgetCost {
    process: Handle,
    start: Instant,
    cpu_seconds: f64,
}

impl WidgetCost {
    /// `None` if the widget is not running.
    pub fn start() -> Option<Self> {
        let mut id = 0;
        let process = unsafe {
            GetWindowThreadProcessId(FindWindowW(wide("edge-monitor").as_ptr(), null()), &mut id);
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, id)
        };
        let process = (!process.is_null()).then_some(Handle(process))?;
        let cpu_seconds = cpu_seconds(&process)?;
        Some(WidgetCost { process, start: Instant::now(), cpu_seconds })
    }

    pub fn describe(&self) -> Option<String> {
        const MIB: f64 = 1024.0 * 1024.0;
        let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        unsafe { K32GetProcessMemoryInfo(self.process.0, (&raw mut memory).cast(), size) };
        let used = cpu_seconds(&self.process)? - self.cpu_seconds;
        let available = self.start.elapsed().as_secs_f64() * f64::from(unsafe { GetActiveProcessorCount(0) });
        Some(format!(
            "The widget used {:.1} MB RAM ({:.1} MB reserved) and {:.3} % CPU",
            memory.WorkingSetSize as f64 / MIB,
            memory.PrivateUsage as f64 / MIB,
            used / available * 100.0
        ))
    }
}

fn cpu_seconds(process: &Handle) -> Option<f64> {
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    let ok = unsafe { GetProcessTimes(process.0, &mut created, &mut exited, &mut kernel, &mut user) };
    let seconds = |t: FILETIME| ((u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)) as f64 / 1e7;
    (ok != 0).then(|| seconds(kernel) + seconds(user))
}
