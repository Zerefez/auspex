use super::{wide, Handle};
use std::ptr::null;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};

/// Hands memory that is not in use back to Windows.
pub fn trim_memory() {
    unsafe { K32EmptyWorkingSet(GetCurrentProcess()) };
}

/// Holds a name while this program runs. `None` means another copy already does.
pub fn claim_name(name: &str) -> Option<Handle> {
    let name = wide(name);
    let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    let taken = matches!(unsafe { GetLastError() }, ERROR_ALREADY_EXISTS | ERROR_ACCESS_DENIED);
    let handle = (!handle.is_null()).then_some(Handle(handle))?;
    (!taken).then_some(handle)
}
