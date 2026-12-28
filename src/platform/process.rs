use super::{wide, Handle};
use std::os::windows::process::CommandExt;
use std::ptr::null;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, SetProcessShutdownParameters};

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
pub fn start_again() -> std::io::Result<()> {
    std::process::Command::new(std::env::current_exe()?).spawn().map(drop)
}

/// Opens a file, or something in a place that only Windows knows ("shell:..."), the way a
/// double click does. It gets the rights that programs normally have. Whatever Auspex starts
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

    #[test]
    fn what_is_gone_is_not_opened() {
        for gone in ["", r"C:\no such folder\program.exe"] {
            assert!(open_as_user(gone).is_err());
        }
    }
}
