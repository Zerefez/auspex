use super::{wide, Handle};
use std::os::windows::process::CommandExt;
use std::ptr::null;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, GetPriorityClass, ProcessMemoryPriority, SetPriorityClass, SetProcessInformation,
    SetProcessShutdownParameters, BELOW_NORMAL_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, MEMORY_PRIORITY_INFORMATION,
    MEMORY_PRIORITY_NORMAL, NORMAL_PRIORITY_CLASS,
};

/// Hands memory that is not in use back to Windows.
pub fn trim_memory() {
    unsafe { K32EmptyWorkingSet(GetCurrentProcess()) };
}

/// The same for another process. What it needs later comes back by itself.
pub fn trim_memory_of(process: &Handle) {
    unsafe { K32EmptyWorkingSet(process.0) };
}

/// Starts this program once more, from the same path. If the file there has been replaced
/// since, that is the new version.
pub fn start_again(arguments: &[&str]) -> std::io::Result<()> {
    std::process::Command::new(std::env::current_exe()?).args(arguments).spawn().map(drop)
}

/// Opens a file, or something in a place that only Windows knows ("shell:..."), the way a
/// double click does. It gets the rights that programs normally have. Whatever Zervitor starts
/// itself would get its own rights, those of an administrator.
pub fn open_as_user(what: &str) -> std::io::Result<()> {
    if !what.starts_with("shell:") {
        // For a file that is gone, File Explorer would show some folder instead.
        std::fs::metadata(what)?;
    }
    let folder = super::paths::system_folder();
    let explorer = folder.parent().unwrap_or(&folder).join("explorer.exe");
    // Without quotes, a path would end at a comma or an equals sign.
    std::process::Command::new(explorer).raw_arg(format!("\"{what}\"")).spawn().map(drop)
}

/// Makes up for being started with a low priority, which can leave a program waiting for
/// seconds while the PC is busy. Tasks do that unless their plan says otherwise, and so does
/// every program that has a low priority itself.
pub fn take_usual_priority() {
    let own = unsafe { GetCurrentProcess() };
    if matches!(unsafe { GetPriorityClass(own) }, IDLE_PRIORITY_CLASS | BELOW_NORMAL_PRIORITY_CLASS) {
        unsafe { SetPriorityClass(own, NORMAL_PRIORITY_CLASS) };
    }
    // There is no higher one.
    let memory = MEMORY_PRIORITY_INFORMATION { MemoryPriority: MEMORY_PRIORITY_NORMAL };
    let size = size_of_val(&memory) as u32;
    unsafe { SetProcessInformation(own, ProcessMemoryPriority, (&raw const memory).cast(), size) };
}

/// Lets Windows ask this program before all others whether the PC may shut down.
pub fn hear_of_shutdown_first() {
    const FIRST: u32 = 0x3FF;
    unsafe { SetProcessShutdownParameters(FIRST, 0) };
}

/// Holds a name while this program runs. `None` means another copy already does.
pub fn claim_name(name: &str) -> Option<Handle> {
    let name = wide(name);
    let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    let taken = matches!(unsafe { GetLastError() }, ERROR_ALREADY_EXISTS | ERROR_ACCESS_DENIED);
    let handle = (!handle.is_null()).then_some(Handle(handle))?;
    (!taken).then_some(handle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::{
        GetProcessInformation, ABOVE_NORMAL_PRIORITY_CLASS, MEMORY_PRIORITY_LOW,
    };

    #[test]
    fn a_low_priority_is_made_up_for_and_a_high_one_kept() {
        let own = unsafe { GetCurrentProcess() };
        let mut memory = MEMORY_PRIORITY_INFORMATION { MemoryPriority: MEMORY_PRIORITY_LOW };
        let size = size_of_val(&memory) as u32;
        for (given, taken) in [
            (IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS),
            (BELOW_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS),
            (ABOVE_NORMAL_PRIORITY_CLASS, ABOVE_NORMAL_PRIORITY_CLASS),
        ] {
            memory.MemoryPriority = MEMORY_PRIORITY_LOW;
            unsafe { SetProcessInformation(own, ProcessMemoryPriority, (&raw const memory).cast(), size) };
            unsafe { SetPriorityClass(own, given) };
            take_usual_priority();
            assert_eq!(unsafe { GetPriorityClass(own) }, taken);
            unsafe { GetProcessInformation(own, ProcessMemoryPriority, (&raw mut memory).cast(), size) };
            assert_eq!(memory.MemoryPriority, MEMORY_PRIORITY_NORMAL);
        }
        unsafe { SetPriorityClass(own, NORMAL_PRIORITY_CLASS) };
    }

    #[test]
    fn what_is_gone_is_not_opened() {
        for gone in ["", r"C:\no such folder\program.exe"] {
            assert!(open_as_user(gone).is_err());
        }
    }
}
