//! Pausing processes in a way that can't leave them frozen.

use super::{Handle, Library};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Threading::{
    PROCESS_ACCESS_RIGHTS, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA, PROCESS_SUSPEND_RESUME,
};

/// What a process must be opened with, to pause it and to hand back its memory.
pub const RIGHTS: PROCESS_ACCESS_RIGHTS = PROCESS_SUSPEND_RESUME | PROCESS_SET_INFORMATION | PROCESS_SET_QUOTA;

type Create = unsafe extern "system" fn(*mut HANDLE, u32, *const c_void, HANDLE, u64) -> i32;
type Change = unsafe extern "system" fn(HANDLE, HANDLE, u32, *const c_void, usize, u64) -> i32;

/// Two functions of Windows 11 that Microsoft does not document. The older way of pausing is
/// no substitute: programs stayed frozen when whoever had paused them crashed.
pub struct Pauser {
    create: Create,
    change: Change,
    _library: Library,
}

/// A process that does nothing until this is dropped. Windows wakes it by itself when Zervitor
/// is gone, for whatever reason.
pub struct Paused(#[allow(dead_code)] Handle);

impl Pauser {
    /// `None` before Windows 11.
    pub fn find() -> Option<Self> {
        let library = Library::from_system("ntdll.dll")?;
        let create = unsafe { library.function(c"NtCreateProcessStateChange") }?;
        let change = unsafe { library.function(c"NtChangeProcessState") }?;
        Some(Pauser { create, change, _library: library })
    }

    pub fn pause(&self, process: &Handle) -> Option<Paused> {
        const ALL_THAT_IS_ALLOWED: u32 = 0x0200_0000;
        const SUSPEND: u32 = 0;
        let mut state = null_mut();
        if unsafe { (self.create)(&mut state, ALL_THAT_IS_ALLOWED, null(), process.0, 0) } < 0 {
            return None;
        }
        let state = Handle(state);
        let result = unsafe { (self.change)(state.0, process.0, SUSPEND, null(), 0, 0) };
        (result >= 0).then_some(Paused(state))
    }
}
